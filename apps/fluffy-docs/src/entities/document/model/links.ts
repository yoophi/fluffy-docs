/** The address of a link. Links in Mermaid charts only have the SVG attribute. */
export const linkAddress = (link: Pick<Element, "getAttribute">) => link.getAttribute("href") ?? link.getAttribute("xlink:href");

/** Whether a change of `paths` can concern a file: its own path, or a folder around it that was moved or deleted. */
export const touches = (paths: readonly string[], file: string) => paths.some(path => file === path || file.startsWith(`${path}/`));
