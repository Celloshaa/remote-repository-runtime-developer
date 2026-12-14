"""Assemble the canonical Linux release package from one verified source SHA."""
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import struct
import tarfile


def digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def read_pins(path: Path) -> dict[str, str]:
    pins: dict[str, str] = {}
    section = ""
    for line in path.read_text(encoding="utf-8").splitlines():
        if match := re.fullmatch(r"\[([^\]]+)\]", line.strip()):
            section = match[1]
        elif match := re.fullmatch(r'([a-z0-9_]+)\s*=\s*"([^"]+)"', line.strip()):
            pins[f"{section}.{match[1]}"] = match[2]
    return pins


def contract_digest(path: Path) -> str:
    data = json.loads(path.read_text(encoding="utf-8"))
    canonical = json.dumps(
        data, sort_keys=True, separators=(",", ":"), ensure_ascii=False
    ).encode("utf-8")
    return hashlib.sha256(canonical).hexdigest()


def edge_compatibility_date(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    match = re.search(r'"compatibility_date"\s*:\s*"(\d{4}-\d{2}-\d{2})"', text)
    if not match:
        raise RuntimeError("edge/wrangler.jsonc has no valid compatibility_date")
    return match.group(1)


def online_surface_digest(
    worker: bytes, edge_json: bytes, assets: list[tuple[str, bytes]]
) -> str:
    value = hashlib.sha256()
    value.update(struct.pack("<Q", len(worker)))
    value.update(worker)
    value.update(struct.pack("<Q", len(edge_json)))
    value.update(edge_json)
    for path, raw in sorted(assets, key=lambda item: item[0]):
        encoded_path = path.encode("utf-8")
        value.update(struct.pack("<Q", len(encoded_path)))
        value.update(encoded_path)
        value.update(struct.pack("<Q", len(raw)))
        value.update(raw)
    return value.hexdigest()


def build_online_surface(root: Path, package_root: Path, source_commit: str) -> dict:
    ui = root / "ui" / "dist"
    worker_file = root / "edge" / "dist" / "worker.js"
    if not ui.is_dir() or not any(path.is_file() for path in ui.rglob("*")):
        raise RuntimeError("ui/dist is missing or empty after canonical UI build")
    for path in ui.rglob("*"):
        if path.is_symlink():
            raise RuntimeError(f"online UI contains a symlink: {path}")
    if not worker_file.is_file():
        raise RuntimeError("edge/dist/worker.js is missing after canonical Worker build")

    contract = contract_digest(root / "CONTRACT.json")
    worker = worker_file.read_bytes() + (
        f"\nvoid {json.dumps(contract)};\n".encode("utf-8")
    )
    compatibility_date = edge_compatibility_date(root / "edge" / "wrangler.jsonc")
    edge_bytes = (
        json.dumps(
            {"compatibility_date": compatibility_date},
            indent=2,
            sort_keys=True,
        )
        + "\n"
    ).encode("utf-8")

    surface = package_root / "online-surface"
    assets_root = surface / "assets"
    assets_root.mkdir(parents=True)
    shutil.copytree(ui, assets_root, dirs_exist_ok=True)
    (surface / "worker.mjs").write_bytes(worker)
    (surface / "edge.json").write_bytes(edge_bytes)

    assets: list[tuple[str, bytes]] = []
    files: dict[str, str] = {
        "worker.mjs": hashlib.sha256(worker).hexdigest(),
        "edge.json": hashlib.sha256(edge_bytes).hexdigest(),
    }
    for path in sorted(assets_root.rglob("*")):
        if path.is_symlink():
            raise RuntimeError(f"online UI contains a symlink: {path}")
        if not path.is_file():
            continue
        relative = path.relative_to(surface).as_posix()
        raw = path.read_bytes()
        files[relative] = hashlib.sha256(raw).hexdigest()
        assets.append(("/" + path.relative_to(assets_root).as_posix(), raw))
    if not assets:
        raise RuntimeError("online UI contains no assets")

    surface_digest = online_surface_digest(worker, edge_bytes, assets)
    manifest = {
        "schema": 1,
        "purpose": "developer-online-surface",
        "source_commit": source_commit,
        "compatibility_date": compatibility_date,
        "online_surface_digest": surface_digest,
        "asset_count": len(assets),
        "files": files,
    }
    (surface / "manifest.json").write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    return manifest


def require_hex_sha(value: str, label: str) -> None:
    if len(value) != 40 or any(ch not in "0123456789abcdef" for ch in value.lower()):
        raise RuntimeError(f"{label} is not a full Git commit")


def safe_extract(archive_path: Path, destination: Path) -> None:
    destination_resolved = destination.resolve()
    with tarfile.open(archive_path, "r:gz") as archive:
        for member in archive.getmembers():
            target = (destination / member.name).resolve()
            if destination_resolved not in target.parents and target != destination_resolved:
                raise RuntimeError("Component archive contains an unsafe path")
            if member.issym():
                link = Path(member.linkname)
                if link.is_absolute():
                    raise RuntimeError("Component archive contains an absolute symlink")
                link_target = (target.parent / link).resolve()
                if (
                    destination_resolved not in link_target.parents
                    and link_target != destination_resolved
                ):
                    raise RuntimeError("Component archive symlink escapes its package")
            if member.islnk():
                link_target = (destination / member.linkname).resolve()
                if (
                    destination_resolved not in link_target.parents
                    and link_target != destination_resolved
                ):
                    raise RuntimeError("Component archive hardlink escapes its package")
        archive.extractall(destination)


def main() -> None:
    if sys.platform != "linux" or platform.machine() != "x86_64":
        raise RuntimeError("Linux release assembly requires Linux x86_64")
    if os.environ.get("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Canonical Linux release assembly runs only on GitHub Actions")

    root = Path(__file__).resolve().parents[3]
    pins = read_pins(root / "release.toml")
    source_commit = os.environ.get("DEVELOPER_SOURCE_SHA", os.environ.get("GITHUB_SHA", "")).lower()
    require_hex_sha(source_commit, "DEVELOPER_SOURCE_SHA")
    target = pins["linux.release_target"]
    version = pins["release.version"]
    package_version = pins["release.package_version"]

    binary = root / "target" / target / "release" / "repository-runner"
    if not binary.is_file():
        raise RuntimeError(f"Release Runner is missing: {binary}")

    component_dir = root / "component-artifact"
    component_archive = component_dir / "developer-linux-components-x86_64.tar.gz"
    component_manifest = component_dir / "linux-components.json"
    component_checksum = component_dir / "SHA256.txt"
    component_source = component_dir / "source-commit.txt"
    for path in [component_archive, component_manifest, component_checksum, component_source]:
        if not path.is_file():
            raise RuntimeError(f"Verified component artifact is incomplete: {path.name}")

    if component_source.read_text(encoding="utf-8").strip() != source_commit:
        raise RuntimeError("Component artifact source SHA does not match package source SHA")
    expected_component_sha = component_checksum.read_text(encoding="utf-8").split()[0].lower()
    actual_component_sha = digest(component_archive)
    if expected_component_sha != actual_component_sha:
        raise RuntimeError("Component artifact checksum mismatch")

    manifest = json.loads(component_manifest.read_text(encoding="utf-8"))
    if manifest.get("source_commit") != source_commit or manifest.get("purpose") != "linux-components":
        raise RuntimeError("Component manifest provenance mismatch")

    work = root / "linux-release-work"
    if work.exists():
        shutil.rmtree(work)
    package_root = work / f"developer-{version}-linux-x86_64"
    components_root = package_root / "components"
    components_root.mkdir(parents=True)
    safe_extract(component_archive, components_root)

    extracted_manifest = components_root / "linux-components.json"
    if digest(extracted_manifest) != digest(component_manifest):
        raise RuntimeError("Extracted component manifest differs from verified artifact")

    shutil.copy2(binary, package_root / "developer")
    os.chmod(package_root / "developer", 0o755)
    service = root / "desktop" / "packaging" / "linux" / "developer@.service"
    shutil.copy2(service, package_root / "developer@.service")
    installer = service.with_name("install.sh")
    subprocess.run(["sh", "-n", str(installer)], check=True)
    shutil.copy2(installer, package_root / "install.sh")
    os.chmod(package_root / "install.sh", 0o755)
    updater = service.with_name("update-release.py")
    compile(updater.read_text(encoding="utf-8"), str(updater), "exec")
    shutil.copy2(updater, package_root / "update-release.py")
    os.chmod(package_root / "update-release.py", 0o755)
    root_access = service.with_name("root_access.py")
    compile(root_access.read_text(encoding="utf-8"), str(root_access), "exec")
    shutil.copy2(root_access, package_root / "root_access.py")
    os.chmod(package_root / "root_access.py", 0o755)

    online_deployer = service.with_name("deploy-online-surface.py")
    compile(
        online_deployer.read_text(encoding="utf-8"),
        str(online_deployer),
        "exec",
    )
    shutil.copy2(online_deployer, package_root / "deploy-online-surface.py")
    os.chmod(package_root / "deploy-online-surface.py", 0o755)
    online_surface = build_online_surface(root, package_root, source_commit)
    skill_name = "efficient-continuous-delivery"
    shutil.copytree(root / "skills" / skill_name, package_root / "skills" / skill_name)

    ldd = subprocess.run(
        ["ldd", str(package_root / "developer")],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    (package_root / "linked-libraries.txt").write_text(ldd, encoding="utf-8")

    provenance = {
        "schema": 1,
        "purpose": "developer-linux-release",
        "version": version,
        "package_version": package_version,
        "source_commit": source_commit,
        "target": target,
        "binary_sha256": digest(package_root / "developer"),
        "service_sha256": digest(package_root / "developer@.service"),
        "installer_sha256": digest(package_root / "install.sh"),
        "updater_sha256": digest(package_root / "update-release.py"),
        "root_access_sha256": digest(package_root / "root_access.py"),
        "online_deployer_sha256": digest(package_root / "deploy-online-surface.py"),
        "online_surface_manifest_sha256": digest(package_root / "online-surface" / "manifest.json"),
        "online_surface_digest": online_surface["online_surface_digest"],
        "online_surface_asset_count": online_surface["asset_count"],
        "component_archive_sha256": actual_component_sha,
        "component_manifest_sha256": digest(extracted_manifest),
        "component_bundle": "components",
        "component_manifest": "components/linux-components.json",
        "native_verification_run_id": os.environ.get("DEVELOPER_NATIVE_RUN_ID"),
        "verification_evidence_run_ids": [
            value
            for value in os.environ.get("DEVELOPER_VERIFICATION_EVIDENCE_RUN_IDS", "").split(",")
            if value
        ],
        "verification_evidence": json.loads(
            os.environ.get("DEVELOPER_VERIFICATION_EVIDENCE_JSON", "[]")
        ),
        "component_preparation_run_id": os.environ.get("DEVELOPER_COMPONENT_RUN_ID"),
        "github_repository": os.environ.get("GITHUB_REPOSITORY"),
        "github_workflow_run_id": os.environ.get("GITHUB_RUN_ID"),
    }
    (package_root / "release.json").write_text(
        json.dumps(provenance, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    (package_root / "source-commit.txt").write_text(source_commit + "\n", encoding="utf-8")

    output = root / "linux-release-artifact"
    if output.exists():
        shutil.rmtree(output)
    output.mkdir()
    archive_path = output / f"developer-{version}-linux-x86_64.tar.gz"
    epoch = int(os.environ.get("SOURCE_DATE_EPOCH", "0"))
    subprocess.run(
        [
            "tar",
            "--sort=name",
            f"--mtime=@{epoch}",
            "--owner=0",
            "--group=0",
            "--numeric-owner",
            "-czf",
            str(archive_path),
            "-C",
            str(work),
            package_root.name,
        ],
        check=True,
    )
    archive_sha = digest(archive_path)
    (output / "SHA256.txt").write_text(
        f"{archive_sha}  {archive_path.name}\n", encoding="utf-8"
    )
    final_provenance = dict(provenance)
    final_provenance["archive_sha256"] = archive_sha
    (output / "provenance.json").write_text(
        json.dumps(final_provenance, indent=2, sort_keys=True) + "\n",
        encoding="utf-8",
    )
    (output / "source-commit.txt").write_text(source_commit + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
