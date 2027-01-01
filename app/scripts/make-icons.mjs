// Draws SnipScrub's icon and writes the files Tauri needs into src-tauri/icons: three
// PNGs and an ICO. Run it with `npm run icons`. With a folder's name, it writes the
// pictures of the Store's package there instead.
//
// The design: the corners of a screenshot's selection, and a text in it with one line
// blacked out. There's as much room outside the corners as inside. Every straight edge
// is between two pixels, in every size, so it's sharp wherever Windows shows it.

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const TILE = [255, 201, 43];
const WORDS = [255, 255, 255];
const INK = [21, 23, 28];

/** Where things are, in whole pixels. The numbers are for an icon 32 wide. */
function layout(size) {
  const whole = (number) => Math.round((number * size) / 32);
  // Outside the corners, and between them and the text. In the smallest, more would
  // leave nothing for the text.
  const room = size < 20 ? 1 : whole(3);
  const thick = size < 28 ? 2 : whole(9) - 2 * room;
  const start = 2 * room + thick;
  const width = size - 2 * start;
  const line = whole(2);
  const gap = Math.round((2 * width) / 7 - line);
  return {
    room,
    thick,
    arm: whole(8),
    words: [
      [start, start, Math.round(width * 0.64), line],
      [start, size - start - line, Math.round(width * 0.82), line],
    ],
    bar: [start, start + line + gap, width, width - 2 * (line + gap)],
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
/** The corners: a frame, without the middle of its sides. */
const corners = (size, { room, thick, arm }, r) => {
  const frame = (from, r) => box(from, from, size - 2 * from, size - 2 * from, Math.max(r, 0));
  const outside = frame(room, r - room);
  const inside = frame(room + thick, r - room - thick);
  const beyond = (at) => Math.min(at, size - at) - room - arm;
  return (x, y) => Math.max(outside(x, y), -inside(x, y), beyond(x), beyond(y));
};

/** Returns size x size RGBA pixels, top row first. The icon takes `share` of the width. */
function draw(size, share = 1) {
  const inner = Math.round(size * share);
  const margin = Math.floor((size - inner) / 2);
  const at = layout(inner);
  const r = inner * 0.22;
  const soft = (number) => (inner < 32 ? 0 : number);
  const layers = [
    [box(0, 0, inner, inner, r), TILE],
    [corners(inner, at, r), INK],
    ...at.words.map((words) => [box(...words, soft(words[3] / 2)), WORDS]),
    [box(...at.bar, soft(inner / 32)), INK],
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
