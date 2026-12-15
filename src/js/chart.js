const SVG_NS = "http://www.w3.org/2000/svg";
export const MAX_CHART_WINDOW = 200;
const MAX_HISTOGRAM_BARS = 56;

export function buildChartGeometry(samples, targetWpm, width = 360, height = 76) {
  const padX = 8;
  const padY = 8;
  const innerW = Math.max(1, width - padX * 2);
  const innerH = Math.max(1, height - padY * 2);
  const baselineY = padY + innerH;

  const windowed =
    samples && samples.length > MAX_CHART_WINDOW
      ? samples.slice(samples.length - MAX_CHART_WINDOW)
      : samples || [];

  if (windowed.length === 0) {
    return {
      points: [],
      bars: [],
      polyline: "",
      areaPath: "",
      targetY: padY + innerH / 2,
      baselineY,
      minWpm: 0,
      avgWpm: 0,
      maxWpm: targetWpm || 260,
    };
  }

  const wpms = windowed.map((s) => s.wpm);
  const maxWpm = Math.max(targetWpm || 260, ...wpms, 100);
  const minWpm = Math.max(0, Math.min(...wpms, Math.floor(maxWpm * 0.3)));
  const avgWpm = Math.round(wpms.reduce((a, b) => a + b, 0) / wpms.length);
  const span = Math.max(50, maxWpm - minWpm);

  const yFor = (wpm) => {
    const norm = (wpm - minWpm) / span;
    return Number((padY + innerH * (1 - norm)).toFixed(2));
  };

  const count = windowed.length;
  const points = windowed.map((s, idx) => {
    const x =
      count === 1
        ? padX + innerW / 2
        : padX + (idx / (count - 1)) * innerW;
    return {
      x: Number(x.toFixed(2)),
      y: yFor(s.wpm),
      wpm: s.wpm,
    };
  });

  // Bucket into crisp discrete vertical cadence bars (non-vibecoded instrument telemetry)
  const bucketCount = Math.min(count, MAX_HISTOGRAM_BARS);
  const slotW = innerW / Math.max(bucketCount, 1);
  const barW = Number(Math.max(2, Math.min(6, slotW * 0.62)).toFixed(2));
  const dipThreshold = (targetWpm || maxWpm) * 0.82;

  const bars = [];
  for (let b = 0; b < bucketCount; b += 1) {
    const startIdx = Math.floor((b * count) / bucketCount);
    const endIdx = Math.max(startIdx + 1, Math.floor(((b + 1) * count) / bucketCount));
    let sum = 0;
    for (let k = startIdx; k < endIdx; k += 1) {
      sum += windowed[k].wpm;
    }
    const bucketWpm = sum / (endIdx - startIdx);
    const y = yFor(bucketWpm);
    const barH = Number(Math.max(2, baselineY - y).toFixed(2));
    const x = Number((padX + b * slotW + (slotW - barW) / 2).toFixed(2));
    bars.push({
      x,
      y,
      width: barW,
      height: barH,
      wpm: Math.round(bucketWpm),
      isDip: bucketWpm < dipThreshold,
      isLatest: b === bucketCount - 1,
    });
  }

  const polyline = points.map((p) => `${p.x},${p.y}`).join(" ");

  return {
    points,
    bars,
    polyline,
    areaPath: "",
    targetY: yFor(targetWpm || maxWpm),
    baselineY,
    minWpm: Math.min(...wpms),
    avgWpm,
    maxWpm,
  };
}

function ensureChild(svgElement, selector, tag, className) {
  let el = svgElement.querySelector(selector);
  if (!el) {
    el = svgElement.ownerDocument.createElementNS(SVG_NS, tag);
    el.setAttribute("class", className);
    svgElement.appendChild(el);
  }
  return el;
}

/**
 * Renders a crisp stepped vertical cadence bar-histogram (TIDAL / Braun instrument style)
 * with a dashed target WPM datum line and zero generic area-fill gradients.
 */
export function renderSpeedChart(svgElement, samples, targetWpm) {
  if (!svgElement) return;
  const width = 360;
  const height = 76;
  if (svgElement.getAttribute("viewBox") !== `0 0 ${width} ${height}`) {
    svgElement.setAttribute("viewBox", `0 0 ${width} ${height}`);
  }

  const geom = buildChartGeometry(samples, targetWpm, width, height);

  const baseline = ensureChild(svgElement, "line.cadence-baseline", "line", "cadence-baseline");
  baseline.setAttribute("x1", "8");
  baseline.setAttribute("x2", String(width - 8));
  baseline.setAttribute("y1", String(geom.baselineY));
  baseline.setAttribute("y2", String(geom.baselineY));

  const targetLine = ensureChild(svgElement, "line.target-line", "line", "target-line");
  targetLine.setAttribute("x1", "8");
  targetLine.setAttribute("x2", String(width - 8));
  targetLine.setAttribute("y1", String(geom.targetY));
  targetLine.setAttribute("y2", String(geom.targetY));

  const barsGroup = ensureChild(svgElement, "g.cadence-bars", "g", "cadence-bars");
  while (barsGroup.children.length > geom.bars.length) {
    barsGroup.removeChild(barsGroup.lastChild);
  }
  while (barsGroup.children.length < geom.bars.length) {
    const rect = svgElement.ownerDocument.createElementNS(SVG_NS, "rect");
    barsGroup.appendChild(rect);
  }

  for (let i = 0; i < geom.bars.length; i += 1) {
    const bar = geom.bars[i];
    const rect = barsGroup.children[i];
    const cls = bar.isLatest
      ? "cadence-bar is-latest"
      : bar.isDip
        ? "cadence-bar is-dip"
        : "cadence-bar";
    rect.setAttribute("class", cls);
    rect.setAttribute("x", String(bar.x));
    rect.setAttribute("y", String(bar.y));
    rect.setAttribute("width", String(bar.width));
    rect.setAttribute("height", String(bar.height));
    rect.setAttribute("rx", "1");
  }

  // Keep hairline stepped telemetry polyline for data continuity & tests
  const line = ensureChild(svgElement, "polyline.speed-line", "polyline", "speed-line");
  line.setAttribute("fill", "none");
  line.setAttribute("points", geom.polyline || "");
}
