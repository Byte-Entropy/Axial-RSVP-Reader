/**
 * UltraSpeedReader Browser Bookmarklet
 *
 * Drag/save as a browser bookmark URL (prefixed with `javascript:`).
 * Extracts clean main-article prose from the active tab (stripping nav/header/footer/aside)
 * and copies it to your clipboard so you can press Ctrl+V directly in UltraSpeedReader.
 */
(() => {
  const root =
    document.querySelector("article") ||
    document.querySelector("main") ||
    document.body;
  const clone = root.cloneNode(true);
  clone
    .querySelectorAll("script,style,noscript,nav,header,footer,aside,svg,form,iframe")
    .forEach((el) => el.remove());

  const title = document.title ? `# ${document.title.trim()}\n\n` : "";
  const blocks = [];
  clone.querySelectorAll("h1,h2,h3,h4,p,li,blockquote").forEach((el) => {
    const txt = (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim();
    if (!txt) return;
    const tag = el.tagName.toLowerCase();
    if (tag === "h1") blocks.push(`# ${txt}`);
    else if (tag === "h2") blocks.push(`## ${txt}`);
    else if (tag === "h3") blocks.push(`### ${txt}`);
    else blocks.push(txt);
  });

  const output = title + (blocks.length ? blocks.join("\n\n") : (clone.innerText || "").trim());
  navigator.clipboard.writeText(output).then(
    () => alert("UltraSpeedReader: Article copied! Press Ctrl+V in UltraSpeedReader."),
    () => prompt("Copy article text for UltraSpeedReader:", output.slice(0, 2000))
  );
})();
