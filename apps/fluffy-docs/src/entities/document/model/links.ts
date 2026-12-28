/** The address of a link. Links in Mermaid charts only have the SVG attribute. */
export const linkAddress = (link: Pick<Element, "getAttribute">) => link.getAttribute("href") ?? link.getAttribute("xlink:href");
