// Where things are in a picture. Nothing here needs a browser, so
// test/geometry.test.mjs can try it.

import type { Area, Choice, Found } from "./api";

export interface Point {
  x: number;
  y: number;
}

/** Something that can be hidden: what was found, or a box the user drew. */
export interface Mark {
  id: string;
  name: string;
  boxes: Area[];
  hidden: boolean;
}

/** How far to zoom in, in pixels of the screen for one of the picture. */
const STEPS = [0.25, 0.5, 0.75, 1, 1.5, 2, 3, 4, 6, 8];

/** The mark at `point`: the smallest, if there's one inside another. */
export function markAt(marks: Mark[], point: Point): Mark | undefined {
  let best: Mark | undefined;
  let smallest = Infinity;
  for (const mark of marks) {
    for (const box of mark.boxes) {
      const size = box.width * box.height;
      if (size < smallest && holds(box, point)) {
        best = mark;
        smallest = size;
      }
    }
  }
  return best;
}

function holds(area: Area, { x, y }: Point): boolean {
  return (
    x >= area.x && x < area.x + area.width && y >= area.y && y < area.y + area.height
  );
}

/**
 * The area between two corners, in whole pixels of a picture of this size.
 * Every pixel it touches is in it. `null` if that's none.
 */
export function between(a: Point, b: Point, width: number, height: number): Area | null {
  const inside = (value: number, end: number) => Math.min(Math.max(value, 0), end);
  const left = Math.floor(inside(Math.min(a.x, b.x), width));
  const top = Math.floor(inside(Math.min(a.y, b.y), height));
  const right = Math.ceil(inside(Math.max(a.x, b.x), width));
  const bottom = Math.ceil(inside(Math.max(a.y, b.y), height));
  if (right <= left || bottom <= top) return null;
  return { x: left, y: top, width: right - left, height: bottom - top };
}

/** The parts of the picture that look different after a change of mind. */
export function changed(before: Choice, after: Choice, found: Found[]): Area[] {
  const flipped = found.flatMap((thing, place) =>
    before.found.includes(place) === after.found.includes(place) ? [] : thing.boxes,
  );
  const gone = before.own.filter((box) => !after.own.includes(box));
  const added = after.own.filter((box) => !before.own.includes(box));
  return [...flipped, ...gone, ...added];
}

/** The next step in (`1`) or out (`-1`). `null` once the whole picture fits. */
export function zoomed(zoom: number | null, fit: number, by: 1 | -1): number | null {
  const now = zoom ?? fit;
  // A step that hardly differs from what's there is no step.
  const near = 1.02;
  if (by === 1) {
    return STEPS.find((step) => step > now * near) ?? zoom;
  }
  const next = STEPS.findLast((step) => step < now / near);
  return next && next > fit * near ? next : null;
}
