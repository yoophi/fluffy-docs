import assert from "node:assert/strict";
import { test } from "node:test";
import { fit, storedWidths } from "./widths.ts";

test("a column keeps a width that can still be grabbed", () => {
  assert.equal(fit(-40), 60);
  assert.equal(fit(181.6), 182);
  assert.equal(fit(9000), 600);
  assert.equal(fit(300, 220), 220);
  assert.equal(fit(300, 20), 60);
});

test("widths come back from storage, and broken ones are left out", () => {
  assert.deepEqual(storedWidths('{"modified":120,"0":240,"1":5}'), { modified: 120, 0: 240, 1: 60 });
  assert.deepEqual(storedWidths('{"modified":"wide","size":null}'), {});
  for (const broken of [null, "", "null", "3", "{"]) assert.deepEqual(storedWidths(broken), {});
});
