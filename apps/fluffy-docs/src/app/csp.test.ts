import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

test("images load only from this computer, so neither a document nor an answer can report to a server", () => {
  const config = JSON.parse(readFileSync(new URL("../../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
  const images = config.app.security.csp.split(";").map((rule: string) => rule.trim()).find((rule: string) => rule.startsWith("img-src "));
  assert.deepEqual(images.split(" ").slice(1), ["'self'", "data:", "asset:", "http://asset.localhost"]);
});
