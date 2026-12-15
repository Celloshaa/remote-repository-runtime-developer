import { readFile, writeFile } from 'node:fs/promises';
import path from 'node:path';

const packageRoot = process.argv[2];
if (!packageRoot) {
  throw new Error('FloeBrowser package root argument is required');
}

const manifestPath = path.join(packageRoot, 'package.json');
const manifest = JSON.parse(await readFile(manifestPath, 'utf8'));
if (manifest.version !== '0.1.28') {
  throw new Error(`Expected @floegence/floebrowser 0.1.28, got ${manifest.version ?? 'unknown'}`);
}

const recorderPath = path.join(packageRoot, 'dist/assets/recorder.js');
const source = await readFile(recorderPath, 'utf8');
const masked = 'maskInputOptions:{password:!0}';
const unmasked = 'maskInputOptions:{password:!1}';
const matches = source.split(masked).length - 1;

if (matches !== 1 || source.includes(unmasked)) {
  throw new Error(
    `Unexpected FloeBrowser recorder mask shape: masked=${matches} unmasked=${source.includes(unmasked)}`,
  );
}

const patched = source.replace(masked, unmasked);
if (patched.includes(masked) || patched.split(unmasked).length - 1 !== 1) {
  throw new Error('FloeBrowser password mask patch did not apply exactly once');
}

await writeFile(recorderPath, patched);
