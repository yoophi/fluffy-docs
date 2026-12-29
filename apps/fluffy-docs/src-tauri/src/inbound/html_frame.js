// Runs at the end of each HTML document. The frame around it is cut off from the app, so shortcuts and links are reported.
addEventListener("keydown", event => {
  const { key, code, metaKey, ctrlKey, shiftKey, altKey, repeat } = event;
  if (metaKey ? !["KeyW", "KeyN", "Digit1", "Digit2", "Comma"].includes(code) : !ctrlKey || code !== "Tab") return;
  event.preventDefault();
  parent.postMessage({ shortcut: { key, code, metaKey, ctrlKey, shiftKey, altKey, repeat } }, "*");
}, true);
addEventListener("click", event => {
  const link = !event.defaultPrevented && event.target.closest?.("a");
  const href = link && (link.getAttribute("href") ?? link.getAttribute("xlink:href"));
  if (!href || href.startsWith("#")) return;
  event.preventDefault();
  parent.postMessage({ href }, "*");
});
// The message box of the app lies over the bottom of the page.
document.documentElement.style.paddingBlockEnd = "96px";
