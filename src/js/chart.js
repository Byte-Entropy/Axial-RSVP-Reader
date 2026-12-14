const SVG_NS = "http://www.w3.org/2000/svg";

export function buildChartGeometry(samples, targetWpm, width = 360, height = 88) {
  const padX = 10;
  const padY = 10;
  const innerW = Math.max(1, width - padX * 2);
  const innerH = Math.max(1, height - padY * 2);

  if (!samples || samples.length === 0) {
    return {
      points: [],
      polyline: "",
      areaPath: "",
      targetY: padY + innerH / 2,
      minWpm: 0,
      maxWpm: targetWpm || 260,
    };
  }

  const wpms = samples.map((s) => s.wpm);
  const maxWpm = Math.max(targetWpm || 260, ...wpms, 100);
  const minWpm = Math.max(0, Math.min(...wpms, Math.floor(maxWpm * 0.3)));
  const span = Math.max(50, maxWpm - minWpm);

  const yFor = (wpm) => {
    const norm = (wpm - minWpm) / span;
    return Number((padY + innerH * (1 - norm)).toFixed(2));
  };

  const count = samples.length;
  const points = samples.map((s, idx) => {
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

export function renderSpeedChart(svgElement, samples, targetWpm) {
  if (!svgElement) return;
  const width = 360;
  const height = 88;
  svgElement.setAttribute("viewBox", `0 0 ${width} ${height}`);
  svgElement.innerHTML = "";

  const doc = svgElement.ownerDocument;
  const geom = buildChartGeometry(samples, targetWpm, width, height);

  // Target WPM dashed guide line
  const targetLine = doc.createElementNS(SVG_NS, "line");
  targetLine.setAttribute("class", "target-line");
  targetLine.setAttribute("x1", "10");
  targetLine.setAttribute("x2", String(width - 10));
  targetLine.setAttribute("y1", String(geom.targetY));
  targetLine.setAttribute("y2", String(geom.targetY));
  svgElement.appendChild(targetLine);

  if (geom.areaPath) {
    const area = doc.createElementNS(SVG_NS, "path");
    area.setAttribute("class", "speed-area");
    area.setAttribute("d", geom.areaPath);
    svgElement.appendChild(area);
  }

  if (geom.polyline) {
    const line = doc.createElementNS(SVG_NS, "polyline");
    line.setAttribute("class", "speed-line");
    line.setAttribute("fill", "none");
    line.setAttribute("points", geom.polyline);
    svgElement.appendChild(line);
  }

  if (geom.points.length > 0) {
    const last = geom.points[geom.points.length - 1];
    const dot = doc.createElementNS(SVG_NS, "circle");
    dot.setAttribute("class", "speed-dot");
    dot.setAttribute("cx", String(last.x));
    dot.setAttribute("cy", String(last.y));
    dot.setAttribute("r", "3.2");
    svgElement.appendChild(dot);
  }
}
