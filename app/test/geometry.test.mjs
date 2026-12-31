import assert from "node:assert/strict";
import test from "node:test";
import { between, changed, markAt, zoomed } from "../src/geometry.ts";

const area = (x, y, width, height) => ({ x, y, width, height });
const mark = (id, ...boxes) => ({ id, name: id, boxes, hidden: true });

test("the smallest box under the mouse counts", () => {
  const marks = [
    mark("small", area(10, 10, 5, 5)),
    mark("big", area(0, 0, 50, 20), area(0, 30, 50, 5)),
  ];
  assert.equal(markAt(marks, { x: 12, y: 12 })?.id, "small");
  assert.equal(markAt(marks, { x: 9.9, y: 12 })?.id, "big");
  assert.equal(markAt(marks, { x: 49, y: 34.5 })?.id, "big");
  assert.equal(markAt(marks, { x: 50, y: 10 }), undefined);
  assert.equal(markAt(marks, { x: 10, y: 25 }), undefined);
});

test("a drawn box covers every pixel it touches, inside the picture", () => {
  const drawn = (ax, ay, bx, by) => between({ x: ax, y: ay }, { x: bx, y: by }, 100, 50);
  assert.deepEqual(drawn(10.6, 20.2, 30.1, 40.9), area(10, 20, 21, 21));
  assert.deepEqual(drawn(30.1, 40.9, 10.6, 20.2), area(10, 20, 21, 21));
  assert.deepEqual(drawn(-8, 45, 12, 80), area(0, 45, 12, 5));
  assert.equal(drawn(-8, 10, -2, 20), null);
  assert.equal(drawn(120, 10, 150, 20), null);
});

test("only what changed is painted again", () => {
  const found = [
    { name: "a", boxes: [area(1, 1, 1, 1), area(2, 2, 2, 2)] },
    { name: "b", boxes: [area(3, 3, 3, 3)] },
  ];
  const [mine, yours] = [area(4, 4, 4, 4), area(5, 5, 5, 5)];
  const before = { found: [0, 1], own: [mine] };
  assert.deepEqual(changed(before, { found: [1, 0], own: [mine] }, found), []);
  assert.deepEqual(changed(before, { found: [1], own: [yours] }, found), [
    ...found[0].boxes,
    mine,
    yours,
  ]);
});

test("zooming goes step by step, and back to the whole picture", () => {
  const fit = 0.4;
  assert.equal(zoomed(null, fit, 1), 0.5);
  assert.equal(zoomed(0.5, fit, 1), 0.75);
  assert.equal(zoomed(0.75, fit, -1), 0.5);
  assert.equal(zoomed(0.5, fit, -1), null);
  assert.equal(zoomed(null, fit, -1), null);
  assert.equal(zoomed(8, fit, 1), 8);
  // A small picture fits at its own size.
  assert.equal(zoomed(null, 1, 1), 1.5);
  assert.equal(zoomed(1.5, 1, -1), null);
});
