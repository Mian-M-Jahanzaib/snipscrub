// Draws SnipScrub's icon and writes the files Tauri needs into src-tauri/icons: three
// PNGs and an ICO. Run it with `npm run icons`. With a folder's name, it writes the
// pictures of the Store's package there instead.
//
// The design sits on a 16 x 16 grid: a blue tile with two corners of a selection, and a
// dark bar over what's in it. Together they make an S.

import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

const SKY = [59, 130, 246]; // the tile, at the top
const SEA = [29, 78, 216]; // and at the bottom
const CORNERS = [255, 255, 255];
const BAR = [11, 18, 38];

const between = (low, value, high) => Math.min(Math.max(value, low), high);

/** How far a point is from a rounded box around the middle. Inside, that's negative. */
function fromBox(x, y, halfWidth, halfHeight, r) {
  const dx = Math.abs(x - 8) - halfWidth + r;
  const dy = Math.abs(y - 8) - halfHeight + r;
  return Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0) - r;
}

/** The same for the selection's top left corner, a line that begins at `edge`. */
function fromCorner(x, y, edge, width) {
  const r = 1.5;
  const line = edge + width / 2;
  const turn = line + r;
  const across = Math.hypot(x - between(turn, x, 10.3), y - line);
  const down = Math.hypot(x - line, y - between(turn, y, 8));
  const around = x < turn && y < turn ? Math.abs(Math.hypot(x - turn, y - turn) - r) : Infinity;
  return Math.min(across, down, around) - width / 2;
}

/** Returns size x size RGBA pixels, top row first. The icon takes `share` of the width. */
function draw(size, share = 1) {
  const pixels = Buffer.alloc(size * size * 4);
  const pixel = 16 / size / share;
  // In a small icon, a line between two rows of pixels would be a blurry one.
  const sharp = (length) => (size < 64 ? Math.round(length / pixel) * pixel : length);
  const [edge, width, halfBar] = [3.15, 1.7, 1.3].map(sharp);
  for (let row = 0; row < size; row++) {
    for (let col = 0; col < size; col++) {
      const x = 8 + (col + 0.5 - size / 2) * pixel;
      const y = 8 + (row + 0.5 - size / 2) * pixel;
      const corners = Math.min(
        fromCorner(x, y, edge, width),
        fromCorner(16 - x, 16 - y, edge, width),
      );
      const layers = [
        [fromBox(x, y, 8, 8, 3.6), SKY.map((sky, i) => sky + ((SEA[i] - sky) * y) / 16)],
        [corners, CORNERS],
        [fromBox(x, y, 8 - edge, halfBar, 0.5), BAR],
      ];
      let color = [0, 0, 0];
      let alpha = 0;
      for (const [far, paint] of layers) {
        const covered = between(0, 0.5 - far / pixel, 1);
        const all = covered + alpha * (1 - covered);
        if (all > 0) color = color.map((c, i) => c + ((paint[i] - c) * covered) / all);
        alpha = all;
      }
      pixels.set([...color, alpha * 255].map(Math.round), (row * size + col) * 4);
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
  // 16 to 64 cover the tray, title bar and taskbar at 100% to 200% scaling.
  writeFileSync(join(out, "icon.ico"), ico([16, 20, 24, 32, 40, 48, 64, 256]));
}
console.log(`wrote ${out}`);
