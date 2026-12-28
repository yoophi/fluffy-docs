import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { foldersTo, listFolder, parentOf, type Entry, type Folders, type Sort } from "../../../entities/folder";

export type View = "list" | "columns";
type Stored = { view: View; sort: Sort };

const key = (root: string) => `fluffy-docs.browse:${root}`;

function stored(root: string): Stored {
  try {
    const { view, sort } = JSON.parse(localStorage.getItem(key(root)) ?? "{}");
    return {
      view: view === "columns" ? "columns" : "list",
      sort: ["name", "modified", "size"].includes(sort?.by) ? { by: sort.by, descending: !!sort.descending } : { by: "name", descending: false },
    };
  } catch {
    return { view: "list", sort: { by: "name", descending: false } };
  }
}

/** What the file area of one directory shows. Folders are read when they are first opened. */
export function useBrowser(root: string) {
  const [{ view, sort }, setStored] = useState(() => stored(root));
  const [folders, setFolders] = useState<Folders>(new Map());
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [selected, setSelected] = useState<Entry | null>(null);
  const [document, setDocument] = useState<string | null>(null);
  const [error, setError] = useState("");
  const known = useRef(folders);

  function put(change: (next: Map<string, readonly Entry[]>) => void) {
    const next = new Map(known.current);
    change(next);
    known.current = next;
    setFolders(next);
  }

  async function read(path: string): Promise<readonly Entry[]> {
    try {
      const entries = await listFolder(path);
      put(next => next.set(path, entries));
      if (path === root) setError("");
      return entries;
    } catch (reason) {
      put(next => next.delete(path));
      if (path === root) setError(String(reason));
      return [];
    }
  }

  const open = async (path: string) => known.current.get(path) ?? await read(path);

  useEffect(() => {
    void read(root);
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => {
      for (const path of payload.paths) if (known.current.has(path)) void read(path);
    });
    return () => { void stop.then(off => off()); };
  }, [root]);

  // The selection follows its folder: fresh details after a change, nothing once the file is gone.
  useEffect(() => {
    const siblings = selected && folders.get(parentOf(selected.path));
    if (siblings) setSelected(siblings.find(entry => entry.path === selected.path) ?? null);
  }, [folders]);

  function remember(next: Partial<Stored>) {
    const value = { view, sort, ...next };
    localStorage.setItem(key(root), JSON.stringify(value));
    setStored(value);
  }

  const expand = (paths: readonly string[]) => setExpanded(current => new Set([...current, ...paths]));

  function select(entry: Entry | null) {
    setSelected(entry);
    if (entry?.isDir) void open(entry.path);
    else if (entry) setDocument(entry.path);
  }

  function toggle(path: string) {
    void open(path);
    setExpanded(current => {
      const next = new Set(current);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  }

  function setView(next: View) {
    // Columns reach folders the list has not expanded yet.
    if (next === "list" && selected) expand(foldersTo(root, parentOf(selected.path)));
    remember({ view: next });
  }

  /** Shows a file or folder that may lie in folders not opened yet. */
  async function reveal(path: string) {
    const parents = foldersTo(root, parentOf(path));
    let siblings: readonly Entry[] = [];
    // Read again: the file may have been made a moment ago.
    for (const parent of parents) siblings = parent === parents[parents.length - 1] ? await read(parent) : await open(parent);
    expand(parents);
    const entry = siblings.find(item => item.path === path);
    if (entry) select(entry);
  }

  return { root, view, setView, sort, setSort: (next: Sort) => remember({ sort: next }), folders, expanded, toggle, selected, select, document, setDocument, reveal, error };
}

export type Browser = ReturnType<typeof useBrowser>;
