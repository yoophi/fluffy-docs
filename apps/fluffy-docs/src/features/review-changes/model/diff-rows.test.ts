import assert from "node:assert/strict";
import { test } from "node:test";
import { diffRows } from "./diff-rows.ts";

test("added and removed lines are marked, and long equal stretches are folded", () => {
  const lines = Array.from({ length: 20 }, (_, index) => `${index}`);
  const before = lines.join("\n") + "\n";
  const after = lines.map(line => line === "10" ? "ten" : line).join("\n") + "\n";
  assert.deepEqual(diffRows(before, after)?.map(row => `${row.kind}${row.text}`), [
    "fold7", " 7", " 8", " 9", "-10", "+ten", " 11", " 12", " 13", "fold6",
  ]);
});

test("a short equal stretch is shown and blank lines stay", () => {
  assert.deepEqual(diffRows("a\n\nb\n", "a\n\nc\n")?.map(row => `${row.kind}${row.text}`), [" a", " ", "-b", "+c"]);
  assert.deepEqual(diffRows("", "a\n")?.map(row => `${row.kind}${row.text}`), ["+a"]);
  assert.deepEqual(diffRows("a\n", "a\n"), []);
});
