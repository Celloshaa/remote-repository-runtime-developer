"""Prepare immutable Linux dependencies on GitHub; never build on the runtime server."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import urllib.request


def run(*arguments, env=None):
    subprocess.run([str(x) for x in arguments], check=True, env=env)


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as source:
        for block in iter(lambda: source.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def download(url, path, expected):
    with urllib.request.urlopen(url) as source, path.open('wb') as target:
        shutil.copyfileobj(source, target)
    if digest(path) != expected:
        raise RuntimeError('Upstream archive integrity mismatch: ' + path.name)


def expose_browser_page_identity(package_root):
    """Include stable CDP identity in private page metadata for Work Sessions.

    No tool schema or browser behavior changes. Runner removes this field from
    model-facing results after joining numeric page IDs to opener ancestry.
    """
    response = package_root / 'build/src/McpResponse.js'
    source = response.read_text()
    original = '        id: mcpPage.id,\n        url: mcpPage.url(),'
    replacement = '        id: mcpPage.id,\n        targetId: mcpPage.targetId,\n        url: mcpPage.url(),'
    if source.count(original) != 1:
        raise RuntimeError('Pinned Chrome MCP page metadata shape changed')
    response.write_text(source.replace(original, replacement))


def main():
    if sys.platform != 'linux' or platform.machine() != 'x86_64' or os.environ.get('GITHUB_ACTIONS') != 'true':
        raise RuntimeError('Use the GitHub Linux x86_64 component workflow')
    root = Path(__file__).resolve().parents[3]
    source_commit = os.environ.get('DEVELOPER_SOURCE_SHA', os.environ.get('GITHUB_SHA', '')).lower()
    if len(source_commit) != 40 or any(ch not in '0123456789abcdef' for ch in source_commit):
        raise RuntimeError('DEVELOPER_SOURCE_SHA is not a full Git commit')
    pins = {}
    section = ''
    for line in (root / 'release.toml').read_text().splitlines():
        if match := re.fullmatch(r'\[([^\]]+)\]', line.strip()):
            section = match[1]
        elif match := re.fullmatch(r'([a-z0-9_]+)\s*=\s*"([^"]+)"', line.strip()):
            pins[section + '.' + match[1]] = match[2]
    work = root / 'linux-components-work'
    work.mkdir(exist_ok=False)
    runtime = work / 'runtime'
    runtime.mkdir()
    resources = {}
    # Official prebuilt Node, verified against its release checksum inventory.
    version = pins['toolchain.node_build']
    node_archive = f'node-v{version}-linux-x64.tar.xz'
    base = f'https://nodejs.org/dist/v{version}/'
    with urllib.request.urlopen(base + 'SHASUMS256.txt') as response:
        checksums = dict((name, sha) for sha, name in (line.split() for line in response.read().decode().splitlines()))
    download(base + node_archive, work / node_archive, checksums[node_archive])
    node_root = runtime / 'node'
    node_root.mkdir()
    run('tar', '-xJf', work / node_archive, '--strip-components=1', '-C', node_root)
    node = node_root / 'bin/node'
    resources['node'] = str(node.relative_to(work))
    environment = dict(os.environ, PATH=str(node.parent) + os.pathsep + os.environ['PATH'])
    # Reuse already-built upstream native binaries with pinned immutable digests.
    archives = [
        ('octofs', f"https://github.com/Muvon/octofs/releases/download/{pins['upstream.octofs_release']}/octofs-{pins['upstream.octofs_release']}-{pins['linux.octofs_target']}.tar.gz", pins['linux.octofs_sha256']),
        ('mcpls', f"https://github.com/bug-ops/mcpls/releases/download/v{pins['upstream.mcpls_release']}/{pins['linux.mcpls_asset']}", pins['linux.mcpls_sha256']),
    ]
    for name, url, expected in archives:
        archive = work / (name + '.tar.gz')
        download(url, archive, expected)
        folder = runtime / name
        folder.mkdir()
        run('tar', '-xzf', archive, '-C', folder)
        candidates = [p for p in folder.rglob(name) if p.is_file()]
        if len(candidates) != 1:
            raise RuntimeError('Ambiguous upstream executable: ' + name)
        binary = candidates[0]
        run(binary, '--version')  # Ubuntu22.04 ABI proof, older than the Debian12 target.
        resources[name] = str(binary.relative_to(work))
    # Official GitHub MCP native binary. Package it here so fresh runtime hosts need no Docker or Go.
    github_version = pins['upstream.github_mcp_server_release']
    github_asset = f'github-mcp-server_Linux_x86_64.tar.gz'
    github_archive = work / github_asset
    download(
        f'https://github.com/github/github-mcp-server/releases/download/v{github_version}/{github_asset}',
        github_archive,
        pins['linux.github_mcp_server_sha256'],
    )
    github_root = runtime / 'github-mcp-server'
    github_root.mkdir()
    run('tar', '-xzf', github_archive, '-C', github_root)
    github_binary = github_root / 'github-mcp-server'
    if not github_binary.is_file():
        raise RuntimeError('GitHub MCP release archive did not contain github-mcp-server')
    run(github_binary, '--version')
    resources['github'] = str(github_binary.relative_to(work))
    tooling = runtime / 'tooling'
    tooling.mkdir()
    for name in ['package.json', 'package-lock.json']:
        shutil.copy2(root / 'setup/tooling' / name, tooling / name)
    projection = tooling / 'browser-projection'
    shutil.copytree(root / 'setup/tooling/browser-projection', projection)
    run('npm', 'ci', '--no-audit', '--no-fund', '--prefix', tooling, env=environment)
    shrimp_patch = tooling / 'patch-shrimp-zod4.mjs'
    shutil.copy2(root / 'setup/tooling/patch-shrimp-zod4.mjs', shrimp_patch)
    run(node, shrimp_patch, '--paths-only', env=environment)
    shrimp_patch.unlink()
    shrimp_paths = tooling / 'node_modules/mcp-shrimp-task-manager/dist/utils/paths.js'
    run(node, '--input-type=module', '-e', """
        import assert from 'node:assert/strict';
        import path from 'node:path';
        import { pathToFileURL } from 'node:url';
        const { getDataDir, setGlobalServer } = await import(process.argv[1]);
        process.env.DATA_DIR = '.developer/planner';
        const expected = path.resolve(process.cwd(), process.env.DATA_DIR);
        assert.equal(await getDataDir(), expected);
        setGlobalServer({ listRoots: async () => ({ roots: [
            { uri: pathToFileURL(path.resolve('other-repository')).href },
        ] }) });
        assert.equal(await getDataDir(), expected);
        process.env.DATA_DIR = expected;
        assert.equal(await getDataDir(), expected);
    """, shrimp_paths.as_uri(), env=environment)
    expose_browser_page_identity(tooling / 'node_modules/chrome-devtools-mcp')
    floe_patch = tooling / 'patch-floebrowser-fidelity.mjs'
    shutil.copy2(root / 'setup/tooling/patch-floebrowser-fidelity.mjs', floe_patch)
    run(node, floe_patch, tooling / 'node_modules/@floegence/floebrowser', env=environment)
    floe_patch.unlink()
    esbuild = tooling / 'node_modules/.bin/esbuild'
    run(
        esbuild,
        projection / 'viewer.ts',
        '--bundle',
        '--platform=browser',
        '--format=esm',
        f"--outfile={projection / 'viewer.js'}",
        env=environment,
    )
    viewer_js = projection / 'viewer.js'
    viewer_css = projection / 'viewer.css'
    if not viewer_js.is_file() or not viewer_css.is_file():
        raise RuntimeError('FloeBrowser viewer bundle was not produced')
    (projection / 'viewer.ts').unlink()
    run('npm', 'prune', '--omit=dev', '--no-audit', '--no-fund', '--prefix', tooling, env=environment)
    packages = {
        'browser': ('chrome-devtools-mcp', 'chrome-devtools-mcp'),
        'gitnexus': ('gitnexus', 'gitnexus'),
        'shrimp': ('mcp-shrimp-task-manager', 'mcp-shrimp-task-manager'),
        'pyright': ('pyright', 'pyright-langserver'),
        'typescript_language_server': ('typescript-language-server', 'typescript-language-server'),
    }
    for name, (package, command) in packages.items():
        package_root = tooling / 'node_modules' / package
        data = json.loads((package_root / 'package.json').read_text())
        entry = data['bin'] if isinstance(data['bin'], str) else data['bin'][command]
        executable = (package_root / entry).resolve(strict=True)
        resources[name] = str(executable.relative_to(work))
    resources['typescript_tsserver'] = str((tooling / 'node_modules/typescript/lib/tsserver.js').relative_to(work))
    resources['browser_projection_host'] = str((projection / 'host.mjs').relative_to(work))
    # The source extraction and platform-independent repair remain owned by the
    # canonical packaging function. Only node-pty's Linux addon is built here.
    run('pwsh', '-NoProfile', '-NonInteractive', '-File', Path(__file__).parent / 'Prepare-Terminal.ps1', '-Root', root, '-Work', work,
        '-Version', pins['upstream.mcp_shell_server_release'], '-ExpectedSha', pins['windows.mcp_shell_server_sha256'])
    terminal = runtime / 'terminal'
    run('npm', 'ci', '--omit=dev', '--ignore-scripts', '--no-audit', '--no-fund', '--prefix', terminal, env=environment)
    run('npm', 'rebuild', 'node-pty', '--prefix', terminal, env=environment)
    run(node, '-e', "require(process.argv[1]); console.log('Linux PTY addon loaded')", terminal / 'node_modules/node-pty', env=environment)
    resources['terminal'] = str((terminal / 'dist/index.js').relative_to(work))
    files, symlinks = {}, {}
    for path in sorted(runtime.rglob('*')):
        relative = str(path.relative_to(work))
        if path.is_symlink():
            path.resolve(strict=True).relative_to(work)
            symlinks[relative] = os.readlink(path)
        elif path.is_file():
            files[relative] = digest(path)
    manifest = {'schema': 1, 'purpose': 'linux-components', 'version': pins['release.version'], 'source_commit': source_commit,
                'resources': resources, 'files': files, 'symlinks': symlinks,
                'system_dependencies': {'chrome': '/usr/bin/google-chrome-stable', 'git': '/usr/bin/git'}}
    (work / 'linux-components.json').write_text(json.dumps(manifest, indent=2) + '\n')
    output = root / 'linux-components-artifact'
    output.mkdir(exist_ok=False)
    archive = output / 'developer-linux-components-x86_64.tar.gz'
    run('tar', '-czf', archive, '-C', work, 'runtime', 'linux-components.json')
    (output / 'SHA256.txt').write_text(digest(archive) + '  ' + archive.name + '\n')
    shutil.copy2(work / 'linux-components.json', output / 'linux-components.json')
    (output / 'source-commit.txt').write_text(source_commit + '\n')


if __name__ == '__main__':
    main()
