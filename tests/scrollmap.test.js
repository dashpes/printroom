// Run with: npm test

import assert from "node:assert/strict";
import { test } from "node:test";

import { mapPosition, scrollPoints } from "../src/scrollmap.js";

const editor = 0;
const preview = 1;

test("a position between two points moves in proportion", () => {
  const points = scrollPoints([[100, 400]], [200, 500]);
  assert.equal(mapPosition(points, 50, editor, preview), 200);
  assert.equal(mapPosition(points, 100, editor, preview), 400);
  assert.equal(mapPosition(points, 150, editor, preview), 450);
});

test("the map works from the preview to the editor", () => {
  const points = scrollPoints([[100, 400]], [200, 500]);
  assert.equal(mapPosition(points, 200, preview, editor), 50);
  assert.equal(mapPosition(points, 450, preview, editor), 150);
});

test("the two ends of one pane are the two ends of the other", () => {
  const points = scrollPoints([[100, 400]], [200, 500]);
  assert.equal(mapPosition(points, 0, editor, preview), 0);
  assert.equal(mapPosition(points, 200, editor, preview), 500);
  assert.equal(mapPosition(points, 900, editor, preview), 500);
});

test("with no measured points, the panes move in proportion to their heights", () => {
  const points = scrollPoints([], [100, 300]);
  assert.equal(mapPosition(points, 50, editor, preview), 150);
});

test("points can come in any order", () => {
  const points = scrollPoints([[300, 300], [100, 200]], [400, 400]);
  assert.deepEqual(points, [[0, 0], [100, 200], [300, 300], [400, 400]]);
});

test("a point that goes back in the preview is not used", () => {
  // The third point is lower in the source than the second, but higher in the preview.
  const points = scrollPoints([[100, 100], [200, 900], [300, 300]], [1000, 1000]);
  assert.deepEqual(points, [[0, 0], [100, 100], [200, 900], [1000, 1000]]);
});

test("a point after the largest scroll position is not used", () => {
  const points = scrollPoints([[100, 100], [450, 480]], [400, 500]);
  assert.deepEqual(points, [[0, 0], [100, 100], [400, 500]]);
});

test("a pane that cannot scroll gives position zero", () => {
  const points = scrollPoints([], [0, 300]);
  assert.equal(mapPosition(points, 0, editor, preview), 0);
  assert.equal(mapPosition(points, 150, preview, editor), 0);
});
