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
        "component_archive_sha256": actual_component_sha,
        "component_manifest_sha256": digest(extracted_manifest),
        "component_bundle": "components",
        "component_manifest": "components/linux-components.json",
        "native_verification_run_id": os.environ.get("DEVELOPER_NATIVE_RUN_ID"),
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
