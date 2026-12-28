import assert from "node:assert/strict";
import { test } from "node:test";
import { linkAddress, touches } from "./links.ts";

const link = (attributes: Record<string, string>) => ({ getAttribute: (name: string) => attributes[name] ?? null });

test("a link in a Mermaid chart has its address in xlink:href", () => {
  assert.equal(linkAddress(link({ href: "a.md" })), "a.md");
  assert.equal(linkAddress(link({ "xlink:href": "https://example.com" })), "https://example.com");
  assert.equal(linkAddress(link({})), null);
});

test("a document is touched by a change of itself or of a folder around it", () => {
  assert.equal(touches(["/r/x/a.md"], "/r/x/a.md"), true);
  assert.equal(touches(["/r/x"], "/r/x/a.md"), true);
  assert.equal(touches(["/r/x/b.md", "/r/xy", "/r/x/a"], "/r/x/a.md"), false);
});
