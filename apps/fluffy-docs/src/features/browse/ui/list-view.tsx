import { ChevronRight, FileText, Folder } from "lucide-react";
import { useEffect, useId, type KeyboardEvent } from "react";
import { listRows, parentOf, type Entry, type Sort } from "../../../entities/folder";
import type { Browser } from "../model/use-browser";
import { narrowest, useWidths } from "../model/widths";
import type { EntryTools } from "./entry-tools";
import { formatDate, formatSize } from "./format";
import { WidthHandle } from "./width-handle";

const columns: { by: Sort["by"]; label: string }[] = [{ by: "name", label: "이름" }, { by: "modified", label: "수정일" }, { by: "size", label: "크기" }];
const usual = { modified: 150, size: 72 };
// The name takes what the other columns leave, down to this. Below it the list scrolls sideways.
const nameWidth = 120;

export function ListView({ browser, tools }: { browser: Browser; tools: EntryTools }) {
  const { root, folders, expanded, sort, selected, select, toggle } = browser;
  const { widths, setWidths } = useWidths(root);
  const { modified, size } = { ...usual, ...widths };
  const id = useId();
  const rows = listRows(root, folders, expanded, sort);
  const index = rows.findIndex(row => row.entry.path === selected?.path);

  useEffect(() => { document.getElementById(`${id}-${index}`)?.scrollIntoView({ block: "nearest" }); }, [index]);

  function onKeyDown(event: KeyboardEvent) {
    if (event.target !== event.currentTarget || event.metaKey || event.altKey || event.ctrlKey) return;
    const current = rows[index]?.entry;
    let next: Entry | undefined;
    if (event.key === "ArrowDown") next = rows[index + 1]?.entry;
    else if (event.key === "ArrowUp") next = rows[index < 0 ? rows.length - 1 : index - 1]?.entry;
    else if (event.key === "Home") next = rows[0]?.entry;
    else if (event.key === "End") next = rows[rows.length - 1]?.entry;
    else if (event.key === "ArrowRight" && current?.isDir) {
      if (!expanded.has(current.path)) toggle(current.path);
      else if (rows[index + 1]?.depth > rows[index].depth) next = rows[index + 1].entry;
    } else if (event.key === "ArrowLeft" && current) {
      if (current.isDir && expanded.has(current.path)) toggle(current.path);
      else next = rows.find(row => row.entry.path === parentOf(current.path))?.entry;
    } else return;
    event.preventDefault();
    if (next) select(next);
  }

  return (
    <table className="list-view" style={{ minWidth: nameWidth + modified + size }} role="treegrid" aria-label="파일" tabIndex={0} aria-activedescendant={index < 0 ? undefined : `${id}-${index}`} onKeyDown={onKeyDown}>
      <thead>
        <tr>
          {columns.map(({ by, label }) => (
            <th key={by} scope="col" style={{ width: by === "name" ? undefined : by === "modified" ? modified : size }} aria-sort={sort.by !== by ? undefined : sort.descending ? "descending" : "ascending"}>
              <button type="button" onClick={() => browser.setSort({ by, descending: sort.by === by ? !sort.descending : by !== "name" })}>
                {label}{sort.by === by && <span aria-hidden="true">{sort.descending ? "↓" : "↑"}</span>}
              </button>
              {by === "name" && <WidthHandle label="수정일" width={modified} reverse limit={name => modified + name.offsetWidth - nameWidth}
                resize={width => setWidths({ modified: width })} reset={() => setWidths({ modified: usual.modified })} />}
              {by === "modified" && <WidthHandle label="수정일과 크기" width={modified} limit={() => modified + size - narrowest}
                resize={width => setWidths({ modified: width, size: modified + size - width })} reset={() => setWidths(usual)} />}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map(({ entry, depth }, position) => (
          <tr key={entry.path} {...tools.entry(entry)} id={`${id}-${position}`} aria-level={depth + 1} aria-selected={position === index}
            aria-expanded={entry.isDir ? expanded.has(entry.path) : undefined}
            onClick={() => select(entry)} onDoubleClick={() => { if (entry.isDir) toggle(entry.path); else browser.keep(entry.path); }}>
            <td>
              <span className="entry-name" style={{ paddingInlineStart: depth * 16 }}>
                {entry.isDir
                  ? <button type="button" tabIndex={-1} className="entry-toggle" aria-label={`${entry.name} ${expanded.has(entry.path) ? "접기" : "펼치기"}`}
                      onClick={event => { event.stopPropagation(); toggle(entry.path); }} onDoubleClick={event => event.stopPropagation()}><ChevronRight size={14} /></button>
                  : <span className="entry-toggle" />}
                {entry.isDir ? <Folder size={15} aria-hidden="true" /> : <FileText size={15} aria-hidden="true" />}
                {tools.name(entry)}
              </span>
            </td>
            <td>{formatDate(entry.modified)}</td>
            <td>{entry.isDir ? "--" : formatSize(entry.size)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
