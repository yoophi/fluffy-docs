import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { parseMarkdownToBlocks, stripInlineMarkdown } from "@yoophi/markdown-annotation-core";
import { MarkdownViewer, scrollToBlock, type MarkdownViewerComponents } from "@yoophi/markdown-annotation-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { openExternal, readDocument, resolveLink, type DocumentFile, type LinkTarget } from "..";
import { findHeading } from "../model/heading";
import "./document-view.css";

// The viewer only uses these for its annotation toolbar, which document-view.css hides.
const components: MarkdownViewerComponents = {
  Button: ({ variant: _variant, size: _size, ...props }) => <button {...props} />,
  Tooltip: ({ children }) => children,
};

/** The absolute path of a file a document names relative to itself. */
function localPath(document: string, src: string) {
  const folder = document.slice(0, document.lastIndexOf("/") + 1).split("/").map(encodeURIComponent).join("/");
  return decodeURIComponent(new URL(src, `file://${folder}`).pathname);
}

/**
 * A document, kept up to date with its file. `target` names it, with the heading to show.
 * `onOpen` receives the documents its links lead to.
 */
export function DocumentView({ target, onOpen, report }: { target: LinkTarget; onOpen: (target: LinkTarget) => void; report: (message: string) => void }) {
  const { path } = target;
  const [file, setFile] = useState<DocumentFile | null>(null);
  const [error, setError] = useState("");
  const container = useRef<HTMLDivElement>(null);
  const blocks = useMemo(() => parseMarkdownToBlocks(file?.text.replace(/^\uFEFF/, "") ?? ""), [file?.text]);

  useEffect(() => {
    let current = true;
    const load = () => readDocument(path).then(
      next => { if (current) { setFile(old => old?.path === next.path && old.version === next.version ? old : next); setError(""); } },
      reason => { if (current) { setFile(null); setError(String(reason)); } },
    );
    void load();
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => { if (payload.paths.includes(path)) void load(); });
    return () => { current = false; void stop.then(off => off()); };
  }, [path]);

  // react-markdown drops `asset:` addresses, so local images get theirs after rendering.
  useLayoutEffect(() => {
    if (!file) return;
    for (const image of container.current?.querySelectorAll("img") ?? []) {
      const src = image.getAttribute("src") ?? "";
      if (/^[a-z][a-z\d+.-]*:/i.test(src)) continue;
      try { image.src = convertFileSrc(localPath(file.path, src)); } catch { /* a malformed address stays a broken image */ }
    }
  }, [blocks]);

  function showHeading(heading: string) {
    const headings = blocks.filter(block => block.type === "heading").map(block => ({ id: block.id, text: stripInlineMarkdown(block.content) }));
    const id = findHeading(headings, heading);
    if (id) scrollToBlock(container.current, id);
    else report(`소제목을 찾지 못했습니다: ${heading}`);
  }

  const loaded = file?.path;
  useEffect(() => {
    if (loaded !== path) return;
    if (target.heading) showHeading(target.heading);
    else container.current?.scrollTo({ top: 0 });
  }, [target, loaded]);

  // Every link is handled here: the viewer itself only passes on those starting with `./`.
  async function follow(event: MouseEvent) {
    const href = (event.target as Element).closest("a")?.getAttribute("href");
    if (href == null) return;
    event.preventDefault();
    event.stopPropagation();
    try {
      if (href.startsWith("#")) showHeading(decodeURIComponent(href.slice(1)));
      else if (/^[a-z][a-z\d+.-]*:/i.test(href)) await openExternal(href);
      else {
        const found = await resolveLink(path, href);
        if (found) onOpen(found);
        else report(`문서를 찾지 못했습니다: ${decodeURIComponent(href).replace(/^\.\//, "")}`);
      }
    } catch (reason) { report(String(reason)); }
  }

  const content = useMemo(() => <MarkdownViewer blocks={blocks} components={components} />, [blocks]);
  if (error) return <p className="library-note" role="alert">{error}</p>;
  return <div ref={container} className="document-view" onClickCapture={follow}>{content}</div>;
}
