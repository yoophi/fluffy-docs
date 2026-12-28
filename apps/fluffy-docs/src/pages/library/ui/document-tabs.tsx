import { Menu } from "@tauri-apps/api/menu";
import { X } from "lucide-react";
import { useEffect, useRef, type KeyboardEvent, type MouseEvent } from "react";
import { nameOf, parentOf } from "../../../entities/folder";
import type { Browser } from "../../../features/browse";
import { dragSource, dropTarget } from "../../../features/manage-files";

const dragged = "application/x-fluffy-docs-tab";

/** The open documents. The name of the one that gives its place to the next document is slanted. */
export function DocumentTabs({ browser, report }: { browser: Browser; report: (message: string) => void }) {
  const { root, tabs: { paths, active, preview }, show, keep, close, moveTab } = browser;
  const list = useRef<HTMLDivElement>(null);
  const names = paths.map(nameOf);
  useEffect(() => { list.current?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [active, paths]);

  function onKeyDown(event: KeyboardEvent) {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step || event.metaKey || event.altKey || event.ctrlKey) return;
    event.preventDefault();
    const next = (paths.indexOf(active!) + step + paths.length) % paths.length;
    show(paths[next]);
    list.current?.querySelectorAll<HTMLElement>("[role=tab]")[next]?.focus();
  }

  async function openMenu(event: MouseEvent, path: string) {
    event.preventDefault();
    const others = paths.filter(item => item !== path), right = paths.slice(paths.indexOf(path) + 1);
    try {
      const menu = await Menu.new({
        items: [
          { text: "현재 탭 닫기", action: () => close(path) },
          { text: "다른 탭 모두 닫기", enabled: others.length > 0, action: () => close(...others) },
          { text: "우측 탭 닫기", enabled: right.length > 0, action: () => close(...right) },
        ],
      });
      await menu.popup();
    } catch (error) { report(String(error)); }
  }

  // The room after the last tab counts as the end of the row.
  return (
    <div ref={list} className="document-tabs" role="tablist" aria-label="열린 문서" onKeyDown={onKeyDown} {...dropTarget(from => moveTab(from, paths[paths.length - 1]), dragged)}>
      {paths.map((path, index) => (
        <div key={path} className="document-tab" role="presentation" data-preview={path === preview || undefined} title={path.slice(root.length + 1)}
          {...dragSource(path, dragged)} {...dropTarget(from => moveTab(from, path), dragged)}
          onDragStartCapture={event => { event.currentTarget.dataset.dragged = ""; }} onDragEnd={event => { delete event.currentTarget.dataset.dragged; }}
          onContextMenu={event => void openMenu(event, path)} onAuxClick={event => { if (event.button === 1) close(path); }}>
          <div role="tab" aria-selected={path === active} tabIndex={path === active ? 0 : -1} onClick={() => show(path)} onDoubleClick={() => keep(path)}>
            {names[index]}{names.indexOf(names[index]) !== names.lastIndexOf(names[index]) && <small>{nameOf(parentOf(path))}</small>}
          </div>
          <button type="button" tabIndex={-1} aria-label={`${names[index]} 닫기`} title="닫기 (⌘W)" onClick={() => close(path)}><X size={13} /></button>
        </div>
      ))}
    </div>
  );
}
