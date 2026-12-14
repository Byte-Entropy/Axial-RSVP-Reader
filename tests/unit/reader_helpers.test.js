import test from "node:test";
import assert from "node:assert/strict";

import {
  sanitizeWpm,
  formatProgress,
  createTimerGuard,
} from "../../src/js/reader.js";

test("sanitizeWpm clamps and falls back on invalid input", () => {
  assert.equal(sanitizeWpm(""), 260);
  assert.equal(sanitizeWpm("abc"), 260);
  assert.equal(sanitizeWpm(0), 50);
  assert.equal(sanitizeWpm(25), 50);
  assert.equal(sanitizeWpm(320), 320);
  assert.equal(sanitizeWpm(9999), 1500);
});

test("formatProgress computes safe percentage and label", () => {
  assert.deepEqual(formatProgress(0, 0), { percent: 0, label: "0 / 0 (0%)" });
  assert.deepEqual(formatProgress(5, 10), { percent: 50, label: "5 / 10 (50%)" });
  assert.deepEqual(formatProgress(12, 10), { percent: 100, label: "10 / 10 (100%)" });
});

test("createTimerGuard invalidates stale timers after cancel", async () => {
  const guard = createTimerGuard();
  let fired = 0;

  const token1 = guard.nextToken();
  guard.schedule(token1, 15, () => {
    fired += 1;
  });

  // Cancel before it fires
  guard.cancel();
  await new Promise((r) => setTimeout(r, 35));
  assert.equal(fired, 0);

  // New token fires normally
  const token2 = guard.nextToken();
  guard.schedule(token2, 10, () => {
    fired += 1;
  });
  await new Promise((r) => setTimeout(r, 30));
  assert.equal(fired, 1);
});
