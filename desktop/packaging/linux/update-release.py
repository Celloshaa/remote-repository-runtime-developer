#!/usr/bin/env python3
"""Install one exact verified Developer Linux release artifact with rollback."""

from __future__ import annotations

import argparse
import ctypes
import fcntl
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import time
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener
import zipfile


ROOT = Path("/opt/developer")
RELEASES = ROOT / "releases"
CURRENT = ROOT / "current"
STATE = Path("/var/lib/developer/instance")
UNIT = "developer@instance.service"
UNIT_PATH = Path("/etc/systemd/system/developer@.service")
STABLE_UPDATER = ROOT / "update-release.py"
STABLE_ROOT_ACCESS = ROOT / "root-access.py"
RUNTIME_CONFIG = STATE / "runtime.json"
ACTIVE_COMPONENT_RECEIPT = STATE / "components/active/linux-runtime.json"
HEX40 = re.compile(r"^[a-f0-9]{40}$")
HEX64 = re.compile(r"^[a-f0-9]{64}$")
LEGACY_RELEASE_STAGE_ROOT = Path("/var/tmp")
LEGACY_RELEASE_STAGE = re.compile(r"^developer-release-[0-9]+$")
LEGACY_RELEASE_STAGE_MIN_AGE_SECONDS = 24 * 60 * 60


def fail(message: str) -> None:
    raise RuntimeError(message)


def ensure_node_runtime_dependency() -> None:
    """Ensure the canonical bundled Node can load its required GCC atomic runtime."""
    try:
        ctypes.CDLL("libatomic.so.1")
        return
    except OSError:
        pass
    if not shutil.which("apt-get"):
        fail("Install libatomic1 before activating Developer")
    run("apt-get", "update")
    run("apt-get", "install", "-y", "--no-install-recommends", "libatomic1")
    try:
        ctypes.CDLL("libatomic.so.1")
    except OSError as error:
        fail(f"Developer Node runtime dependency libatomic.so.1 is unavailable after provisioning: {error}")


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def run(*args: object, check: bool = True, capture: bool = False) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(arg) for arg in args],
        check=check,
        text=True,
        capture_output=capture,
    )


def atomic_copy(source: Path, target: Path, mode: int) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(
        dir=target.parent, prefix=f".{target.name}.", delete=False
    ) as handle:
        temporary = Path(handle.name)
    try:
        shutil.copyfile(source, temporary)
        os.chmod(temporary, mode)
        with temporary.open("rb") as handle:
            os.fsync(handle.fileno())
        os.replace(temporary, target)
    finally:
        temporary.unlink(missing_ok=True)


def sync_delivery_skill(release_root: Path) -> None:
    source = release_root / "skills" / "efficient-continuous-delivery"
    target = STATE / "skills" / source.name
    if not (source / "SKILL.md").is_file():
        fail("verified release is missing the mandatory delivery Skill")
    run("install", "-d", "-m", "0700", "-o", "developer", "-g", "developer", target.parent)
    with tempfile.TemporaryDirectory(dir=target.parent, prefix=".delivery-skill-") as directory:
        directory = Path(directory)
        staged = directory / source.name
        shutil.copytree(source, staged, symlinks=True)
        run("chown", "-R", "developer:developer", staged)
        if target.exists() or target.is_symlink():
            os.replace(target, directory / "previous")
        os.replace(staged, target)
    if not (target / "SKILL.md").is_file():
        fail("mandatory delivery Skill synchronization is incomplete")


def replace_pointer(target: Path) -> None:
    with tempfile.TemporaryDirectory(dir=ROOT, prefix=".activation-") as directory:
        link = Path(directory) / "current"
        link.symlink_to(target)
        os.replace(link, CURRENT)


def safe_relative(value: str, label: str) -> PurePosixPath:
    path = PurePosixPath(value)
    if path.is_absolute() or not path.parts or any(part in ("", ".", "..") for part in path.parts):
        fail(f"{label} contains an unsafe path: {value}")
    return path


def safe_extract_zip(archive: Path, destination: Path) -> None:
    destination = destination.resolve()
    with zipfile.ZipFile(archive) as bundle:
        for info in bundle.infolist():
            relative = safe_relative(info.filename.rstrip("/"), "artifact ZIP") if info.filename.rstrip("/") else None
            if relative is None:
                continue
            target = destination.joinpath(*relative.parts)
            resolved_parent = target.parent.resolve()
            if resolved_parent != destination and destination not in resolved_parent.parents:
                fail("artifact ZIP path escapes staging")
            mode = (info.external_attr >> 16) & 0xFFFF
            if stat.S_IFMT(mode) == stat.S_IFLNK:
                fail("artifact ZIP may not contain symlinks")
            if info.is_dir():
                target.mkdir(parents=True, exist_ok=True)
                continue
            target.parent.mkdir(parents=True, exist_ok=True)
            with bundle.open(info) as source, target.open("xb") as output:
                shutil.copyfileobj(source, output)


def safe_extract_tar(archive: Path, destination: Path) -> None:
    destination = destination.resolve()
    with tarfile.open(archive, "r:gz") as bundle:
        for member in bundle.getmembers():
            relative = safe_relative(member.name.rstrip("/"), "release archive") if member.name.rstrip("/") else None
            if relative is None:
                continue
            target = destination.joinpath(*relative.parts).resolve()
            if target != destination and destination not in target.parents:
                fail("release archive path escapes staging")
            if member.ischr() or member.isblk() or member.isfifo():
                fail("release archive contains unsupported special files")
            if member.issym():
                link = PurePosixPath(member.linkname)
                if link.is_absolute():
                    fail("release archive contains an absolute symlink")
                resolved = (target.parent / Path(*link.parts)).resolve()
                if resolved != destination and destination not in resolved.parents:
                    fail("release archive symlink escapes staging")
            if member.islnk():
                link = safe_relative(member.linkname, "release hardlink")
                resolved = destination.joinpath(*link.parts).resolve()
                if resolved != destination and destination not in resolved.parents:
                    fail("release archive hardlink escapes staging")
        bundle.extractall(destination)


class SafeRedirect(HTTPRedirectHandler):
    def redirect_request(self, request, fp, code, msg, headers, newurl):
        redirected = super().redirect_request(request, fp, code, msg, headers, newurl)
        if (
            redirected is not None
            and urlsplit(request.full_url).hostname != urlsplit(newurl).hostname
        ):
            redirected.remove_header("Authorization")
        return redirected


def artifact_identity(url: str, artifact_id: str, repository: str, transport: str = "actions") -> str:
    parsed = urlsplit(url)
    if parsed.scheme != "https" or not parsed.hostname or parsed.username or parsed.password or parsed.fragment:
        fail("artifact URL must be an exact HTTPS URL without embedded credentials")
    if transport == "release-asset":
        if parsed.netloc != "api.github.com" or parsed.path != f"/repos/{repository}/releases/assets/{artifact_id}" or parsed.query:
            fail("Release asset API URL does not match repository/asset identity")
    elif transport != "actions":
        fail("Unsupported artifact transport")
    elif parsed.hostname == "api.github.com":
        match = re.fullmatch(
            r"/repos/([^/]+)/([^/]+)/actions/artifacts/([0-9]+)/zip",
            parsed.path,
        )
        if (
            not match
            or match.group(3) != artifact_id
            or f"{match.group(1)}/{match.group(2)}" != repository
        ):
            fail("GitHub artifact API URL does not match repository/artifact identity")
    return repository


def download_artifact(url: str, target: Path) -> None:
    parsed = urlsplit(url)
    headers = {"User-Agent": "Developer-Linux-Updater"}
    if parsed.hostname == "api.github.com":
        token = os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")
        if not token:
            fail(
                "GitHub API artifact URLs require GITHUB_TOKEN or GH_TOKEN; "
                "a short-lived signed HTTPS artifact URL may be supplied without server credentials"
            )
        headers.update({
            "Accept": "application/octet-stream" if "/releases/assets/" in parsed.path else "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        })
    request = Request(url, headers=headers)
    opener = build_opener(ProxyHandler({}), SafeRedirect())
    with opener.open(request, timeout=120) as source, target.open("xb") as output:
        shutil.copyfileobj(source, output)


def artifact_root(extracted: Path) -> Path:
    required = {"source-commit.txt", "provenance.json", "SHA256.txt"}
    if required.issubset({path.name for path in extracted.iterdir()}):
        return extracted
    entries = list(extracted.iterdir())
    if len(entries) == 1 and entries[0].is_dir():
        nested = entries[0]
        if required.issubset({path.name for path in nested.iterdir()}):
            return nested
    fail("canonical artifact ZIP does not contain the required release root")


def read_json(path: Path, label: str) -> dict:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"invalid {label}: {error}")
    if not isinstance(value, dict):
        fail(f"{label} must be a JSON object")
    return value


def component_member(root: Path, relative: str) -> Path:
    posix = safe_relative(relative, "component manifest")
    path = root.joinpath(*posix.parts)
    resolved = path.resolve(strict=True)
    canonical_root = root.resolve(strict=True)
    if resolved != canonical_root and canonical_root not in resolved.parents:
        fail(f"component member escapes bundle: {relative}")
    return path


def verify_online_surface(package: Path, release: dict, source_sha: str) -> dict:
    surface = package / "online-surface"
    manifest = read_json(surface / "manifest.json", "online-surface manifest")
    expected_digest = str(release.get("online_surface_digest", "")).lower()
    if (
        manifest.get("schema") != 1
        or manifest.get("purpose") != "developer-online-surface"
        or manifest.get("source_commit") != source_sha
        or manifest.get("online_surface_digest") != expected_digest
        or not HEX64.fullmatch(expected_digest)
    ):
        fail("online-surface manifest provenance mismatch")
    files = manifest.get("files")
    if not isinstance(files, dict) or not files:
        fail("online-surface manifest file inventory is invalid")
    expected_files = set()
    for relative, expected in files.items():
        if (
            not isinstance(relative, str)
            or not isinstance(expected, str)
            or not HEX64.fullmatch(expected.lower())
        ):
            fail("online-surface manifest file digest entry is invalid")
        posix = safe_relative(relative, "online-surface manifest")
        path = surface.joinpath(*posix.parts)
        resolved = path.resolve(strict=True)
        canonical = surface.resolve(strict=True)
        if resolved != canonical and canonical not in resolved.parents:
            fail(f"online-surface member escapes payload: {relative}")
        if not path.is_file() or path.is_symlink() or digest(path) != expected.lower():
            fail(f"online-surface checksum mismatch: {relative}")
        expected_files.add(relative)
    actual_files = {
        path.relative_to(surface).as_posix()
        for path in surface.rglob("*")
        if path.is_file() and not path.is_symlink() and path != surface / "manifest.json"
    }
    if actual_files != expected_files:
        fail("online-surface manifest inventory does not match the payload tree")
    if not (surface / "worker.mjs").is_file() or not (surface / "edge.json").is_file():
        fail("online-surface payload is incomplete")
    assets = surface / "assets"
    if not assets.is_dir() or not any(path.is_file() for path in assets.rglob("*")):
        fail("online-surface contains no UI assets")
    return manifest


def verify_release_tree(
    package: Path, source_sha: str, *, require_updater: bool = True
) -> tuple[dict, dict]:
    release = read_json(package / "release.json", "release.json")
    if (
        release.get("purpose") != "developer-linux-release"
        or release.get("source_commit") != source_sha
        or release.get("target") != "x86_64-unknown-linux-gnu"
        or os.uname().machine != "x86_64"
    ):
        fail("release.json provenance does not match the requested Linux candidate")

    required_hashes = {
        "developer": "binary_sha256",
        "developer@.service": "service_sha256",
        "install.sh": "installer_sha256",
        "components/linux-components.json": "component_manifest_sha256",
    }
    if require_updater:
        required_hashes["update-release.py"] = "updater_sha256"
        required_hashes["root_access.py"] = "root_access_sha256"
        required_hashes["deploy-online-surface.py"] = "online_deployer_sha256"
        required_hashes["online-surface/manifest.json"] = "online_surface_manifest_sha256"
    for relative, field in required_hashes.items():
        expected = str(release.get(field, "")).lower()
        if not HEX64.fullmatch(expected):
            fail(f"release.json is missing a valid {field}")
        path = package / relative
        if not path.is_file() or digest(path) != expected:
            fail(f"release checksum mismatch: {relative}")

    if require_updater:
        verify_online_surface(package, release, source_sha)

    component_root = package / "components"
    manifest = read_json(component_root / "linux-components.json", "Linux component manifest")
    if (
        manifest.get("schema") != 1
        or manifest.get("purpose") != "linux-components"
        or manifest.get("source_commit") != source_sha
    ):
        fail("component manifest provenance mismatch")
    files = manifest.get("files")
    symlinks = manifest.get("symlinks")
    if not isinstance(files, dict) or not isinstance(symlinks, dict):
        fail("component manifest file inventory is invalid")
    for relative, expected in files.items():
        if not isinstance(relative, str) or not isinstance(expected, str) or not HEX64.fullmatch(expected.lower()):
            fail("component manifest file digest entry is invalid")
        path = component_member(component_root, relative)
        if not path.is_file() or path.is_symlink() or digest(path) != expected.lower():
            fail(f"component checksum mismatch: {relative}")
    for relative, expected in symlinks.items():
        if not isinstance(relative, str) or not isinstance(expected, str):
            fail("component manifest symlink entry is invalid")
        path = component_root.joinpath(*safe_relative(relative, "component symlink").parts)
        if not path.is_symlink() or os.readlink(path) != expected:
            fail(f"component symlink mismatch: {relative}")
        resolved = path.resolve(strict=True)
        canonical_root = component_root.resolve(strict=True)
        if resolved != canonical_root and canonical_root not in resolved.parents:
            fail(f"component symlink escapes bundle: {relative}")
    return release, manifest


def verify_outer_artifact(root: Path, source_sha: str, repository: str) -> tuple[Path, dict]:
    if (root / "source-commit.txt").read_text(encoding="utf-8").strip().lower() != source_sha:
        fail("artifact source SHA does not match requested candidate")
    provenance = read_json(root / "provenance.json", "artifact provenance")
    if (
        provenance.get("purpose") != "developer-linux-release"
        or provenance.get("source_commit") != source_sha
        or provenance.get("github_repository") != repository
    ):
        fail("artifact provenance does not match requested repository/candidate")

    words = (root / "SHA256.txt").read_text(encoding="utf-8").split()
    if len(words) != 2 or not HEX64.fullmatch(words[0].lower()):
        fail("canonical release SHA256.txt is invalid")
    archive_name = safe_relative(words[1], "release archive checksum")
    if len(archive_name.parts) != 1:
        fail("release archive checksum must name one root file")
    archive = root / archive_name.name
    if not archive.is_file():
        fail("canonical release archive is missing")
    actual = digest(archive)
    if actual != words[0].lower() or actual != str(provenance.get("archive_sha256", "")).lower():
        fail("canonical release archive checksum mismatch")
    return archive, provenance


def snapshot_file(path: Path) -> tuple[bool, bytes, int, int, int]:
    if not path.exists():
        return False, b"", 0, -1, -1
    metadata = path.stat()
    return (
        True,
        path.read_bytes(),
        stat.S_IMODE(metadata.st_mode),
        metadata.st_uid,
        metadata.st_gid,
    )


def restore_snapshot(path: Path, snapshot: tuple[bool, bytes, int, int, int]) -> None:
    existed, content, mode, uid, gid = snapshot
    if not existed:
        path.unlink(missing_ok=True)
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=f".{path.name}.", delete=False) as handle:
        temporary = Path(handle.name)
        handle.write(content)
        handle.flush()
        os.fsync(handle.fileno())
    try:
        os.chown(temporary, uid, gid)
        os.chmod(temporary, mode)
        os.replace(temporary, path)
    finally:
        temporary.unlink(missing_ok=True)


def configure_components(release_root: Path, manifest: dict) -> None:
    binary = release_root / "developer"
    run(
        "runuser", "-u", "developer", "--",
        binary,
        "configure-components",
        "--config-dir", STATE,
        "--bundle", release_root / "components",
        "--manifest-sha256", manifest["component_manifest_sha256"],
        "--artifact-sha256", manifest["component_archive_sha256"],
    )


def provision_root_access(release_root: Path) -> dict:
    helper = release_root / "root_access.py"
    result = run(sys.executable, helper, "--state", STATE, capture=True)
    try:
        health = json.loads(result.stdout.strip())
    except ValueError as error:
        fail(f"Developer root bridge returned invalid JSON: {error}")
    if not isinstance(health, dict) or health.get("verified_uid") != 0:
        fail("Developer root bridge did not verify uid 0")
    return health


def probe_active_release(
    release_root: Path,
    manifest: dict,
    *,
    require_capabilities: bool = True,
) -> dict:
    if run("systemctl", "is-active", "--quiet", UNIT, check=False).returncode != 0:
        fail("Developer service is not active after release activation")
    result = run(
        "runuser", "-u", "developer", "--",
        release_root / "developer",
        "diagnose",
        "--config-dir", STATE,
        capture=True,
    )
    try:
        diagnostic = json.loads(result.stdout.strip())
    except ValueError as error:
        fail(f"Developer diagnose returned invalid JSON: {error}")
    local = diagnostic.get("local")
    if not isinstance(local, dict) or local.get("build_sha256") != manifest["binary_sha256"]:
        fail("live /version build identity does not match the activated candidate")

    slug = diagnostic.get("slug")
    listen = diagnostic.get("listen")
    if not isinstance(slug, str) or not isinstance(listen, str):
        fail("Developer diagnose did not return the expected machine identity")
    opener = build_opener(ProxyHandler({}))
    request = Request(f"http://{listen}/version", method="GET")
    with opener.open(request, timeout=10) as response:
        version = json.load(response)
    if (
        not isinstance(version, dict)
        or version.get("build_sha256") != manifest["binary_sha256"]
        or version.get("release_version") != manifest["version"]
    ):
        fail("live /version identity does not match the activated release")

    if require_capabilities:
        request = Request(f"http://{listen}/r/{slug}/capabilities", method="GET")
        with opener.open(request, timeout=10) as response:
            capabilities = json.load(response)
        if not isinstance(capabilities, dict):
            fail("local model capability surface returned an invalid payload")
    return {
        "slug": slug,
        "listen": listen,
        "build_sha256": version["build_sha256"],
        "release_version": version["release_version"],
        "capabilities_ready": require_capabilities,
    }


def run_online_surface(
    deployer_root: Path,
    surface_root: Path,
    release: dict,
    operation: str,
    version_id: str | None = None,
) -> dict:
    deployer = deployer_root / "deploy-online-surface.py"
    surface = surface_root / "online-surface"
    command = [
        "runuser",
        "-u",
        "developer",
        "--",
        sys.executable,
        deployer,
        "--operation",
        operation,
        "--state",
        STATE,
        "--surface",
        surface,
        "--expected-source",
        release["source_commit"],
    ]
    if version_id is not None:
        command.extend(["--version-id", version_id])
    result = run(*command, check=False, capture=True)
    if result.returncode != 0:
        detail = (result.stderr or "").strip()[-2000:]
        fail(
            f"hosted Worker/UI {operation} failed"
            + (f": {detail}" if detail else "")
        )
    try:
        online = json.loads(result.stdout.strip())
    except ValueError as error:
        fail(f"online-surface deployer returned invalid JSON: {error}")
    if (
        not isinstance(online, dict)
        or online.get("operation") != operation
        or online.get("source_commit") != release["source_commit"]
        or (operation != "rollback" and online.get("release_digest") != release["online_surface_digest"])
        or online.get("public_origin") is None
    ):
        fail("online-surface deployer returned mismatched release identity")
    if operation == "stage":
        if not isinstance(online.get("candidate_version_id"), str) or not isinstance(
            online.get("previous_version_id"), str
        ):
            fail("online-surface stage returned incomplete version identities")
    elif online.get("version_id") != version_id:
        fail("online-surface deployment returned the wrong version identity")
    return online


def rollback_after_acceptance(previous_sha: str, previous_worker_version_id: str) -> dict:
    current, current_release, _ = require_current_release()
    previous = RELEASES / previous_sha
    if previous == current:
        fail("rollback target is already active")
    previous_release, _ = verify_release_tree(
        previous, previous_sha, require_updater=False
    )

    hosted = run_online_surface(
        current,
        previous,
        previous_release,
        "rollback",
        previous_worker_version_id,
    )
    run("systemctl", "stop", UNIT, check=False)
    replace_pointer(previous)
    atomic_copy(previous / "developer@.service", UNIT_PATH, 0o644)
    sync_delivery_skill(previous)
    configure_components(previous, previous_release)
    run("systemctl", "daemon-reload")
    run("systemctl", "start", UNIT)
    live = probe_active_release(previous, previous_release, require_capabilities=False)
    return {
        "changed": True,
        "rolled_back_from_sha": current_release["source_commit"],
        "source_sha": previous_sha,
        "active_release": str(previous),
        "health": live,
        "online_surface": hosted,
    }


def remove_obsolete_housekeeping() -> None:
    # These exact legacy units point at a removed executable. Cleanup belongs to
    # the supported updater lifecycle, never another periodic sweeper.
    units = ["developer-runtime-housekeeping.timer", "developer-runtime-housekeeping.service"]
    paths = [Path("/etc/systemd/system") / unit for unit in units]
    if not any(path.exists() or path.is_symlink() for path in paths):
        return
    subprocess.run(["systemctl", "disable", "--now", *units], check=True)
    for path in paths:
        path.unlink(missing_ok=True)
    subprocess.run(["systemctl", "daemon-reload"], check=True)


def cleanup_orphan_stages() -> list[str]:
    if not RELEASES.exists():
        return []
    removed = []
    for path in sorted(RELEASES.iterdir(), key=lambda item: item.name):
        if path.is_symlink() or not path.name.startswith(".stage-") or not path.is_dir():
            continue
        shutil.rmtree(path)
        removed.append(path.name)
    return removed


def cleanup_stale_legacy_release_stages(
    now: float | None = None,
) -> tuple[list[str], list[str]]:
    if not LEGACY_RELEASE_STAGE_ROOT.exists():
        return [], []
    cutoff = (time.time() if now is None else now) - LEGACY_RELEASE_STAGE_MIN_AGE_SECONDS
    removed = []
    errors = []
    for path in sorted(LEGACY_RELEASE_STAGE_ROOT.iterdir(), key=lambda item: item.name):
        if not LEGACY_RELEASE_STAGE.fullmatch(path.name) or path.is_symlink():
            continue
        try:
            metadata = path.stat()
        except OSError as error:
            errors.append(f"{path.name}: {error}")
            continue
        if not stat.S_ISDIR(metadata.st_mode) or metadata.st_mtime > cutoff:
            continue
        try:
            shutil.rmtree(path)
            removed.append(path.name)
        except OSError as error:
            errors.append(f"{path.name}: {error}")
    return removed, errors


def stage_release_archive(
    archive: Path, destination: Path, source_sha: str
) -> tuple[dict, dict]:
    if destination.exists():
        return verify_release_tree(destination, source_sha)
    RELEASES.mkdir(parents=True, exist_ok=True)
    os.chmod(RELEASES, 0o755)
    with tempfile.TemporaryDirectory(dir=RELEASES, prefix=".stage-") as directory:
        unpacked = Path(directory) / "unpacked"
        unpacked.mkdir()
        safe_extract_tar(archive, unpacked)
        roots = [path for path in unpacked.iterdir() if path.is_dir()]
        if len(roots) != 1:
            fail("canonical release archive must contain exactly one package root")
        staged = roots[0]
        staged.chmod(0o755)
        manifest, components = verify_release_tree(staged, source_sha)
        staged.rename(destination)
        return manifest, components


def prune_releases(active: Path, previous: Path) -> tuple[list[str], list[str]]:
    keep = {active.name, previous.name}
    pruned = []
    errors = []
    for path in sorted(RELEASES.iterdir(), key=lambda item: item.name):
        if (
            path.name in keep
            or not HEX40.fullmatch(path.name)
            or path.is_symlink()
            or not path.is_dir()
        ):
            continue
        try:
            shutil.rmtree(path)
            pruned.append(path.name)
        except OSError as error:
            errors.append(f"{path.name}: {error}")
    return pruned, errors


def previous_release_candidate(active: Path) -> Path | None:
    candidates: list[tuple[tuple[int, int, int], Path]] = []
    for path in RELEASES.iterdir():
        if (
            path.name == active.name
            or not HEX40.fullmatch(path.name)
            or path.is_symlink()
            or not path.is_dir()
        ):
            continue
        try:
            release = read_json(path / "release.json", f"{path.name} release.json")
        except RuntimeError:
            continue
        if release.get("source_commit") != path.name:
            continue
        match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", str(release.get("version", "")))
        if not match:
            continue
        candidates.append((tuple(int(value) for value in match.groups()), path))
    return max(candidates, key=lambda item: item[0])[1] if candidates else None


def require_current_release() -> tuple[Path, dict, dict]:
    if not CURRENT.is_symlink():
        fail("release update requires an existing /opt/developer/current symlink")
    previous = CURRENT.resolve(strict=True)
    canonical_releases = RELEASES.resolve(strict=True)
    if previous != canonical_releases and canonical_releases not in previous.parents:
        fail("active Developer release is outside /opt/developer/releases")
    release, components = verify_release_tree(previous, previous.name, require_updater=False)
    return previous, release, components


def rollback(
    previous: Path,
    previous_release: dict,
    runtime_snapshot: tuple[bool, bytes, int, int, int],
    receipt_snapshot: tuple[bool, bytes, int, int, int],
) -> None:
    run("systemctl", "stop", UNIT, check=False)
    replace_pointer(previous)
    atomic_copy(previous / "developer@.service", UNIT_PATH, 0o644)
    sync_delivery_skill(previous)
    restore_snapshot(RUNTIME_CONFIG, runtime_snapshot)
    restore_snapshot(ACTIVE_COMPONENT_RECEIPT, receipt_snapshot)
    run("systemctl", "daemon-reload")
    run("systemctl", "start", UNIT)
    probe_active_release(previous, previous_release, require_capabilities=False)


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Activate one exact verified Developer GitHub Actions artifact."
    )
    parser.add_argument("--artifact-id")
    parser.add_argument("--artifact-transport", choices=("actions", "release-asset"), default="actions")
    parser.add_argument("--artifact-url")
    parser.add_argument("--artifact-digest")
    parser.add_argument("--source-sha")
    parser.add_argument("--repository")
    parser.add_argument("--development-only", action="store_true",
                        help="Activate the verified local release without deploying the public Worker")
    parser.add_argument("--rollback-to-sha")
    parser.add_argument("--rollback-worker-version-id")
    return parser.parse_args()


def main() -> None:
    arguments = parse_arguments()
    if os.geteuid() != 0:
        fail("release update requires root")
    if sys.platform != "linux" or os.uname().machine != "x86_64":
        fail("release update supports Linux x86_64 only")

    ROOT.mkdir(mode=0o755, exist_ok=True)
    lock_path = ROOT / ".install.lock"
    with lock_path.open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        legacy_stages_removed, legacy_stage_cleanup_errors = cleanup_stale_legacy_release_stages()
        for error in legacy_stage_cleanup_errors:
            print(f"Developer legacy staging cleanup warning: {error}", file=sys.stderr)

        if arguments.rollback_to_sha or arguments.rollback_worker_version_id:
            if arguments.development_only:
                fail("--development-only applies to artifact activation")
            previous_sha = str(arguments.rollback_to_sha or "").lower()
            previous_worker_version_id = str(arguments.rollback_worker_version_id or "")
            if not HEX40.fullmatch(previous_sha) or not previous_worker_version_id:
                fail("rollback requires --rollback-to-sha and --rollback-worker-version-id")
            result = rollback_after_acceptance(previous_sha, previous_worker_version_id)
            active = Path(result["active_release"])
            current_before = RELEASES / result["rolled_back_from_sha"]
            pruned_releases, prune_errors = prune_releases(active, current_before)
            result["pruned_releases"] = pruned_releases
            result["prune_errors"] = prune_errors
            result["legacy_stages_removed"] = legacy_stages_removed
            result["legacy_stage_cleanup_errors"] = legacy_stage_cleanup_errors
            for error in prune_errors:
                print(f"Developer release prune warning: {error}", file=sys.stderr)
            print(json.dumps(result, sort_keys=True))
            return

        required = {
            "--artifact-id": arguments.artifact_id,
            "--artifact-url": arguments.artifact_url,
            "--artifact-digest": arguments.artifact_digest,
            "--source-sha": arguments.source_sha,
            "--repository": arguments.repository,
        }
        missing = [name for name, value in required.items() if not value]
        if missing:
            fail("release update is missing required arguments: " + ", ".join(missing))
        if not re.fullmatch(r"[0-9]+", arguments.artifact_id):
            fail("artifact identity must be a numeric GitHub Actions artifact id")
        if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", arguments.repository):
            fail("repository must be exact owner/repository form")
        source_sha = arguments.source_sha.lower()
        if not HEX40.fullmatch(source_sha):
            fail("source SHA must be one full Git commit")
        artifact_digest = arguments.artifact_digest.lower()
        if not artifact_digest.startswith("sha256:") or not HEX64.fullmatch(artifact_digest[7:]):
            fail("artifact digest must be sha256:<64 lowercase-or-uppercase hex characters>")
        repository = artifact_identity(
            arguments.artifact_url, arguments.artifact_id, arguments.repository, arguments.artifact_transport
        )

        orphan_stages_removed = cleanup_orphan_stages()
        previous, previous_release, _ = require_current_release()
        if previous.name == source_sha:
            live = probe_active_release(previous, previous_release)
            if arguments.development_only:
                print(json.dumps({
                    "changed": False, "development_only": True, "source_sha": source_sha,
                    "active_release": str(previous), "health": live,
                    "legacy_stages_removed": legacy_stages_removed,
                    "legacy_stage_cleanup_errors": legacy_stage_cleanup_errors,
                }, sort_keys=True))
                return
            root_access = None
            helper = previous / "root_access.py"
            if helper.is_file():
                root_access = provision_root_access(previous)
            online_stage = run_online_surface(
                previous, previous, previous_release, "stage"
            )
            candidate_version_id = online_stage["candidate_version_id"]
            previous_version_id = online_stage["previous_version_id"]
            online = (
                run_online_surface(
                    previous,
                    previous,
                    previous_release,
                    "promote",
                    candidate_version_id,
                )
                if candidate_version_id != previous_version_id
                else {
                    "operation": "promote",
                    "changed": False,
                    "source_commit": previous_release["source_commit"],
                    "release_digest": previous_release["online_surface_digest"],
                    "public_origin": online_stage["public_origin"],
                    "version_id": candidate_version_id,
                }
            )
            prior = previous_release_candidate(previous)
            pruned_releases, prune_errors = (
                prune_releases(previous, prior) if prior is not None else ([], [])
            )
            for error in prune_errors:
                print(f"Developer release prune warning: {error}", file=sys.stderr)
            print(json.dumps({
                "changed": False,
                "source_sha": source_sha,
                "previous_sha": source_sha,
                "artifact_id": arguments.artifact_id,
                "artifact_transport": arguments.artifact_transport,
                "artifact_digest": artifact_digest,
                "repository": repository,
                "orphan_stages_removed": orphan_stages_removed,
                "legacy_stages_removed": legacy_stages_removed,
                "legacy_stage_cleanup_errors": legacy_stage_cleanup_errors,
                "root_access": root_access,
                "health": live,
                "online_stage": online_stage,
                "online_surface": online,
                "rollback_worker_version_id": previous_version_id,
                "pruned_releases": pruned_releases,
                "prune_errors": prune_errors,
            }, sort_keys=True))
            return

        remove_obsolete_housekeeping()
        runtime_snapshot = snapshot_file(RUNTIME_CONFIG)
        receipt_snapshot = snapshot_file(ACTIVE_COMPONENT_RECEIPT)

        with tempfile.TemporaryDirectory(prefix="developer-release-update-") as directory:
            work = Path(directory)
            archive_zip = work / "canonical-artifact.zip"
            download_artifact(arguments.artifact_url, archive_zip)
            if digest(archive_zip) != artifact_digest[7:]:
                fail("downloaded canonical artifact digest does not match the supplied identity")

            extracted = work / "artifact"
            extracted.mkdir()
            safe_extract_zip(archive_zip, extracted)
            outer = artifact_root(extracted)
            release_archive, outer_provenance = verify_outer_artifact(
                outer, source_sha, repository
            )

            destination = RELEASES / source_sha
            candidate_release, _ = stage_release_archive(
                release_archive, destination, source_sha
            )
        ensure_node_runtime_dependency()
        root_access = provision_root_access(destination)

        online_stage = None
        previous_version_id = None
        if not arguments.development_only:
            online_stage = run_online_surface(
                destination, destination, candidate_release, "stage"
            )
            previous_version_id = online_stage["previous_version_id"]

        try:
            # Rollback safety requires the exact previous release to be alive. Use the
            # stable /version identity here so a capability-schema migration can repair
            # a baseline whose richer capability surface is the thing being upgraded.
            probe_active_release(previous, previous_release, require_capabilities=False)

            run("systemctl", "stop", UNIT)
            atomic_copy(destination / "developer@.service", UNIT_PATH, 0o644)
            replace_pointer(destination)
            sync_delivery_skill(destination)
            configure_components(destination, candidate_release)
            run("systemctl", "daemon-reload")
            run("systemctl", "start", UNIT)
            live = probe_active_release(destination, candidate_release)

            atomic_copy(destination / "update-release.py", STABLE_UPDATER, 0o755)
            atomic_copy(destination / "root_access.py", STABLE_ROOT_ACCESS, 0o755)
        except Exception as activation_error:
            try:
                rollback(previous, previous_release, runtime_snapshot, receipt_snapshot)
            except Exception as rollback_error:
                raise RuntimeError(
                    f"candidate activation failed ({activation_error}); rollback also failed ({rollback_error})"
                ) from activation_error
            raise RuntimeError(
                f"candidate activation failed and the previous release was restored: {activation_error}"
            ) from activation_error

        online = None
        try:
            if online_stage is not None:
                online = run_online_surface(
                    destination,
                    destination,
                    candidate_release,
                    "promote",
                    online_stage["candidate_version_id"],
                )
        except Exception as online_error:
            hosted_rollback_error = None
            local_rollback_error = None
            try:
                run_online_surface(
                    destination,
                    previous,
                    previous_release,
                    "rollback",
                    previous_version_id,
                )
            except Exception as error:
                hosted_rollback_error = error
            try:
                rollback(previous, previous_release, runtime_snapshot, receipt_snapshot)
            except Exception as error:
                local_rollback_error = error
            if hosted_rollback_error or local_rollback_error:
                raise RuntimeError(
                    "hosted promotion failed and rollback was incomplete: "
                    f"promotion={online_error}; hosted_rollback={hosted_rollback_error}; "
                    f"local_rollback={local_rollback_error}"
                ) from online_error
            raise RuntimeError(
                f"hosted promotion failed and both previous Worker/UI and Runner were restored: {online_error}"
            ) from online_error

        pruned_releases, prune_errors = prune_releases(destination, previous)
        for error in prune_errors:
            print(f"Developer release prune warning: {error}", file=sys.stderr)

        print(json.dumps({
            "changed": True,
            "development_only": arguments.development_only,
            "source_sha": source_sha,
            "previous_sha": previous.name,
            "artifact_id": arguments.artifact_id,
            "artifact_transport": arguments.artifact_transport,
            "artifact_digest": artifact_digest,
            "repository": repository,
            "artifact_build_run_id": outer_provenance.get("github_workflow_run_id"),
            "orphan_stages_removed": orphan_stages_removed,
            "legacy_stages_removed": legacy_stages_removed,
            "legacy_stage_cleanup_errors": legacy_stage_cleanup_errors,
            "pruned_releases": pruned_releases,
            "prune_errors": prune_errors,
            "active_release": str(destination),
            "health": live,
            "root_access": root_access,
            "online_stage": online_stage,
            "online_surface": online,
            "rollback_worker_version_id": previous_version_id,
        }, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"Developer release update failed: {error}", file=sys.stderr)
        raise SystemExit(1)
