#!/usr/bin/env bash
set -euo pipefail

# Build Axial Android ARM64 debug APK locally and install via ADB if connected.
# Prerequisites on Arch Linux:
#   yay -S rustup jdk17-openjdk cargo-binstall android-tools
#   rustup default stable && rustup target add aarch64-linux-android

SCRIPT_PATH="$(readlink -f "${BASH_SOURCE[0]}")"
REPO_ROOT="$(cd "$(dirname "$SCRIPT_PATH")/.." && pwd)"

# 1. Prefer JDK 17 for Gradle / Tauri Android compatibility
if [ -z "${JAVA_HOME:-}" ]; then
  if [ -d "/usr/lib/jvm/java-17-openjdk" ]; then
    export JAVA_HOME="/usr/lib/jvm/java-17-openjdk"
  elif [ -d "/usr/lib/jvm/default" ]; then
    export JAVA_HOME="/usr/lib/jvm/default"
  fi
fi
export PATH="${JAVA_HOME:+$JAVA_HOME/bin:}$HOME/.cargo/bin:$PATH"

# 2. Check Rustup + Android target
if ! command -v rustup >/dev/null 2>&1; then
  echo "Error: rustup is required to cross-compile for Android." >&2
  echo "Install on Arch: yay -S rustup jdk17-openjdk cargo-binstall android-tools" >&2
  exit 1
fi

if ! rustup target list --installed | grep -q "^aarch64-linux-android$"; then
  echo "==> Adding Rust target aarch64-linux-android..."
  rustup target add aarch64-linux-android
fi

# 3. Ensure cargo-tauri v2 is installed (prefer fast cargo-binstall)
if ! command -v cargo-tauri >/dev/null 2>&1; then
  if command -v cargo-binstall >/dev/null 2>&1; then
    echo "==> Installing tauri-cli v2 via cargo-binstall..."
    cargo binstall tauri-cli --version "^2" --no-confirm
  else
    echo "==> Installing tauri-cli v2 via cargo install..."
    cargo install tauri-cli --version "^2" --locked
  fi
fi

# 4. Set up user-space Android SDK + NDK if ANDROID_HOME is missing
export ANDROID_HOME="${ANDROID_HOME:-$HOME/.local/share/android-sdk}"
CMDLINE_BIN="$ANDROID_HOME/cmdline-tools/latest/bin"

if [ ! -x "$CMDLINE_BIN/sdkmanager" ]; then
  echo "==> Downloading Android command-line tools into $ANDROID_HOME..."
  mkdir -p "$ANDROID_HOME/cmdline-tools"
  TMP_ZIP="$(mktemp --suffix=.zip)"
  curl -fL "https://dl.google.com/android/repository/commandlinetools-linux-11076708_latest.zip" -o "$TMP_ZIP"
  TMP_DIR="$(mktemp -d)"
  unzip -q "$TMP_ZIP" -d "$TMP_DIR"
  rm -rf "$ANDROID_HOME/cmdline-tools/latest"
  mv "$TMP_DIR/cmdline-tools" "$ANDROID_HOME/cmdline-tools/latest"
  rm -rf "$TMP_ZIP" "$TMP_DIR"
fi

export PATH="$CMDLINE_BIN:$ANDROID_HOME/platform-tools:$PATH"
NDK_VER="26.3.11579264"
export NDK_HOME="${NDK_HOME:-$ANDROID_HOME/ndk/$NDK_VER}"

if [ ! -d "$NDK_HOME" ] || [ ! -d "$ANDROID_HOME/platforms/android-34" ]; then
  echo "==> Installing Android SDK platform 34, build-tools 34.0.0, and NDK $NDK_VER..."
  yes | sdkmanager --licenses >/dev/null 2>&1 || true
  sdkmanager "platforms;android-34" "build-tools;34.0.0" "ndk;$NDK_VER"
fi

# Helper: run intensive build commands with highest allowed CPU & I/O priority
run_high_priority() {
  local cmd=("$@")
  if command -v ionice >/dev/null 2>&1; then
    cmd=(ionice -c 2 -n 0 "${cmd[@]}")
  fi
  if command -v nice >/dev/null 2>&1 && nice -n -20 true >/dev/null 2>&1; then
    cmd=(nice -n -20 "${cmd[@]}")
  fi
  "${cmd[@]}"
}

# 5. Build ARM64 debug APK (16KB page-size aligned via .cargo/config.toml)
cd "$REPO_ROOT/src-tauri"
if [ ! -d "gen/android" ]; then
  echo "==> Initializing Tauri Android project..."
  run_high_priority cargo tauri android init --ci
fi

echo "==> Syncing Android adaptive launcher icons..."
cargo tauri icon "$REPO_ROOT/src-tauri/icons/icon.png" >/dev/null 2>&1 || true
ANDROID_RES="$REPO_ROOT/src-tauri/gen/android/app/src/main/res"
mkdir -p "$ANDROID_RES/mipmap-anydpi-v26" "$ANDROID_RES/values"
cat > "$ANDROID_RES/values/ic_launcher_background.xml" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#050506</color>
</resources>
EOF
for name in ic_launcher ic_launcher_round; do
  cat > "$ANDROID_RES/mipmap-anydpi-v26/${name}.xml" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
EOF
done

cat > "$ANDROID_RES/values/themes.xml" <<'EOF'
<resources xmlns:tools="http://schemas.android.com/tools">
    <!-- Base application theme: dark status bar & safe inset below system bars -->
    <style name="Theme.axial" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:statusBarColor">#050506</item>
        <item name="android:navigationBarColor">#050506</item>
        <item name="android:windowLightStatusBar">false</item>
        <item name="android:windowOptOutEdgeToEdgeEnforcement" tools:targetApi="35">true</item>
    </style>
</resources>
EOF

echo "==> Patching Android Share-to-Axial intent filters..."
if command -v python3 >/dev/null 2>&1; then
  python3 "$REPO_ROOT/dependencies/patch_android_share_intent.py"
fi

echo "==> Building compact Android ARM64 release APK (stripped & 16KB aligned)..."
run_high_priority cargo tauri android build --apk --target aarch64

RAW_APK="$(find "$REPO_ROOT/src-tauri/gen/android/app/build/outputs/apk" -path '*release*' -name '*.apk' | head -n 1)"
if [ -z "$RAW_APK" ]; then
  RAW_APK="$(find "$REPO_ROOT/src-tauri/gen/android/app/build/outputs/apk" -name '*.apk' | head -n 1)"
fi
if [ -z "$RAW_APK" ]; then
  echo "Error: APK build finished but no .apk file was found." >&2
  exit 1
fi

BUILD_TOOLS="$ANDROID_HOME/build-tools/34.0.0"
KEYSTORE="$HOME/.android/axial-release.keystore"
mkdir -p "$HOME/.android"
if [ ! -f "$KEYSTORE" ]; then
  keytool -genkeypair -v -keystore "$KEYSTORE" -storetype PKCS12 \
    -alias axial -keyalg RSA -keysize 2048 -validity 10000 \
    -storepass android -keypass android \
    -dname "CN=Axial Reader, O=Byte-Entropy, C=CA"
fi
APK_PATH="$REPO_ROOT/src-tauri/gen/android/app/build/outputs/apk/Axial-android-arm64.apk"
"$BUILD_TOOLS/zipalign" -f -p 4 "$RAW_APK" "${APK_PATH}.aligned"
"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" \
  --ks-key-alias axial \
  --ks-pass pass:android \
  --key-pass pass:android \
  --out "$APK_PATH" \
  "${APK_PATH}.aligned"
rm -f "${APK_PATH}.aligned"

echo "==> APK ready: $APK_PATH ($(du -h "$APK_PATH" | cut -f1))"

# 6. Install via ADB if a device is attached (pick first device cleanly if multiple transports exist)
if command -v adb >/dev/null 2>&1; then
  ADB_SERIAL="$(adb devices | awk 'NR>1 && $2=="device" {print $1; exit}')"
  if [ -n "$ADB_SERIAL" ]; then
    echo "==> Installing APK to connected Android device ($ADB_SERIAL) via adb..."
    if ! adb -s "$ADB_SERIAL" install -r "$APK_PATH"; then
      echo "==> Signature mismatch with previously installed build — uninstalling old package and reinstalling..."
      adb -s "$ADB_SERIAL" uninstall io.github.axial.reader || true
      adb -s "$ADB_SERIAL" install -r "$APK_PATH"
    fi
    echo "==> Installed! Launch Axial on your device."
  else
    echo "==> No authorized ADB device connected. Connect your phone with USB debugging enabled and run:"
    echo "    adb install -r \"$APK_PATH\""
  fi
fi
