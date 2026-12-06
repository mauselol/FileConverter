// Regenerates the raster brand assets from the SVG masters.
//
// Requires sharp, installed from this folder's package.json:
//   cd assets && bun install
// then run `bun run generate` here (or `bun assets/generate.mjs` from the root).

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import sharp from "sharp";

const assets = path.dirname(fileURLToPath(import.meta.url));
const iconSvg = fs.readFileSync(path.join(assets, "icon.svg"));
const bannerSvg = fs.readFileSync(path.join(assets, "banner.svg"));

const icon256 = await sharp(iconSvg).resize(256, 256).png().toBuffer();
fs.writeFileSync(path.join(assets, "icon-256.png"), icon256);

const sizes = [16, 24, 32, 48, 64, 128, 256];
const images = [];
for (const size of sizes) {
  images.push(await sharp(iconSvg).resize(size, size).png().toBuffer());
}

const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(images.length, 4);

let offset = 6 + 16 * images.length;
const entries = [];
for (let i = 0; i < images.length; i++) {
  const size = sizes[i];
  const png = images[i];
  const entry = Buffer.alloc(16);
  entry[0] = size >= 256 ? 0 : size;
  entry[1] = size >= 256 ? 0 : size;
  entry[2] = 0;
  entry[3] = 0;
  entry.writeUInt16LE(1, 4);
  entry.writeUInt16LE(32, 6);
  entry.writeUInt32LE(png.length, 8);
  entry.writeUInt32LE(offset, 12);
  entries.push(entry);
  offset += png.length;
}
fs.writeFileSync(path.join(assets, "app.ico"), Buffer.concat([header, ...entries, ...images]));

const bannerBase = await sharp(bannerSvg).resize(1280, 320).png().toBuffer();
const bannerIcon = await sharp(iconSvg).resize(160, 160).png().toBuffer();
const banner = await sharp(bannerBase)
  .composite([{ input: bannerIcon, left: 88, top: 80 }])
  .png()
  .toBuffer();
fs.writeFileSync(path.join(assets, "banner.png"), banner);

console.log("wrote icon-256.png, app.ico, and banner.png");
