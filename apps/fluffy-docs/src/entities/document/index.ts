import { invoke } from "@tauri-apps/api/core";

export type DocumentFile = { path: string; text: string; version: string };
export type LinkTarget = { path: string; heading: string | null };

export const readDocument = (path: string) => invoke<DocumentFile>("read_document", { path });
/** Where a relative link or a wikilink of a document leads, or null when no document matches. */
export const resolveLink = (from: string, href: string) => invoke<LinkTarget | null>("resolve_link", { from, href });
export const openExternal = (url: string) => invoke<void>("open_external", { url });

export { DocumentView } from "./ui/document-view";
