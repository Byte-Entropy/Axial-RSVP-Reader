import test from "node:test";
import assert from "node:assert/strict";
import { Window } from "happy-dom";

import { buildChartGeometry, renderSpeedChart } from "../../src/js/chart.js";

test("buildChartGeometry handles empty, single, and ramping speed samples", () => {
  const empty = buildChartGeometry([], 300, 320, 90);
  assert.equal(empty.polyline, "");
  assert.equal(empty.points.length, 0);

  const single = buildChartGeometry([{ word_index: 0, wpm: 200 }], 500, 320, 90);
  assert.equal(single.points.length, 1);

  const ramp = buildChartGeometry(
    [
      { word_index: 0, wpm: 200 },
      { word_index: 1, wpm: 350 },
      { word_index: 2, wpm: 500 },
    ],
    500,
    320,
    90
  );
  assert.equal(ramp.points.length, 3);
  // Higher WPM has smaller SVG y-coordinate (higher on chart)
  assert.ok(ramp.points[2].y < ramp.points[1].y);
  assert.ok(ramp.points[1].y < ramp.points[0].y);
  assert.ok(ramp.polyline.includes(" "));
});

test("renderSpeedChart draws target line and speed polyline into SVG", () => {
  const win = new Window();
  const svg = win.document.createElementNS("http://www.w3.org/2000/svg", "svg");

  renderSpeedChart(
    svg,
    [
      { word_index: 0, wpm: 180 },
      { word_index: 1, wpm: 320 },
      { word_index: 2, wpm: 450 },
    ],
    450
  );

  const polyline = svg.querySelector("polyline.speed-line");
  const targetLine = svg.querySelector("line.target-line");
  const targetLabel = svg.querySelector("text.target-label");
  assert.ok(polyline, "expected solid continuous speed polyline");
  assert.ok(targetLine, "expected dotted target/max WPM guide line");
  assert.ok(targetLabel && targetLabel.textContent.includes("450"), "expected MAX label on dotted line");
  assert.ok(polyline.getAttribute("points").length > 0);

  // Re-rendering updates in-place (reusing the same DOM node) and caps sliding window at 200
  const manySamples = Array.from({ length: 350 }, (_, i) => ({
    word_index: i,
    wpm: 250 + (i % 100),
  }));
  renderSpeedChart(svg, manySamples, 450);
  assert.equal(svg.querySelector("polyline.speed-line"), polyline);
  assert.equal(polyline.getAttribute("points").split(" ").length, 200);
  win.close();
});
