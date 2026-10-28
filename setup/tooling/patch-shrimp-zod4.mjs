import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const indexPath = path.join(root, 'node_modules', 'mcp-shrimp-task-manager', 'dist', 'index.js');
const requireFromShrimp = createRequire(indexPath);

function packageVersion(entrySpecifier, expectedName) {
  let current = path.dirname(requireFromShrimp.resolve(entrySpecifier));
  for (;;) {
    const packagePath = path.join(current, 'package.json');
    if (fs.existsSync(packagePath)) {
      const metadata = JSON.parse(fs.readFileSync(packagePath, 'utf8'));
      if (metadata.name === expectedName && metadata.version) return metadata.version;
    }
    const parent = path.dirname(current);
    if (parent === current) break;
    current = parent;
  }
  throw new Error(`Cannot locate package metadata for ${expectedName}`);
}

function versionTuple(text) {
  const match = /^(\d+)\.(\d+)\.(\d+)/.exec(text);
  if (!match) throw new Error(`Invalid semantic version: ${text}`);
  return match.slice(1).map(Number);
}

function atLeast(actual, minimum) {
  const a = versionTuple(actual);
  const b = versionTuple(minimum);
  for (let i = 0; i < 3; i += 1) {
    if (a[i] !== b[i]) return a[i] > b[i];
  }
  return true;
}

const zodVersion = packageVersion('zod', 'zod');
const sdkVersion = packageVersion('@modelcontextprotocol/sdk/client/index.js', '@modelcontextprotocol/sdk');
if (!atLeast(zodVersion, '4.6.6')) throw new Error(`Developer requires Zod >=4.6.6, found ${zodVersion}`);
if (!atLeast(sdkVersion, '1.32.0')) throw new Error(`Developer requires MCP SDK >=1.32.0, found ${sdkVersion}`);

let source = fs.readFileSync(indexPath, 'utf8');
const oldImport = 'import { zodToJsonSchema } from "zod-to-json-schema";';
const newImport = 'import { toJSONSchema } from "zod";';
const callCount = (source.match(/zodToJsonSchema\(/g) ?? []).length;

if (source.includes(newImport) && callCount === 0) {
  process.stdout.write(`Shrimp Zod 4 compatibility already applied (zod=${zodVersion}, sdk=${sdkVersion}).\n`);
  process.exit(0);
}
if (source.split(oldImport).length - 1 !== 1) throw new Error('Shrimp converter import changed upstream; refusing unknown source shape.');
if (callCount !== 15) throw new Error(`Shrimp converter call count changed upstream; expected 15, found ${callCount}.`);

source = source.replace(oldImport, newImport).replaceAll('zodToJsonSchema(', 'toJSONSchema(');
if (!source.includes(newImport) || (source.match(/toJSONSchema\(/g) ?? []).length !== 15) {
  throw new Error('Shrimp Zod 4 compatibility patch did not produce the expected source shape.');
}
fs.writeFileSync(indexPath, source);
process.stdout.write(`Shrimp Zod 4 compatibility applied (zod=${zodVersion}, sdk=${sdkVersion}).\n`);
