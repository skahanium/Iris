// 零依赖 PNG 解码 + 逐像素差异。
//
// 视觉回归不引入像素比对库（保持供应链最小化）：PNG 解码只需要 zlib（Node 内置）
// 加一层 scanline unfilter，Chrome 的 Page.captureScreenshot 产出恒为 8bit
// 非隔行 RGB/RGBA，覆盖这两种 colorType 即可。

import { inflateSync } from "node:zlib";

const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

/** @typedef {{ width: number, height: number, channels: number, data: Buffer }} DecodedPng */

/**
 * 解码 PNG。仅支持 8bit、非隔行的 RGB(2) / RGBA(6) —— Chrome 截图恒在此范围内。
 * @param {Buffer} buf
 * @returns {DecodedPng}
 */
export function decodePng(buf) {
  if (buf.length < 8 || !buf.subarray(0, 8).equals(PNG_SIGNATURE)) {
    throw new Error("不是 PNG（签名不符）");
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  let interlace = 0;
  const idat = [];
  while (offset + 8 <= buf.length) {
    const length = buf.readUInt32BE(offset);
    const type = buf.toString("latin1", offset + 4, offset + 8);
    const dataStart = offset + 8;
    const dataEnd = dataStart + length;
    if (dataEnd > buf.length) throw new Error(`PNG chunk ${type} 越界`);
    if (type === "IHDR") {
      width = buf.readUInt32BE(dataStart);
      height = buf.readUInt32BE(dataStart + 4);
      bitDepth = buf[dataStart + 8];
      colorType = buf[dataStart + 9];
      interlace = buf[dataStart + 12];
    } else if (type === "IDAT") {
      idat.push(buf.subarray(dataStart, dataEnd));
    } else if (type === "IEND") {
      break;
    }
    offset = dataEnd + 4; // 跳过 CRC
  }
  if (bitDepth !== 8) throw new Error(`不支持的位深 ${bitDepth}（仅支持 8）`);
  if (interlace !== 0) throw new Error("不支持隔行 PNG");
  const channels = colorType === 6 ? 4 : colorType === 2 ? 3 : 0;
  if (channels === 0) throw new Error(`不支持的 colorType ${colorType}（仅支持 2/6）`);
  if (idat.length === 0) throw new Error("PNG 缺少 IDAT");

  const raw = inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const expected = (stride + 1) * height;
  if (raw.length < expected) {
    throw new Error(`PNG 数据不足：${raw.length} < ${expected}`);
  }

  const data = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y += 1) {
    const filter = raw[y * (stride + 1)];
    const src = y * (stride + 1) + 1;
    const dst = y * stride;
    for (let x = 0; x < stride; x += 1) {
      const rawByte = raw[src + x];
      const left = x >= channels ? data[dst + x - channels] : 0;
      const up = y > 0 ? data[dst + x - stride] : 0;
      const upLeft = y > 0 && x >= channels ? data[dst + x - stride - channels] : 0;
      let value;
      switch (filter) {
        case 0:
          value = rawByte;
          break;
        case 1:
          value = rawByte + left;
          break;
        case 2:
          value = rawByte + up;
          break;
        case 3:
          value = rawByte + ((left + up) >> 1);
          break;
        case 4:
          value = rawByte + paeth(left, up, upLeft);
          break;
        default:
          throw new Error(`未知 PNG filter ${filter}（第 ${y} 行）`);
      }
      data[dst + x] = value & 0xff;
    }
  }
  return { width, height, channels, data };
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  if (pa <= pb && pa <= pc) return a;
  if (pb <= pc) return b;
  return c;
}

/**
 * 逐像素比较。尺寸不同直接判为「不可比」。
 * @param {DecodedPng} a
 * @param {DecodedPng} b
 * @param {number} threshold 单通道差值超过它才算变化（抗锯齿噪声容差）
 * @returns {{ comparable: boolean, changed: number, total: number, ratio: number, maxDelta: number, bbox: { x: number, y: number, w: number, h: number } | null }}
 */
export function diffPng(a, b, threshold = 8) {
  if (a.width !== b.width || a.height !== b.height || a.channels !== b.channels) {
    return { comparable: false, changed: 0, total: 0, ratio: 1, maxDelta: 255, bbox: null };
  }
  const total = a.width * a.height;
  let changed = 0;
  let maxDelta = 0;
  // v0.13.1 / M6-4：变化区域外接矩形（图片像素坐标；无变化 → null）。
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -1;
  let maxY = -1;
  const width = a.width;
  for (let i = 0; i < total; i += 1) {
    const base = i * a.channels;
    let delta = 0;
    // alpha 通道（若有）不参与：透明区域差异不代表视觉差异
    const compareChannels = Math.min(a.channels, 3);
    for (let c = 0; c < compareChannels; c += 1) {
      const d = Math.abs(a.data[base + c] - b.data[base + c]);
      if (d > delta) delta = d;
    }
    if (delta > maxDelta) maxDelta = delta;
    if (delta > threshold) {
      changed += 1;
      const x = i % width;
      const y = (i - x) / width;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  const bbox = changed > 0 ? { x: minX, y: minY, w: maxX - minX + 1, h: maxY - minY + 1 } : null;
  return { comparable: true, changed, total, ratio: total === 0 ? 0 : changed / total, maxDelta, bbox };
}
