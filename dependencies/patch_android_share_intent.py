#!/usr/bin/env python3
"""
Idempotently patches the Tauri-generated Android project (`src-tauri/gen/android`)
so Axial appears in Android's Share Sheet ("Share to Axial") for URLs, selected text,
PDFs, EPUBs, and plain-text / Markdown documents, forwarding payloads safely into
the WebView (`window.__AXIAL_PENDING_SHARE__` + `axial-shared-intent` event).
"""

from __future__ import annotations

import pathlib
import re
import sys

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
ANDROID_MAIN = REPO_ROOT / "src-tauri" / "gen" / "android" / "app" / "src" / "main"
MANIFEST_PATH = ANDROID_MAIN / "AndroidManifest.xml"

SHARE_INTENT_FILTERS = """            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/plain" />
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="application/pdf" />
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="application/epub+zip" />
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND" />
                <category android:name="android.intent.category.DEFAULT" />
                <data android:mimeType="text/markdown" />
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="content" android:mimeType="application/pdf" />
                <data android:scheme="file" android:mimeType="application/pdf" />
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.VIEW" />
                <category android:name="android.intent.category.DEFAULT" />
                <category android:name="android.intent.category.BROWSABLE" />
                <data android:scheme="content" android:mimeType="application/epub+zip" />
                <data android:scheme="file" android:mimeType="application/epub+zip" />
            </intent-filter>"""

MAIN_ACTIVITY_TEMPLATE = """package {package}

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Base64
import android.webkit.WebView
import org.json.JSONObject
import java.io.ByteArrayOutputStream

class MainActivity : TauriActivity() {{
    private var activeWebView: WebView? = null
    private var pendingPayloadJson: String? = null

    override fun onCreate(savedInstanceState: Bundle?) {{
        super.onCreate(savedInstanceState)
        handleShareIntent(intent)
    }}

    override fun onNewIntent(intent: Intent) {{
        super.onNewIntent(intent)
        setIntent(intent)
        handleShareIntent(intent)
    }}

    override fun onWebViewCreate(webView: WebView) {{
        super.onWebViewCreate(webView)
        activeWebView = webView
        pendingPayloadJson?.let {{ deliverToWebView(it) }}
    }}

    private fun handleShareIntent(intent: Intent?) {{
        if (intent == null) return
        val action = intent.action ?: return
        if (action == Intent.ACTION_SEND) {{
            val sharedText = intent.getStringExtra(Intent.EXTRA_TEXT)
            if (!sharedText.isNullOrBlank()) {{
                val json = JSONObject().put("text", sharedText).toString()
                queueOrDeliver(json)
                return
            }}
            val streamUri: Uri? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {{
                intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
            }} else {{
                @Suppress("DEPRECATION")
                intent.getParcelableExtra(Intent.EXTRA_STREAM)
            }}
            if (streamUri != null) {{
                readContentUriAsync(streamUri, intent.type)
            }}
        }} else if (action == Intent.ACTION_VIEW) {{
            val dataUri = intent.data ?: return
            if (dataUri.scheme == "content" || dataUri.scheme == "file") {{
                readContentUriAsync(dataUri, intent.type)
            }}
        }}
    }}

    private fun readContentUriAsync(uri: Uri, mimeType: String?) {{
        Thread {{
            try {{
                val maxBytes = 40 * 1024 * 1024 // 40 MB safety cap for WebView IPC
                val filename = resolveDisplayName(uri, mimeType)
                val out = ByteArrayOutputStream()
                contentResolver.openInputStream(uri)?.use {{ input ->
                    val buf = ByteArray(16384)
                    var total = 0
                    while (true) {{
                        val n = input.read(buf)
                        if (n <= 0) break
                        total += n
                        if (total > maxBytes) return@Thread
                        out.write(buf, 0, n)
                    }}
                }} ?: return@Thread
                val b64 = Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP)
                val json = JSONObject()
                    .put("filename", filename)
                    .put("bytes_b64", b64)
                    .toString()
                runOnUiThread {{ queueOrDeliver(json) }}
            }} catch (_: Exception) {{
                // Ignore unreadable URIs cleanly
            }}
        }}.start()
    }}

    private fun resolveDisplayName(uri: Uri, mimeType: String?): String {{
        try {{
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {{ cursor ->
                if (cursor.moveToFirst()) {{
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) {{
                        val name = cursor.getString(idx)
                        if (!name.isNullOrBlank()) return name
                    }}
                }}
            }}
        }} catch (_: Exception) {{
            // Fall back to MIME-based filename
        }}
        val ext = when (mimeType) {{
            "application/epub+zip" -> "epub"
            "application/pdf" -> "pdf"
            "text/markdown" -> "md"
            else -> "txt"
        }}
        return "shared_document.$ext"
    }}

    private fun queueOrDeliver(payloadJson: String) {{
        pendingPayloadJson = payloadJson
        if (activeWebView != null) {{
            deliverToWebView(payloadJson)
        }}
    }}

    private fun deliverToWebView(payloadJson: String) {{
        val webView = activeWebView ?: return
        val js = "(function(){{ var p = $payloadJson; window.__AXIAL_PENDING_SHARE__ = p; window.dispatchEvent(new CustomEvent('axial-shared-intent', {{ detail: p }})); }})();"
        webView.post {{ webView.evaluateJavascript(js, null) }}
        // Delayed delivery covers cold-start launches where DOMContentLoaded fires right after onWebViewCreate
        webView.postDelayed({{ webView.evaluateJavascript(js, null) }}, 900)
    }}
}}
"""


def patch_manifest() -> None:
    if not MANIFEST_PATH.exists():
        print(f"AndroidManifest.xml not found at {MANIFEST_PATH}; skipping.", file=sys.stderr)
        return
    content = MANIFEST_PATH.read_text(encoding="utf-8")
    if "android.intent.action.SEND" in content:
        print("AndroidManifest.xml already contains Share intent filters.")
        return
    marker = "</activity>"
    idx = content.find(marker)
    if idx == -1:
        print("Could not find </activity> in AndroidManifest.xml.", file=sys.stderr)
        return
    updated = content[:idx] + SHARE_INTENT_FILTERS + "\n        " + content[idx:]
    MANIFEST_PATH.write_text(updated, encoding="utf-8")
    print(f"Patched Share/View intent filters into {MANIFEST_PATH}")


def patch_main_activity() -> None:
    candidates = list((ANDROID_MAIN / "java").rglob("MainActivity.kt"))
    if not candidates:
        print("MainActivity.kt not found under src-tauri/gen/android; skipping.", file=sys.stderr)
        return
    activity_path = candidates[0]
    original = activity_path.read_text(encoding="utf-8")
    match = re.search(r"^\s*package\s+([A-Za-z0-9_.]+)", original, re.MULTILINE)
    package = match.group(1) if match else "io.github.axial.reader"
    activity_path.write_text(MAIN_ACTIVITY_TEMPLATE.format(package=package), encoding="utf-8")
    print(f"Patched Share-to-Axial MainActivity.kt ({package}) at {activity_path}")


if __name__ == "__main__":
    patch_manifest()
    patch_main_activity()
