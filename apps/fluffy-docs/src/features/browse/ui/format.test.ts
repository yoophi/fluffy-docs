import assert from "node:assert/strict";
import test from "node:test";
import { formatDate } from "./format.ts";

test("a date reads as yyyy-mm-dd HH:MM", () => {
  assert.equal(formatDate(new Date(2026, 0, 2, 0, 4).getTime()), "2026-01-02 00:04");
  assert.equal(formatDate(new Date(2026, 11, 29, 19, 35).getTime()), "2026-12-29 19:35");
});
