import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { IconButton } from "@yoophi/app-kit-react";
import { extractTocEntries, parseMarkdownToBlocks, stripInlineMarkdown, type MarkdownBlock } from "@yoophi/markdown-annotation-core";
import { MarkdownToc, MarkdownViewer, scrollToBlock, type MarkdownViewerComponents } from "@yoophi/markdown-annotation-react";
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { followLink, readDocument, type DocumentFile, type LinkTarget } from "..";
import { keepSelected, select } from "../model/blocks";
import { findHeading } from "../model/heading";
import { linkAddress, touches } from "../model/links";
import { mermaidDialog } from "./mermaid-dialog";
import "./document-view.css";

// Apart from the charts, the viewer only uses these for its annotation toolbar, which document-view.css hides.
const components: MarkdownViewerComponents = {
  MermaidExpandedDialog: mermaidDialog,
  Button: ({ variant: _variant, size: _size, "aria-label": label = "", ...props }) => <IconButton aria-label={label} {...props} />,
  Tooltip: ({ children }) => children,
};

/** The absolute path of a file a document names relative to itself. */
function localPath(document: string, src: string) {
  const folder = document.slice(0, document.lastIndexOf("/") + 1).split("/").map(encodeURIComponent).join("/");
  return decodeURIComponent(new URL(src, `file://${folder}`).pathname);
}

/**
 * A document, kept up to date with its file. `target` is the last link that was followed; it may lead to a heading here.
 * `onOpen` receives the documents its links lead to. `onAsk` is called when the user picked a block to write about.
 */
export function DocumentView({ path, target, wide, toc, selected, onSelect, onAsk, onOpen, report }: {
  path: string; target: LinkTarget | null; wide: boolean; toc: boolean; selected: MarkdownBlock[]; onSelect: (blocks: MarkdownBlock[]) => void; onAsk: () => void;
  onOpen: (target: LinkTarget) => void; report: (message: string) => void;
}) {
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
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => { if (touches(payload.paths, path)) void load(); });
    return () => { current = false; void stop.then(off => off()); };
  }, [path]);

  // react-markdown drops `asset:` addresses, so local images get theirs after rendering.
  useLayoutEffect(() => {
    if (!file) return;
    for (const image of container.current?.querySelectorAll("img") ?? []) {
      const src = image.getAttribute("src") ?? "";
      // The CSP blocks these. React keeps the element when the file changes, so its text may be marked already.
      if (/^https?:/i.test(src) && !image.alt.startsWith("외부 이미지(")) image.alt = `외부 이미지(불러오지 않음): ${image.alt || src}`;
      if (/^[a-z][a-z\d+.-]*:/i.test(src)) continue;
      try { image.src = convertFileSrc(localPath(file.path, src)); } catch { /* a malformed address stays a broken image */ }
    }
  }, [blocks]);

  useEffect(() => { if (selected.length) onSelect(keepSelected(selected, blocks)); }, [blocks]);

  // The viewer draws each block with its ID. Marking them here saves drawing the whole document for each click.
  const shells = () => [...container.current?.querySelectorAll<HTMLElement>("[data-block-id]") ?? []];
  useLayoutEffect(() => {
    const ids = new Set(selected.map(block => block.id));
    for (const shell of shells()) {
      if (ids.has(shell.dataset.blockId!)) shell.setAttribute("aria-current", "true");
      else shell.removeAttribute("aria-current");
    }
  }, [blocks, selected]);
  // One block at a time can be reached with Tab; the arrow keys go on from there.
  useLayoutEffect(() => shells().forEach((shell, index) => { shell.tabIndex = index ? -1 : 0; }), [blocks]);

  const blockOf = (element: Element) => {
    const id = element.closest<HTMLElement>("[data-block-id]")?.dataset.blockId;
    return blocks.find(block => block.id === id);
  };

  function pick(event: MouseEvent) {
    // A click that ends a text selection, or one on a control of a chart, is not about the block.
    if (!window.getSelection()?.isCollapsed || (event.target as Element).closest("button, summary")) return;
    const chart = (event.target as Element).closest("[data-mermaid-status=rendered] svg");
    if (chart && !event.metaKey) return chart.closest("[data-mermaid-expanded-view]")?.querySelector<HTMLElement>("[data-mermaid-expanded-trigger]")?.click();
    const block = blockOf(event.target as Element);
    if (!block) return void (event.metaKey || onSelect([]));
    onSelect(select(selected, block, event.metaKey));
    onAsk();
  }

  function onKeyDown(event: KeyboardEvent) {
    const shell = event.target as HTMLElement;
    if (!shell.matches("[data-block-id]")) return;
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step) {
      const all = shells(), next = all[all.indexOf(shell) + step];
      if (next) { shell.tabIndex = -1; next.tabIndex = 0; next.focus(); }
    } else if (event.key === " ") onSelect(select(selected, blockOf(shell)!, true));
    else if (event.key === "Enter") onAsk();
    else return;
    event.preventDefault();
  }

  function showHeading(heading: string) {
    const headings = blocks.filter(block => block.type === "heading").map(block => ({ id: block.id, text: stripInlineMarkdown(block.content) }));
    const id = findHeading(headings, heading);
    if (id) scrollToBlock(container.current, id);
    else report(`소제목을 찾지 못했습니다: ${heading}`);
  }

  const loaded = file?.path;
  useEffect(() => {
    if (loaded === path && target?.path === path && target.heading) showHeading(target.heading);
  }, [target, loaded]);

  // Every link is handled here: the viewer itself only passes on those starting with `./`.
  function follow(event: MouseEvent) {
    const link = (event.target as Element).closest("a");
    const href = link && linkAddress(link);
    if (href == null) return;
    event.preventDefault();
    event.stopPropagation();
    if (!href.startsWith("#")) return void followLink(path, href, onOpen, report);
    try { showHeading(decodeURIComponent(href.slice(1))); } catch { showHeading(href.slice(1)); }
  }

  const content = useMemo(() => <MarkdownViewer blocks={blocks} components={components} />, [blocks]);
  const entries = useMemo(() => extractTocEntries(blocks), [blocks]);
  if (error) return <p className="library-note" role="alert">{error}</p>;
  return (
    <div className="document-view" data-wide={wide || undefined}>
      <div ref={container} className="document-text" onClickCapture={follow} onClick={pick} onKeyDown={onKeyDown}>{content}</div>
      {toc && file && (
        <aside className="document-toc" aria-label="목차">
          {entries.length ? <MarkdownToc entries={entries} onEntrySelect={entry => scrollToBlock(container.current, entry.blockId)} /> : <p>소제목이 없습니다.</p>}
        </aside>
      )}
    </div>
  );
}
