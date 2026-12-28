import assert from "node:assert/strict";
import { test } from "node:test";
import { keepSelected, select } from "./blocks.ts";

const block = (order: number, rawContent: string, startLine = order * 2 + 1) => ({ id: `block-${order}`, order, rawContent, startLine });
const [a, b, c] = [block(0, "# A"), block(1, "b"), block(2, "c")];

test("a click selects one block, and clicking it again selects none", () => {
  assert.deepEqual(select([], b, false), [b]);
  assert.deepEqual(select([a, b], c, false), [c]);
  assert.deepEqual(select([a, b], b, false), [b]);
  assert.deepEqual(select([b], b, false), []);
});

test("adding keeps the others, in the order of the document", () => {
  assert.deepEqual(select([c], a, true), [a, c]);
  assert.deepEqual(select([a, c], a, true), [c]);
});

test("after the document changed, blocks with the same text stay selected", () => {
  const after = [block(0, "new"), block(1, "# A"), block(2, "B!"), block(3, "c")];
  assert.deepEqual(keepSelected([a, b, c], after), [after[1], after[3]]);
});

test("of blocks with the same text, the nearest ones stay selected", () => {
  const after = [block(0, "x", 1), block(1, "x", 10), block(2, "x", 20)];
  assert.deepEqual(keepSelected([block(5, "x", 19)], after), [after[2]]);
  assert.deepEqual(keepSelected([block(5, "x", 9), block(6, "x", 11)], after), [after[1], after[2]]);
});
