/**
 * Thin IPC bridge.
 * In Tauri v2 desktop/mobile runtime, delegates to window.__TAURI__.core.invoke.
 * In tests, a custom transport can be injected via setTransport().
 */

let customTransport = null;

export function setTransport(fn) {
  customTransport = fn;
}

export async function invoke(cmd, args = {}) {
  if (customTransport) {
    return customTransport(cmd, args);
  }
  const tauriInvoke = globalThis.window?.__TAURI__?.core?.invoke;
  if (typeof tauriInvoke === "function") {
    return tauriInvoke(cmd, args);
  }
  throw new Error(`No IPC transport available for command "${cmd}"`);
}
