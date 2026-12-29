/** Whether a link written in an HTML document leads anywhere but to a file beside it. Browsers ignore blanks and line breaks in a scheme. */
export const leavesDirectory = (href: string) => /^(?:[a-z][a-z\d+.-]*:|[\\/]{2})/i.test(href.replace(/[\0-\x20]/g, ""));

/** The shortcut of the app that a page reports. It may report anything, so other keys are dropped. */
export function shortcutOf(data: unknown): KeyboardEventInit | null {
  const { key, code, metaKey, ctrlKey, shiftKey, altKey, repeat } = (data ?? {}) as Record<string, unknown>;
  if (typeof key !== "string" || typeof code !== "string") return null;
  const known = metaKey === true ? ["KeyW", "KeyN", "Digit1", "Digit2", "Comma"].includes(code) : ctrlKey === true && code === "Tab";
  return known ? { key, code, metaKey: !!metaKey, ctrlKey: !!ctrlKey, shiftKey: !!shiftKey, altKey: !!altKey, repeat: !!repeat } : null;
}
