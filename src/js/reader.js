export const MIN_WPM = 50;
export const MAX_WPM = 1500;
export const DEFAULT_WPM = 260;

export function sanitizeWpm(value) {
  const num = Number.parseInt(String(value), 10);
  if (Number.isNaN(num)) {
    return DEFAULT_WPM;
  }
  return Math.min(MAX_WPM, Math.max(MIN_WPM, num));
}

export function formatProgress(index, total) {
  if (!total || total <= 0) {
    return { percent: 0, label: "0 / 0 (0%)" };
  }
  const clamped = Math.min(total, Math.max(0, index));
  const percent = Math.round((clamped / total) * 100);
  return {
    percent,
    label: `${clamped} / ${total} (${percent}%)`,
  };
}

/**
 * Generation-token timer guard: guarantees stale setTimeout callbacks
 * from previous sessions, countdowns, or paused loops never execute.
 */
export function createTimerGuard(setTimeoutFn = setTimeout, clearTimeoutFn = clearTimeout) {
  let generation = 0;
  let activeId = null;

  return {
    nextToken() {
      this.cancel();
      return generation;
    },
    isCurrent(token) {
      return token === generation;
    },
    schedule(token, delayMs, fn) {
      if (token !== generation) return;
      if (activeId !== null) {
        clearTimeoutFn(activeId);
        activeId = null;
      }
      activeId = setTimeoutFn(() => {
        activeId = null;
        if (token === generation) {
          fn();
        }
      }, delayMs);
    },
    cancel() {
      generation += 1;
      if (activeId !== null) {
        clearTimeoutFn(activeId);
        activeId = null;
      }
    },
  };
}
