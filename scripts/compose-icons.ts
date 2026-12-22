import { readFileSync, writeFileSync } from "node:fs";
import { deflateSync, inflateSync } from "node:zlib";

interface Image {
  width: number;
  height: number;
  data: Uint8Array; // RGBA
}

function paeth(a: number, b: number, c: number): number {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  return pb <= pc ? b : c;
}

function decodePng(filePath: string): Image {
  const buf = readFileSync(filePath);
  const sig = [137, 80, 78, 71, 13, 10, 26, 10];
  for (let i = 0; i < 8; i++) {
    if (buf[i] !== sig[i]) throw new Error(`Not a PNG: ${filePath}`);
  }
  let width = 0;
  let height = 0;
  let colorType = 6;
  const idats: Buffer[] = [];
  let offset = 8;
  while (offset < buf.length) {
    const len = buf.readUInt32BE(offset);
    const type = buf.toString("ascii", offset + 4, offset + 8);
    const data = buf.subarray(offset + 8, offset + 8 + len);
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      const bitDepth = data[8];
      colorType = data[9];
      if (bitDepth !== 8 || (colorType !== 6 && colorType !== 2)) {
        throw new Error(`Unsupported PNG format (bitDepth=${bitDepth}, colorType=${colorType})`);
      }
    } else if (type === "IDAT") {
      idats.push(data);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + len;
  }

  const bpp = colorType === 6 ? 4 : 3;
  const stride = width * bpp;
  const raw = inflateSync(Buffer.concat(idats));
  const recon = new Uint8Array(height * stride);

  for (let y = 0; y < height; y++) {
    const filter = raw[y * (stride + 1)];
    const rowStart = y * stride;
    const rawStart = y * (stride + 1) + 1;
    for (let x = 0; x < stride; x++) {
      const a = x >= bpp ? recon[rowStart + x - bpp] : 0;
      const b = y > 0 ? recon[rowStart - stride + x] : 0;
      const c = x >= bpp && y > 0 ? recon[rowStart - stride + x - bpp] : 0;
      const v = raw[rawStart + x];
      let out = v;
      if (filter === 1) out = (v + a) & 0xff;
      else if (filter === 2) out = (v + b) & 0xff;
      else if (filter === 3) out = (v + ((a + b) >> 1)) & 0xff;
      else if (filter === 4) out = (v + paeth(a, b, c)) & 0xff;
      recon[rowStart + x] = out;
    }
  }

  if (bpp === 4) return { width, height, data: recon };
  const rgba = new Uint8Array(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    rgba[i * 4] = recon[i * 3];
    rgba[i * 4 + 1] = recon[i * 3 + 1];
    rgba[i * 4 + 2] = recon[i * 3 + 2];
    rgba[i * 4 + 3] = 255;
  }
  return { width, height, data: rgba };
}

function crc32(buf: Buffer): number {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Buffer): Buffer {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const t = Buffer.from(type, "ascii");
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crc]);
}

function encodePng(img: Image, filePath: string): void {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(img.width, 0);
  ihdr.writeUInt32BE(img.height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6; // RGBA
  const stride = img.width * 4;
  const filtered = Buffer.alloc((stride + 1) * img.height);
  for (let y = 0; y < img.height; y++) {
    filtered[y * (stride + 1)] = 0;
    Buffer.from(img.data.buffer, img.data.byteOffset + y * stride, stride).copy(
      filtered,
      y * (stride + 1) + 1,
    );
  }
  const png = Buffer.concat([
    sig,
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(filtered, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  writeFileSync(filePath, png);
}

// Find tight bounding box of non-transparent pixels in source image
function findAlphaBounds(img: Image): { minX: number; minY: number; maxX: number; maxY: number } {
  let minX = img.width;
  let minY = img.height;
  let maxX = 0;
  let maxY = 0;
  for (let y = 0; y < img.height; y++) {
    for (let x = 0; x < img.width; x++) {
      if (img.data[(y * img.width + x) * 4 + 3] > 8) {
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
  }
  return { minX, minY, maxX, maxY };
}

// High-quality area-averaged / bilinear sampler from source image (premultiplied alpha safe!)
function sampleArea(
  src: Image,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
): [number, number, number, number] {
  const ix0 = Math.max(0, Math.floor(x0));
  const iy0 = Math.max(0, Math.floor(y0));
  const ix1 = Math.min(src.width - 1, Math.ceil(x1));
  const iy1 = Math.min(src.height - 1, Math.ceil(y1));
  let pr = 0;
  let pg = 0;
  let pb = 0;
  let a = 0;
  let wSum = 0;
  for (let y = iy0; y <= iy1; y++) {
    const wy = Math.min(y + 1, y1) - Math.max(y, y0);
    if (wy <= 0) continue;
    for (let x = ix0; x <= ix1; x++) {
      const wx = Math.min(x + 1, x1) - Math.max(x, x0);
      if (wx <= 0) continue;
      const w = wx * wy;
      const idx = (y * src.width + x) * 4;
      const sa = src.data[idx + 3] / 255;
      pr += (src.data[idx] / 255) * sa * w;
      pg += (src.data[idx + 1] / 255) * sa * w;
      pb += (src.data[idx + 2] / 255) * sa * w;
      a += sa * w;
      wSum += w;
    }
  }
  if (wSum <= 1e-6 || a <= 1e-6) return [0, 0, 0, 0];
  const outA = a / wSum;
  return [pr / a, pg / a, pb / a, outA];
}

function clampByte(v: number): number {
  return Math.max(0, Math.min(255, Math.round(v * 255)));
}

// Signed distance to a continuous macOS squircle (superellipse |x/r|^n + |y/r|^n = 1, n = 4.6)
function squircleSignedDist(dx: number, dy: number, halfSize: number, n = 4.6): number {
  const ax = Math.abs(dx) / halfSize;
  const ay = Math.abs(dy) / halfSize;
  const d = Math.pow(Math.pow(ax, n) + Math.pow(ay, n), 1 / n);
  return (d - 1.0) * halfSize;
}

function composeSquircleIcon(
  src: Image,
  bounds: { minX: number; minY: number; maxX: number; maxY: number },
  size: number,
  squircleHalf: number,
  eyeDiameter: number,
  withShadow: boolean,
): Image {
  const out = new Uint8Array(size * size * 4);
  const cx = size * 0.5;
  const cy = size * 0.5;
  const srcW = bounds.maxX - bounds.minX + 1;
  const srcH = bounds.maxY - bounds.minY + 1;
  const srcSpan = Math.max(srcW, srcH);
  const srcCx = (bounds.minX + bounds.maxX) * 0.5;
  const srcCy = (bounds.minY + bounds.maxY) * 0.5;
  const scale = srcSpan / eyeDiameter;

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x + 0.5 - cx;
      const dy = y + 0.5 - cy;

      // Squircle mask (antialiased over 1.5px)
      const sd = squircleSignedDist(dx, dy, squircleHalf);
      const tileAlpha = Math.max(0, Math.min(1, 0.5 - sd / 1.4));

      // Soft outer macOS Dock drop shadow beneath the squircle
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      if (withShadow && tileAlpha < 1) {
        const shSd = squircleSignedDist(dx, dy - size * 0.013, squircleHalf * 0.99);
        if (shSd < size * 0.048) {
          const t = Math.max(0, shSd) / (size * 0.048);
          a = 0.42 * Math.exp(-t * t * 3.8);
        }
      }

      if (tileAlpha > 0) {
        // Dark obsidian studio gradient inside squircle
        const ty = Math.max(0, Math.min(1, (dy + squircleHalf) / (squircleHalf * 2)));
        let tr = 0.105 * (1 - ty) + 0.032 * ty;
        let tg = 0.112 * (1 - ty) + 0.035 * ty;
        let tb = 0.138 * (1 - ty) + 0.046 * ty;

        // Subtle emerald-tinted radial studio depth behind the eyeball
        const rNorm = Math.hypot(dx, dy) / squircleHalf;
        const glow = Math.exp(-rNorm * rNorm * 2.4) * 0.04;
        tr += glow * 0.45;
        tg += glow * 0.95;
        tb += glow * 0.65;

        // Subtle 1.5px inner rim bevel (top catch highlight, soft bottom rim)
        if (sd > -2.6 && sd <= 0.5) {
          const rim = Math.exp(-Math.pow((sd + 1.0) / 0.9, 2));
          const rimStrength = (0.11 * (1 - ty) + 0.035 * ty) * rim;
          tr += rimStrength;
          tg += rimStrength;
          tb += rimStrength * 1.05;
        }

        // Composite 3D eye centered inside the squircle
        const sx0 = srcCx + (dx - 0.5) * scale;
        const sy0 = srcCy + (dy - 0.5) * scale;
        const sx1 = srcCx + (dx + 0.5) * scale;
        const sy1 = srcCy + (dy + 0.5) * scale;
        if (sx1 >= 0 && sx0 < src.width && sy1 >= 0 && sy0 < src.height) {
          const [er, eg, eb, ea] = sampleArea(src, sx0, sy0, sx1, sy1);
          if (ea > 0) {
            tr = tr * (1 - ea) + er * ea;
            tg = tg * (1 - ea) + eg * ea;
            tb = tb * (1 - ea) + eb * ea;
          }
        }

        // Porter-Duff source-over tile onto outer drop shadow
        const outA = tileAlpha + a * (1 - tileAlpha);
        if (outA > 1e-6) {
          r = (tr * tileAlpha + r * a * (1 - tileAlpha)) / outA;
          g = (tg * tileAlpha + g * a * (1 - tileAlpha)) / outA;
          b = (tb * tileAlpha + b * a * (1 - tileAlpha)) / outA;
          a = outA;
        }
      }

      const idx = (y * size + x) * 4;
      out[idx] = clampByte(r);
      out[idx + 1] = clampByte(g);
      out[idx + 2] = clampByte(b);
      out[idx + 3] = clampByte(a);
    }
  }
  return { width: size, height: size, data: out };
}

function composeTransparentFavicon(
  src: Image,
  bounds: { minX: number; minY: number; maxX: number; maxY: number },
  size: number,
  fillRatio: number,
): Image {
  const out = new Uint8Array(size * size * 4);
  const cx = size * 0.5;
  const cy = size * 0.5;
  const srcW = bounds.maxX - bounds.minX + 1;
  const srcH = bounds.maxY - bounds.minY + 1;
  const srcSpan = Math.max(srcW, srcH);
  const srcCx = (bounds.minX + bounds.maxX) * 0.5;
  const srcCy = (bounds.minY + bounds.maxY) * 0.5;
  const scale = srcSpan / (size * fillRatio);

  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x + 0.5 - cx;
      const dy = y + 0.5 - cy;
      const sx0 = srcCx + (dx - 0.5) * scale;
      const sy0 = srcCy + (dy - 0.5) * scale;
      const sx1 = srcCx + (dx + 0.5) * scale;
      const sy1 = srcCy + (dy + 0.5) * scale;
      const [r, g, b, a] = sampleArea(src, sx0, sy0, sx1, sy1);
      const idx = (y * size + x) * 4;
      out[idx] = clampByte(r);
      out[idx + 1] = clampByte(g);
      out[idx + 2] = clampByte(b);
      out[idx + 3] = clampByte(a);
    }
  }
  return { width: size, height: size, data: out };
}

const [, , srcPath, appOut, extOut, ...faviconOuts] = process.argv;
if (!srcPath || !appOut || !extOut) {
  console.error("Usage: bun scripts/compose-icons.ts <src.png> <app.png> <ext.png> [favicon.png ...]");
  process.exit(1);
}

const src = decodePng(srcPath);
const bounds = findAlphaBounds(src);

// 1. macOS Dock squircle icon (Apple HIG 824x824 continuous superellipse inside 1024x1024 + subtle shadow)
const appIcon = composeSquircleIcon(src, bounds, 1024, 412, 626, true);
encodePng(appIcon, appOut);

// 2. Full-bleed squircle for Chrome extension icons (bold at 16px-128px)
const extIcon = composeSquircleIcon(src, bounds, 1024, 502, 790, false);
encodePng(extIcon, extOut);

// 3. Transparent floating eye website tab favicon (no squircle, fills 94% of 256x256 canvas)
if (faviconOuts.length > 0) {
  const favicon = composeTransparentFavicon(src, bounds, 256, 0.94);
  for (const outPath of faviconOuts) {
    encodePng(favicon, outPath);
  }
}
