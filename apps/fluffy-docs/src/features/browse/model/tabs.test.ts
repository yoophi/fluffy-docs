import assert from "node:assert/strict";
import { test } from "node:test";
import { closeTab, keepTab, moveTabs, noTabs, openTab, placeTab } from "./tabs.ts";

const open = (...paths: string[]) => paths.reduce((tabs, path) => keepTab(openTab(tabs, path), path), noTabs);

test("a document that was only looked at gives its tab to the next one", () => {
  const looked = openTab(openTab(open("/r/a.md"), "/r/b.md"), "/r/c.md");
  assert.deepEqual(looked, { paths: ["/r/a.md", "/r/c.md"], active: "/r/c.md", preview: "/r/c.md" });
  // The tab keeps its place when another one was opened after it.
  const between = openTab({ paths: ["/r/a.md", "/r/b.md"], active: "/r/b.md", preview: "/r/a.md" }, "/r/c.md");
  assert.deepEqual(between.paths, ["/r/c.md", "/r/b.md"]);
});

test("a kept document stays, and opening it again only shows it", () => {
  const kept = openTab(open("/r/a.md", "/r/b.md"), "/r/c.md");
  assert.deepEqual(kept.paths, ["/r/a.md", "/r/b.md", "/r/c.md"]);
  assert.deepEqual(openTab(kept, "/r/a.md"), { ...kept, active: "/r/a.md" });
});

test("closing the shown tab shows the next one, or the one before at the end", () => {
  const tabs = open("/r/a.md", "/r/b.md", "/r/c.md");
  assert.equal(closeTab({ ...tabs, active: "/r/b.md" }, "/r/b.md").active, "/r/c.md");
  assert.equal(closeTab(tabs, "/r/c.md").active, "/r/b.md");
  assert.equal(closeTab(tabs, "/r/a.md").active, "/r/c.md");
  assert.deepEqual(closeTab(openTab(noTabs, "/r/a.md"), "/r/a.md"), noTabs);
});

test("tabs follow files that move and close for files that are gone", () => {
  const tabs = openTab(open("/r/a.md", "/r/f/b.md"), "/r/f/c.md");
  const renamed = moveTabs(tabs, path => path.replace("/r/f/", "/r/g/"));
  assert.deepEqual(renamed, { paths: ["/r/a.md", "/r/g/b.md", "/r/g/c.md"], active: "/r/g/c.md", preview: "/r/g/c.md" });
  assert.deepEqual(moveTabs(tabs, path => path.startsWith("/r/f/") ? null : path), open("/r/a.md"));
  // A tab left over from a deleted file does not double when another file takes its name.
  assert.deepEqual(moveTabs(open("/r/a.md", "/r/b.md"), () => "/r/a.md").paths, ["/r/a.md"]);
});

test("closing several tabs ends on one that is left", () => {
  const tabs = { ...open("/r/a.md", "/r/b.md", "/r/c.md", "/r/d.md"), active: "/r/c.md" };
  assert.deepEqual(["/r/a.md", "/r/c.md", "/r/d.md"].reduce(closeTab, tabs), { paths: ["/r/b.md"], active: "/r/b.md", preview: null });
  assert.equal(["/r/c.md", "/r/d.md"].reduce(closeTab, tabs).active, "/r/b.md");
});

test("a dragged tab takes the place of the one it is dropped on", () => {
  const tabs = open("/r/a.md", "/r/b.md", "/r/c.md");
  assert.deepEqual(placeTab(tabs, "/r/a.md", "/r/b.md"), { ...tabs, paths: ["/r/b.md", "/r/a.md", "/r/c.md"] });
  assert.deepEqual(placeTab(tabs, "/r/a.md", "/r/c.md").paths, ["/r/b.md", "/r/c.md", "/r/a.md"]);
  assert.deepEqual(placeTab(tabs, "/r/c.md", "/r/a.md").paths, ["/r/c.md", "/r/a.md", "/r/b.md"]);
  assert.deepEqual(placeTab(tabs, "/r/b.md", "/r/b.md"), tabs);
  // Closed while it was being dragged.
  assert.deepEqual(placeTab(tabs, "/r/x.md", "/r/a.md"), tabs);
});
