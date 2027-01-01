// Draws SnipScrub's icon and writes the files Tauri needs into src-tauri/icons: three
// PNGs and an ICO. Run it with `npm run icons`. With a folder's name, it writes the
// pictures of the Store's package there instead.
//
// The design: a note with a line that's blacked out, and the marker that did it. Every
// edge is straight or goes at 45 degrees through the corners of pixels, and small sizes
// have numbers of their own. So it's sharp wherever Windows shows it.

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const NOTE = [255, 201, 43];
const WORDS = [217, 147, 0];
const INK = [21, 23, 28];
const RING = [255, 255, 255];

// Where things are, in pixels. `words` and `bar` have x, y, width and height. The marker
// goes up to the right, where x + y stays the same: its `tip` and `body` are between two
// such sums. The others say where along it something begins, as x - y.
const SMALL = {
  16: {
    words: [[2, 3, 5, 1], [2, 6, 3, 1]],
    bar: [2, 10, 12, 4],
    tip: [14, 17],
    body: [13, 18],
    neck: -3,
    ring: [-2, 0],
    end: 9,
  },
  20: {
    words: [[3, 4, 6, 1], [3, 7, 4, 1]],
    bar: [3, 12, 14, 5],
    tip: [17, 21],
    body: [16, 22],
    neck: -4,
    ring: [-2, 0],
    end: 12,
  },
  24: {
    words: [[3, 5, 8, 2], [3, 9, 5, 2]],
    bar: [3, 15, 18, 6],
    tip: [21, 26],
    body: [20, 27],
    neck: -4,
    ring: [-3, -1],
    end: 14,
  },
};

function layout(size) {
  if (SMALL[size]) return SMALL[size];
  const whole = (numbers) =>
    numbers.map((number) => Math.round((number * size) / 32));
  const [neck, end] = whole([-4, 19]);
  return {
    words: [whole([4, 7, 11, 2]), whole([4, 12, 6, 2])],
    bar: whole([4, 20, 24, 7]),
    tip: whole([29, 35]),
    body: whole([27, 37]),
    neck,
    ring: whole([-1, 1]),
    end,
  };
}

// Shapes say how far a point is from them. Inside, that's negative.
const fromBox = (dx, dy, r) =>
  Math.hypot(Math.max(dx + r, 0), Math.max(dy + r, 0)) +
  Math.min(Math.max(dx, dy) + r, 0) -
  r;
const box =
  (left, top, width, height, r = 0) =>
  (x, y) =>
    fromBox(
      Math.abs(x - left - width / 2) - width / 2,
      Math.abs(y - top - height / 2) - height / 2,
      r,
    );
/** A box along the marker, between two sums and two differences. */
const leaning =
  ([low, high], from, to, r = 0) =>
  (x, y) =>
    fromBox(
      (Math.abs(x + y - (low + high) / 2) - (high - low) / 2) * Math.SQRT1_2,
      (Math.abs(x - y - (from + to) / 2) - (to - from) / 2) * Math.SQRT1_2,
      r,
    );
/** From the neck, where it's as wide as the tip, to where it's as wide as the body. */
const shoulder =
  ({ tip, body, neck, ring }) =>
  (x, y) => {
    const along = (x - y - neck) / (ring[0] - neck);
    const edge = (end) =>
      tip[end] + (body[end] - tip[end]) * Math.min(Math.max(along, 0), 1);
    const beside = Math.max(edge(0) - x - y, x + y - edge(1));
    return Math.max(beside, neck - x + y, x - y - ring[1]) * Math.SQRT1_2;
  };

/** Returns size x size RGBA pixels, top row first. The icon takes `share` of the width. */
function draw(size, share = 1) {
  const inner = Math.round(size * share);
  const margin = Math.floor((size - inner) / 2);
  const at = layout(inner);
  const round = inner < 32 ? 0 : inner / 32;
  const [, top] = at.bar;
  const layers = [
    [box(0, 0, inner, inner, inner * 0.22), NOTE],
    ...at.words.map((words) => [box(...words, round), WORDS]),
    [box(...at.bar, round), INK],
    // Down to the bar, and a pixel into it
    [
      (x, y) =>
        Math.max(leaning(at.tip, -inner, at.ring[1])(x, y), y - top - 1),
      INK,
    ],
    [shoulder(at), INK],
    [leaning(at.body, at.ring[0], at.end, round), INK],
    [leaning(at.body, ...at.ring), RING],
  ];
  const pixels = Buffer.alloc(size * size * 4);
  for (let row = 0; row < inner; row++) {
    for (let col = 0; col < inner; col++) {
      let color = [0, 0, 0];
      let alpha = 0;
      for (const [far, paint] of layers) {
        const covered = Math.min(
          Math.max(0.5 - far(col + 0.5, row + 0.5), 0),
          1,
        );
        const all = covered + alpha * (1 - covered);
        if (all > 0)
          color = color.map((c, i) => c + ((paint[i] - c) * covered) / all);
        alpha = all;
      }
      const place = ((row + margin) * size + col + margin) * 4;
      pixels.set([...color, alpha * 255].map(Math.round), place);
    }
  }
  return pixels;
}

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function png(size, pixels) {
  const stride = size * 4;
  const rows = Buffer.alloc(size * (stride + 1));
  for (let row = 0; row < size; row++) {
    // Each row starts with its filter type: 0, none.
    pixels.copy(rows, row * (stride + 1) + 1, row * stride, (row + 1) * stride);
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8; // bits per channel
  header[9] = 6; // RGBA
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** An uncompressed icon image: a bottom-up BGRA bitmap plus a 1-bit mask. */
function bitmap(size, pixels) {
  const maskStride = Math.ceil(size / 32) * 4;
  const colors = Buffer.alloc(size * size * 4);
  const mask = Buffer.alloc(maskStride * size);
  for (let row = 0; row < size; row++) {
    const flipped = size - 1 - row;
    for (let col = 0; col < size; col++) {
      const from = (row * size + col) * 4;
      const to = (flipped * size + col) * 4;
      colors[to] = pixels[from + 2];
      colors[to + 1] = pixels[from + 1];
      colors[to + 2] = pixels[from];
      colors[to + 3] = pixels[from + 3];
      if (pixels[from + 3] === 0) mask[flipped * maskStride + (col >> 3)] |= 0x80 >> (col & 7);
    }
  }
  const header = Buffer.alloc(40);
  header.writeUInt32LE(40, 0);
  header.writeInt32LE(size, 4);
  header.writeInt32LE(size * 2, 8); // colors and mask together
  header.writeUInt16LE(1, 12);
  header.writeUInt16LE(32, 14);
  header.writeUInt32LE(colors.length + mask.length, 20);
  return Buffer.concat([header, colors, mask]);
}

/** Small sizes as bitmaps, 256 as PNG, the usual layout Windows reads best. */
function ico(sizes) {
  const images = sizes.map((size) => {
    const pixels = draw(size);
    return { size, data: size >= 256 ? png(size, pixels) : bitmap(size, pixels) };
  });
  const header = Buffer.alloc(6);
  header.writeUInt16LE(1, 2); // type: icon
  header.writeUInt16LE(images.length, 4);
  let offset = header.length + 16 * images.length;
  const entries = images.map(({ size, data }) => {
    const entry = Buffer.alloc(16);
    entry[0] = size % 256; // 0 means 256
    entry[1] = size % 256;
    entry.writeUInt16LE(1, 4); // planes
    entry.writeUInt16LE(32, 6); // bits per pixel
    entry.writeUInt32LE(data.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += data.length;
    return entry;
  });
  return Buffer.concat([header, ...entries, ...images.map((image) => image.data)]);
}

const forStore = process.argv[2];
const out = forStore ?? fileURLToPath(new URL("../src-tauri/icons", import.meta.url));
mkdirSync(out, { recursive: true });
const write = (name, size, share) => writeFileSync(join(out, name), png(size, draw(size, share)));
if (forStore) {
  for (const scale of [100, 125, 150, 200, 400]) {
    const scaled = (size) => Math.round((size * scale) / 100);
    write(`StoreLogo.scale-${scale}.png`, scaled(50));
    write(`Square44x44Logo.scale-${scale}.png`, scaled(44));
    // A tile of the Start menu in Windows 10, with room around the icon
    write(`Square150x150Logo.scale-${scale}.png`, scaled(150), 0.5);
  }
  // For the taskbar and lists, also without a colored square behind them
  for (const size of [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]) {
    for (const form of ["", "_altform-unplated", "_altform-lightunplated"]) {
      write(`Square44x44Logo.targetsize-${size}${form}.png`, size);
    }
  }
} else {
  write("32x32.png", 32);
  write("128x128.png", 128);
  write("128x128@2x.png", 256);
  // The tray, the title bar, the taskbar and the desktop, at 100% to 300% scaling
  const sizes = [16, 20, 24, 28, 30, 32, 36, 40, 48, 56, 60, 64, 72, 80, 96, 256];
  writeFileSync(join(out, "icon.ico"), ico(sizes));
}
console.log(`wrote ${out}`);
