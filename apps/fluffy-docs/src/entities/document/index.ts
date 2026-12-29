import { invoke } from "@tauri-apps/api/core";

export type { MarkdownBlock } from "@yoophi/markdown-annotation-core";
export { select } from "./model/blocks";

export type DocumentFile = { path: string; text: string; version: string };
export type LinkTarget = { path: string; heading: string | null };

export const readDocument = (path: string) => invoke<DocumentFile>("read_document", { path });
/** `ticket` is an address that works once. */
export type Page = { version: string; ticket: string };
/** Gets an HTML document ready for a frame, or null while it still has the version `known`. */
export const openPage = (path: string, known: string | null) => invoke<Page | null>("open_page", { path, known });
/** Where a relative link or a wikilink of a document leads, or null when no document matches. */
export const resolveLink = (from: string, href: string) => invoke<LinkTarget | null>("resolve_link", { from, href });
/** Tells agents what the user is looking at. */
export const reportContext = (root: string, document: string | null) => invoke<void>("report_context", { root, document });
export const openExternal = (url: string) => invoke<void>("open_external", { url });

/** Follows a link written in the document `from`: a web page in the browser, another document through `onOpen`. */
export async function followLink(from: string, href: string, onOpen: (target: LinkTarget) => void, report: (message: string) => void) {
  try {
    if (/^[a-z][a-z\d+.-]*:/i.test(href)) return await openExternal(href);
    const found = await resolveLink(from, href);
    if (found) onOpen(found);
    else report(`문서를 찾지 못했습니다: ${decodeURIComponent(href).replace(/^\.\//, "")}`);
  } catch (reason) { report(String(reason)); }
}

export const isHtml = (path: string) => /\.html?$/i.test(path);

export { DocumentView } from "./ui/document-view";
export { HtmlView } from "./ui/html-view";
