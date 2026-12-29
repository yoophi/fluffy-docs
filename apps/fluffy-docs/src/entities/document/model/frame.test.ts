import assert from "node:assert/strict";
import { test } from "node:test";
import { leavesDirectory, shortcutOf } from "./frame.ts";

test("only a relative link of a page is followed", () => {
  for (const href of ["https://example.com", "HTTP://example.com", "//example.com/a.html", "mailto:a@b.c", "file:///etc/hosts", "javascript:alert(1)", "\\\\example.com", " https://example.com", "java\nscript:alert(1)"])
    assert.equal(leavesDirectory(href), true, href);
  for (const href of ["other.html", "../a/b.md#h", "./한글 문서.html"]) assert.equal(leavesDirectory(href), false, href);
});

test("a page can only pass on the shortcuts of the app", () => {
  const key = (init: object) => shortcutOf({ key: "x", metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, repeat: false, ...init })?.code;
  assert.equal(key({ metaKey: true, code: "KeyW", key: "w" }), "KeyW");
  assert.equal(key({ metaKey: true, code: "Digit2", key: "2" }), "Digit2");
  assert.equal(key({ metaKey: true, shiftKey: true, code: "KeyN", key: "N" }), "KeyN");
  assert.equal(key({ ctrlKey: true, code: "Tab", key: "Tab" }), "Tab");
  assert.equal(key({ metaKey: true, code: "Backspace", key: "Backspace" }), undefined);
  assert.equal(key({ code: "KeyW", key: "w" }), undefined);
  for (const junk of [null, "KeyW", 1, {}, { code: 3, metaKey: true }]) assert.equal(shortcutOf(junk), null);
});
