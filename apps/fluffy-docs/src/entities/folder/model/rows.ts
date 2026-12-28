export type Entry = { name: string; path: string; isDir: boolean; modified: number; size: number; hidden: boolean };
export type Sort = { by: "name" | "modified" | "size"; descending: boolean };
/** The folders read so far, by path. */
export type Folders = ReadonlyMap<string, readonly Entry[]>;

const { compare } = new Intl.Collator("ko", { numeric: true });

/** Folders first, then the chosen column; ties are settled by name. */
export function sortEntries(entries: readonly Entry[], { by, descending }: Sort): Entry[] {
  const direction = descending ? -1 : 1;
  return [...entries].sort((a, b) =>
    Number(b.isDir) - Number(a.isDir)
    || (by === "name" ? direction * compare(a.name, b.name) : direction * (a[by] - b[by]) || compare(a.name, b.name)));
}

export function listRows(root: string, folders: Folders, expanded: ReadonlySet<string>, sort: Sort, depth = 0): { entry: Entry; depth: number }[] {
  return sortEntries(folders.get(root) ?? [], sort).flatMap(entry => [
    { entry, depth },
    ...(entry.isDir && expanded.has(entry.path) ? listRows(entry.path, folders, expanded, sort, depth + 1) : []),
  ]);
}

/** The outermost hidden entry that is `path` or holds it. */
export const hiddenAbove = (folders: Folders, path: string) =>
  [...folders.values()].flat().filter(entry => entry.hidden && (path === entry.path || path.startsWith(`${entry.path}/`)))
    .map(entry => entry.path).sort((a, b) => a.length - b.length)[0] as string | undefined;

export const withoutHidden = (folders: Folders): Folders =>
  new Map([...folders].map(([path, entries]) => [path, entries.filter(entry => !entry.hidden)]));

export const parentOf = (path: string) => path.slice(0, path.lastIndexOf("/"));
export const nameOf = (path: string) => path.slice(path.lastIndexOf("/") + 1);

/** The folders from the root down to `path`, which is included. */
export function foldersTo(root: string, path: string): string[] {
  const paths = [root];
  for (const part of path.slice(root.length + 1).split("/").filter(Boolean)) paths.push(`${paths[paths.length - 1]}/${part}`);
  return paths;
}
