import assert from "node:assert/strict";
import { test } from "node:test";
import { foldersTo, hiddenAbove, listRows, sortEntries, withoutHidden, type Entry } from "./rows.ts";

const entry = (path: string, isDir = false, modified = 0, size = 0): Entry =>
  ({ path, name: path.slice(path.lastIndexOf("/") + 1), isDir, modified, size, hidden: false });
const hide = (item: Entry): Entry => ({ ...item, hidden: true });
const byName = { by: "name", descending: false } as const;
const names = (entries: Entry[]) => entries.map(item => item.name);

test("folders come first and numbers in names sort by value", () => {
  const entries = [entry("/r/10장.md"), entry("/r/하위", true), entry("/r/2장.md"), entry("/r/가이드", true)];
  assert.deepEqual(names(sortEntries(entries, byName)), ["가이드", "하위", "2장.md", "10장.md"]);
  assert.deepEqual(names(sortEntries(entries, { by: "name", descending: true })), ["하위", "가이드", "10장.md", "2장.md"]);
});

test("equal dates and sizes fall back to the name", () => {
  const entries = [entry("/r/b.md", false, 5, 1), entry("/r/a.md", false, 5, 3), entry("/r/c.md", false, 9, 2)];
  assert.deepEqual(names(sortEntries(entries, { by: "modified", descending: true })), ["c.md", "a.md", "b.md"]);
  assert.deepEqual(names(sortEntries(entries, { by: "size", descending: false })), ["b.md", "c.md", "a.md"]);
});

test("only the children of expanded folders are rows", () => {
  const folders = new Map([
    ["/r", [entry("/r/a", true), entry("/r/b", true), entry("/r/z.md")]],
    ["/r/a", [entry("/r/a/x.md")]],
  ]);
  const rows = listRows("/r", folders, new Set(["/r/a", "/r/b"]), byName);
  assert.deepEqual(rows.map(row => [row.entry.path, row.depth]), [["/r/a", 0], ["/r/a/x.md", 1], ["/r/b", 0], ["/r/z.md", 0]]);
  assert.equal(listRows("/r", folders, new Set(), byName).length, 3);
});

test("there is one column for each folder on the way", () => {
  assert.deepEqual(foldersTo("/r", "/r"), ["/r"]);
  assert.deepEqual(foldersTo("/r", "/r/a/b"), ["/r", "/r/a", "/r/a/b"]);
});

test("a hidden entry leaves its siblings and takes everything in it along", () => {
  const folders = new Map([
    ["/r", [hide(entry("/r/a", true)), entry("/r/ab", true), hide(entry("/r/y.md")), entry("/r/z.md")]],
    ["/r/a", [hide(entry("/r/a/b", true))]],
  ]);
  assert.deepEqual(names(listRows("/r", withoutHidden(folders), new Set(["/r/a"]), byName).map(row => row.entry)), ["ab", "z.md"]);
  assert.equal(hiddenAbove(folders, "/r/a/b/x.md"), "/r/a");
  assert.equal(hiddenAbove(folders, "/r/a"), "/r/a");
  assert.equal(hiddenAbove(folders, "/r/ab/x.md"), undefined);
});
