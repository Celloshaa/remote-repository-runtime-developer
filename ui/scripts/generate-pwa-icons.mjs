import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const outputDir = resolve(here, '../public');

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (0xedb88320 & -(crc & 1));
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const typeBuffer = Buffer.from(type, 'ascii');
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const checksum = Buffer.alloc(4);
  checksum.writeUInt32BE(crc32(Buffer.concat([typeBuffer, data])));
  return Buffer.concat([length, typeBuffer, data, checksum]);
}

function buildPng(size) {
  const bg = [15, 108, 189];
  const fg = [255, 255, 255];
  const rows = [];
  for (let y = 0; y < size; y += 1) {
    const row = Buffer.alloc(1 + size * 3);
    let offset = 1;
    const ny = y / size;
    for (let x = 0; x < size; x += 1) {
      const nx = x / size;
      const stem = nx >= 0.29 && nx <= 0.39 && ny >= 0.24 && ny <= 0.76;
      const dx = (nx - 0.43) / 0.25;
      const dy = (ny - 0.50) / 0.27;
      const idx = (nx - 0.43) / 0.14;
      const idy = (ny - 0.50) / 0.16;
      const ring = dx * dx + dy * dy <= 1 && idx * idx + idy * idy >= 1 && nx >= 0.36;
      const color = stem || ring ? fg : bg;
      row[offset++] = color[0];
      row[offset++] = color[1];
      row[offset++] = color[2];
    }
    rows.push(row);
  }

  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8;
  header[9] = 2;

  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(Buffer.concat(rows), { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

mkdirSync(outputDir, { recursive: true });
for (const size of [192, 512]) {
  writeFileSync(resolve(outputDir, `developer-icon-${size}.png`), buildPng(size));
}
