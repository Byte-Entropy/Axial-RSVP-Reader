const SVG_NS = "http://www.w3.org/2000/svg";
export const MAX_CHART_WINDOW = 200;

export function buildChartGeometry(samples, targetWpm, width = 360, height = 88) {
  const padX = 10;
  const padY = 10;
  const innerW = Math.max(1, width - padX * 2);
  const innerH = Math.max(1, height - padY * 2);

  const windowed =
    samples && samples.length > MAX_CHART_WINDOW
      ? samples.slice(samples.length - MAX_CHART_WINDOW)
      : samples || [];

  if (windowed.length === 0) {
    return {
      points: [],
      polyline: "",
      areaPath: "",
      targetY: padY + innerH / 2,
      minWpm: 0,
      maxWpm: targetWpm || 260,
    };
  }

  const wpms = windowed.map((s) => s.wpm);
  const maxWpm = Math.max(targetWpm || 260, ...wpms, 100);
  const minWpm = Math.max(0, Math.min(...wpms, Math.floor(maxWpm * 0.3)));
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

  const polyline = points.map((p) => `${p.x},${p.y}`).join(" ");
  const baselineY = padY + innerH;
  const areaPath =
    points.length > 1
      ? `M ${points[0].x},${baselineY} L ${points.map((p) => `${p.x},${p.y}`).join(" L ")} L ${points[points.length - 1].x},${baselineY} Z`
      : "";

  return {
    points,
    polyline,
    areaPath,
    targetY: yFor(targetWpm || maxWpm),
    minWpm,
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
 * Updates the inline SVG speed chart in-place (reusing DOM nodes and capping
 * to a 200-word sliding window so 90,000-word books stay 60fps).
 */
export function renderSpeedChart(svgElement, samples, targetWpm) {
  if (!svgElement) return;
  const width = 360;
  const height = 88;
  if (svgElement.getAttribute("viewBox") !== `0 0 ${width} ${height}`) {
    svgElement.setAttribute("viewBox", `0 0 ${width} ${height}`);
  }

  const geom = buildChartGeometry(samples, targetWpm, width, height);

  const targetLine = ensureChild(svgElement, "line.target-line", "line", "target-line");
  targetLine.setAttribute("x1", "10");
  targetLine.setAttribute("x2", String(width - 10));
  targetLine.setAttribute("y1", String(geom.targetY));
  targetLine.setAttribute("y2", String(geom.targetY));

  const area = ensureChild(svgElement, "path.speed-area", "path", "speed-area");
  area.setAttribute("d", geom.areaPath || "");

  const line = ensureChild(svgElement, "polyline.speed-line", "polyline", "speed-line");
  line.setAttribute("fill", "none");
  line.setAttribute("points", geom.polyline || "");

  const dot = ensureChild(svgElement, "circle.speed-dot", "circle", "speed-dot");
  if (geom.points.length > 0) {
    const last = geom.points[geom.points.length - 1];
    dot.setAttribute("cx", String(last.x));
    dot.setAttribute("cy", String(last.y));
    dot.setAttribute("r", "3.2");
    dot.style.display = "";
  } else {
    dot.style.display = "none";
  }
}
