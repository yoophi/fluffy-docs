import { ChevronRight, FileText, Folder } from "lucide-react";
import { Fragment, useEffect, useId, useRef, type KeyboardEvent } from "react";
import { foldersTo, parentOf, sortEntries, type Entry } from "../../../entities/folder";
import type { Browser } from "../model/use-browser";
import { useWidths } from "../model/widths";
import type { EntryTools } from "./entry-tools";
import { formatDate, formatSize } from "./format";
import { WidthHandle } from "./width-handle";

const usual = 210;

export function ColumnView({ browser, tools }: { browser: Browser; tools: EntryTools }) {
  const { root, place, folders, sort, selected, select } = browser;
  const { widths, setWidths } = useWidths(root);
  const id = useId();
  const view = useRef<HTMLDivElement>(null);
  const paths = foldersTo(root, place);
  const entriesOf = (path: string) => sortEntries(folders.get(path) ?? [], sort);

  useEffect(() => { view.current?.scrollTo({ left: view.current.scrollWidth }); }, [paths.length]);
  useEffect(() => { document.getElementById(`${id}-${selected?.path}`)?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [selected?.path]);

  function onKeyDown(event: KeyboardEvent) {
    if (event.target !== event.currentTarget || event.metaKey || event.altKey || event.ctrlKey) return;
    const siblings = entriesOf(selected ? parentOf(selected.path) : place);
    const index = siblings.findIndex(entry => entry.path === selected?.path);
    let next: Entry | undefined;
    if (event.key === "ArrowDown") next = siblings[index + 1];
    else if (event.key === "ArrowUp") next = siblings[index < 0 ? siblings.length - 1 : index - 1];
    else if (event.key === "ArrowRight") next = selected?.isDir ? entriesOf(selected.path)[0] : undefined;
    else if (event.key === "ArrowLeft") {
      const parent = selected ? parentOf(selected.path) : place;
      next = folders.get(parentOf(parent))?.find(entry => entry.path === parent);
    } else return;
    event.preventDefault();
    if (next) select(next);
  }

  return (
    <div ref={view} className="column-view" role="tree" aria-label="파일" tabIndex={0} aria-activedescendant={selected ? `${id}-${selected.path}` : undefined} onKeyDown={onKeyDown}>
      {paths.map((path, level) => (
        <Fragment key={path}>
          <div {...tools.folder(path)} className="column" style={{ width: widths[level] ?? usual }} role="group" aria-label={path.slice(path.lastIndexOf("/") + 1)}>
            {entriesOf(path).map(entry => {
              const open = entry.path === paths[level + 1];
              return (
                <div key={entry.path} {...tools.entry(entry)} id={`${id}-${entry.path}`} className="column-entry" role="treeitem" aria-level={level + 1}
                  aria-selected={entry.path === selected?.path} aria-expanded={entry.isDir ? open : undefined} data-open={open || undefined} onClick={() => select(entry)}
                  onDoubleClick={() => { if (!entry.isDir) browser.keep(entry.path); }}>
                  {entry.isDir ? <Folder size={15} aria-hidden="true" /> : <FileText size={15} aria-hidden="true" />}
                  {tools.name(entry)}
                  {entry.isDir && <ChevronRight size={13} aria-hidden="true" />}
                  {browser.showDetails && <small>{formatDate(entry.modified)}{!entry.isDir && ` · ${formatSize(entry.size)}`}</small>}
                </div>
              );
            })}
          </div>
          <WidthHandle label={`${path.slice(path.lastIndexOf("/") + 1)} 열`} width={widths[level] ?? usual} resize={width => setWidths({ [level]: width })} reset={() => setWidths({ [level]: usual })} />
        </Fragment>
      ))}
    </div>
  );
}
