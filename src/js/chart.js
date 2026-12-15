const SVG_NS = "http://www.w3.org/2000/svg";
export const MAX_CHART_WINDOW = 200;

export function buildChartGeometry(samples, targetWpm, width = 360, height = 76) {
  const padX = 8;
  const padTop = 14;
  const padBottom = 8;
  const innerW = Math.max(1, width - padX * 2);
  const innerH = Math.max(1, height - padTop - padBottom);
  const baselineY = padTop + innerH;

  const windowed =
    samples && samples.length > MAX_CHART_WINDOW
      ? samples.slice(samples.length - MAX_CHART_WINDOW)
      : samples || [];

  if (windowed.length === 0) {
    return {
      points: [],
      polyline: "",
      areaPath: "",
      targetY: padTop + innerH / 2,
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
    return Number((padTop + innerH * (1 - norm)).toFixed(2));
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

  const polyline = points.map((p) => `${p.x},${p.y}`).join(" ");

  return {
    points,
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
 * Renders a crisp, solid continuous monochrome line graph with a dotted
 * target/max datum line and inline max WPM label (zero area fill, zero multi-color clutter).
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

  const targetLabel = ensureChild(svgElement, "text.target-label", "text", "target-label");
  targetLabel.setAttribute("x", String(width - 10));
  targetLabel.setAttribute("y", String(Math.max(11, geom.targetY - 3)));
  targetLabel.setAttribute("text-anchor", "end");
  targetLabel.textContent = `MAX ${geom.maxWpm} WPM`;

  const line = ensureChild(svgElement, "polyline.speed-line", "polyline", "speed-line");
  line.setAttribute("fill", "none");
  line.setAttribute("points", geom.polyline || "");
}
