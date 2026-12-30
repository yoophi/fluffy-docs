import { listen } from "@tauri-apps/api/event";
import { useEffect, useMemo, useRef, useState } from "react";
import { foldersTo, hiddenAbove, listFolder, parentOf, withoutHidden, type Entry, type Folders, type Sort } from "../../../entities/folder";
import { closeTab, keepTab, moveTabs, noTabs, openTab, placeTab } from "./tabs";

export type View = "list" | "columns";
type Stored = { view: View; sort: Sort; showHidden: boolean; showDetails: boolean };

const key = (root: string) => `fluffy-docs.browse:${root}`;

function stored(root: string): Stored {
  try {
    const { view, sort, showHidden, showDetails } = JSON.parse(localStorage.getItem(key(root)) ?? "{}");
    return {
      view: view === "columns" ? "columns" : "list",
      sort: ["name", "modified", "size"].includes(sort?.by) ? { by: sort.by, descending: !!sort.descending } : { by: "name", descending: false },
      showHidden: showHidden === true,
      showDetails: showDetails === true,
    };
  } catch {
    return { view: "list", sort: { by: "name", descending: false }, showHidden: false, showDetails: false };
  }
}

/** What the file area of one directory shows. Folders are read when they are first opened. */
export function useBrowser(root: string) {
  const [settings, setSettings] = useState(() => stored(root));
  const { view, sort, showHidden, showDetails } = settings;
  const [folders, setFolders] = useState<Folders>(new Map());
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [selected, setSelected] = useState<Entry | null>(null);
  // The folder being looked at. It stays when the selected entry goes away.
  const [place, setPlace] = useState(root);
  const [tabs, setTabs] = useState(noTabs);
  const [error, setError] = useState("");
  const known = useRef(folders);
  const latest = useRef(selected);
  latest.current = selected;
  const latestTabs = useRef(tabs);
  latestTabs.current = tabs;
  const follower = useRef(follow);
  follower.current = follow;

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
      // A folder that comes back later starts closed and is read again when it is opened.
      const gone = (item: string) => item === path || item.startsWith(`${path}/`);
      put(next => { for (const item of [...next.keys()]) if (gone(item)) next.delete(item); });
      setExpanded(current => new Set([...current].filter(item => !gone(item))));
      if (path === root) setError(String(reason));
      return [];
    }
  }

  const refresh = async () => { await Promise.all([...known.current.keys()].map(read)); };
  const open = async (path: string) => known.current.get(path) ?? await read(path);

  useEffect(() => {
    void read(root);
    const stop = listen<{ paths: string[] }>("files-changed", ({ payload }) => {
      // Its patterns decide about every folder.
      if (payload.paths.some(path => path.endsWith("/.fluffydocsignore"))) return void refresh();
      for (const path of payload.paths) if (known.current.has(path)) void read(path);
    });
    const stopMoves = listen<{ from: string; to: string }>("document-moved", ({ payload }) => void follower.current(payload.from, payload.to));
    return () => { void stop.then(off => off()); void stopMoves.then(off => off()); };
  }, [root]);

  // The selection follows its folder: fresh details after a change, nothing once the file is gone.
  useEffect(() => {
    const siblings = selected && folders.get(parentOf(selected.path));
    if (siblings) setSelected(siblings.find(entry => entry.path === selected.path) ?? null);
  }, [folders]);

  useEffect(() => localStorage.setItem(key(root), JSON.stringify(settings)), [settings]);

  const remember = (next: Partial<Stored>) => setSettings(current => ({ ...current, ...next }));

  const expand = (paths: readonly string[]) => setExpanded(current => new Set([...current, ...paths]));

  function select(entry: Entry | null) {
    setSelected(entry);
    if (entry) setPlace(entry.isDir ? entry.path : parentOf(entry.path));
    if (entry?.isDir) void open(entry.path);
    else if (entry) setTabs(current => openTab(current, entry.path));
  }

  /** Brings an open document to the front, and the selection to its file. */
  function show(path: string) {
    const entry = known.current.get(parentOf(path))?.find(item => item.path === path);
    if (entry) expand(foldersTo(root, parentOf(path)));
    select(entry ?? null);
    setTabs(current => openTab(current, path));
  }

  function close(...paths: string[]) {
    // A menu may ask long after it was opened.
    const next = paths.reduce(closeTab, latestTabs.current);
    setTabs(next);
    if (next.active && next.active !== latestTabs.current.active) show(next.active);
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
    if (next === "list") expand(foldersTo(root, selected ? parentOf(selected.path) : place));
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

  /** Stays with an entry that was renamed or moved, and lets go of one that left this directory (`to` is null once it is trashed). */
  async function follow(from: string, to: string | null) {
    const kept = to?.startsWith(`${root}/`) ? to : null;
    const affected = (path: string) => path === from || path.startsWith(`${from}/`);
    const moved = (path: string) => !affected(path) ? path : kept && kept + path.slice(from.length);
    const selection = latest.current && moved(latest.current.path);
    const open = [...expanded].map(moved).filter(path => path !== null);
    put(next => { for (const path of [...next.keys()]) if (affected(path)) next.delete(path); });
    setExpanded(new Set(open));
    setTabs(current => moveTabs(current, moved));
    setPlace(current => moved(current) ?? parentOf(from));
    const changed = [parentOf(from), ...(kept ? [parentOf(kept)] : [])].filter(path => known.current.has(path));
    await Promise.all([...new Set([...changed, ...open.filter(path => !known.current.has(path))])].map(read));
    if (selection && affected(latest.current?.path ?? from)) await reveal(selection);
  }

  // Nothing in a folder that is out of sight stays selected, or a key could rename or trash it.
  const visible = useMemo(() => showHidden ? folders : withoutHidden(folders), [folders, showHidden]);
  const above = (path: string) => showHidden ? undefined : hiddenAbove(folders, path);
  const placeAbove = above(place);

  return {
    root, place: placeAbove ? parentOf(placeAbove) : place, folders: visible, selected: selected && above(selected.path) ? null : selected,
    allHidden: !!folders.get(root)?.length && !visible.get(root)?.length, refresh, showHidden, setShowHidden: (next: boolean) => remember({ showHidden: next }),
    showDetails, setShowDetails: (next: boolean) => remember({ showDetails: next }),
    follow, view, setView, sort, setSort: (next: Sort) => remember({ sort: next }), expanded, toggle, select, reveal, error,
    tabs, document: tabs.active, show, keep: (path: string) => setTabs(current => keepTab(current, path)), close,
    moveTab: (path: string, target: string) => setTabs(current => placeTab(current, path, target)),
  };
}

export type Browser = ReturnType<typeof useBrowser>;
