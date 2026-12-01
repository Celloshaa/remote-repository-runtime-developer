import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const indexPath = path.join(root, 'node_modules', 'mcp-shrimp-task-manager', 'dist', 'index.js');
const pathsPath = path.join(root, 'node_modules', 'mcp-shrimp-task-manager', 'dist', 'utils', 'paths.js');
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

// The Linux lockfile keeps Shrimp's own Zod 3 compatibility.
if (!process.argv.includes('--paths-only')) {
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
  } else {
    if (source.split(oldImport).length - 1 !== 1) throw new Error('Shrimp converter import changed upstream; refusing unknown source shape.');
    if (callCount !== 15) throw new Error(`Shrimp converter call count changed upstream; expected 15, found ${callCount}.`);

    source = source.replace(oldImport, newImport).replaceAll('zodToJsonSchema(', 'toJSONSchema(');
    if (!source.includes(newImport) || (source.match(/toJSONSchema\(/g) ?? []).length !== 15) {
      throw new Error('Shrimp Zod 4 compatibility patch did not produce the expected source shape.');
    }
    fs.writeFileSync(indexPath, source);
    process.stdout.write(`Shrimp Zod 4 compatibility applied (zod=${zodVersion}, sdk=${sdkVersion}).\n`);
  }
}

let pathsSource = fs.readFileSync(pathsPath, 'utf8');
const brokenRootDecode = 'rootPath = firstFileRoot.uri.replace("file://", "");';
const fixedRootDecode = 'rootPath = fileURLToPath(firstFileRoot.uri);';
if (pathsSource.includes(fixedRootDecode)) {
  process.stdout.write('Shrimp Windows file-root compatibility already applied.\n');
} else {
  const rootDecodeCount = pathsSource.split(brokenRootDecode).length - 1;
  if (rootDecodeCount !== 1) {
    throw new Error(`Shrimp root URI decoder changed upstream; expected one legacy decoder, found ${rootDecodeCount}.`);
  }
  if (!pathsSource.includes('import { fileURLToPath } from "url";')) {
    throw new Error('Shrimp paths module no longer imports fileURLToPath; refusing unknown source shape.');
  }
  pathsSource = pathsSource
    .replace(brokenRootDecode, fixedRootDecode)
    .replace('const rootPath = null;', 'let rootPath = null;');
  if (!pathsSource.includes(fixedRootDecode) || pathsSource.includes(brokenRootDecode)) {
    throw new Error('Shrimp Windows file-root compatibility patch did not produce the expected source shape.');
  }
  fs.writeFileSync(pathsPath, pathsSource);
  process.stdout.write('Shrimp Windows file-root compatibility applied.\n');
}

const packageRootDataDir = 'return path.join(PROJECT_ROOT, process.env.DATA_DIR);';
const rootPathDataDir = 'return path.join(rootPath, process.env.DATA_DIR);';
const absoluteRootDataDir = 'return path.join(process.env.DATA_DIR, lastFolderName);';
const repositoryCwdDataDir = 'return path.resolve(process.cwd(), process.env.DATA_DIR);';
const exactAbsoluteDataDir = 'return process.env.DATA_DIR;';
const packageRootCount = pathsSource.split(packageRootDataDir).length - 1;
const rootPathCount = pathsSource.split(rootPathDataDir).length - 1;
const absoluteRootCount = pathsSource.split(absoluteRootDataDir).length - 1;
const cwdCount = pathsSource.split(repositoryCwdDataDir).length - 1;
if (packageRootCount === 0 && rootPathCount === 0 && absoluteRootCount === 0 && cwdCount >= 2) {
  process.stdout.write('Shrimp repository DATA_DIR isolation already applied.\n');
} else {
  if (packageRootCount > 1 || rootPathCount > 1 || absoluteRootCount > 1) {
    throw new Error(
      `Shrimp DATA_DIR resolution changed upstream; package=${packageRootCount}, root=${rootPathCount}, absolute-root=${absoluteRootCount}.`
    );
  }
  if (packageRootCount + cwdCount < 1 || rootPathCount + cwdCount < 1) {
    throw new Error('Shrimp DATA_DIR resolution no longer exposes the expected relative fallback branches.');
  }
  pathsSource = pathsSource
    .replaceAll(packageRootDataDir, repositoryCwdDataDir)
    .replaceAll(rootPathDataDir, repositoryCwdDataDir)
    .replace(absoluteRootDataDir, exactAbsoluteDataDir);
  const finalCwdCount = pathsSource.split(repositoryCwdDataDir).length - 1;
  if (
    finalCwdCount < 2 ||
    pathsSource.includes(packageRootDataDir) ||
    pathsSource.includes(rootPathDataDir) ||
    pathsSource.includes(absoluteRootDataDir)
  ) {
    throw new Error('Shrimp repository DATA_DIR isolation patch did not produce the expected source shape.');
  }
  fs.writeFileSync(pathsPath, pathsSource);
  process.stdout.write('Shrimp DATA_DIR is now isolated to the repository process cwd and ignores stale MCP roots.\n');
}
