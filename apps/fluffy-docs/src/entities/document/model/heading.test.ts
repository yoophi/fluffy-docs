import assert from "node:assert/strict";
import { test } from "node:test";
import { findHeading } from "./heading.ts";

const headings = [{ id: "a", text: "시작하기" }, { id: "b", text: "API & 설정, v2.0" }, { id: "c", text: "예시" }, { id: "d", text: "예시" }];

test("a heading is found by its text or by its GitHub anchor", () => {
  assert.equal(findHeading(headings, "시작하기"), "a");
  assert.equal(findHeading(headings, "api & 설정, V2.0"), "b");
  assert.equal(findHeading(headings, "api--설정-v20"), "b");
  assert.equal(findHeading(headings, "예시"), "c");
  assert.equal(findHeading(headings, "예시-1"), "d");
  assert.equal(findHeading(headings, "없는 제목"), undefined);
});
