#!/usr/bin/env python3
"""Provision Developer's localhost-only root SSH bridge."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import pwd
import shutil
import subprocess
import sys
import tempfile


MARKER = "developer-local-root"
ROOT_SSH = Path("/root/.ssh")
AUTHORIZED_KEYS = ROOT_SSH / "authorized_keys"
HOST_PUBLIC_KEY = Path("/etc/ssh/ssh_host_ed25519_key.pub")


def fail(message: str) -> None:
    raise RuntimeError(message)


def run(*args: object, capture: bool = False) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(arg) for arg in args],
        check=True,
        text=True,
        capture_output=capture,
    )


def atomic_write(path: Path, content: bytes, mode: int, uid: int, gid: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(
        dir=path.parent, prefix=f".{path.name}.", delete=False
    ) as handle:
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


def public_key(private_key: Path) -> str:
    result = run("ssh-keygen", "-y", "-f", private_key, capture=True)
    value = result.stdout.strip()
    if not value.startswith("ssh-ed25519 "):
        fail("Developer root bridge key is not Ed25519")
    return value


def provision(state: Path) -> dict:
    if os.geteuid() != 0:
        fail("Developer root bridge provisioning requires root")
    for command in ("runuser", "ssh", "ssh-keygen"):
        if shutil.which(command) is None:
            fail(f"Developer root bridge requires {command}")
    if not HOST_PUBLIC_KEY.is_file():
        fail("Developer root bridge requires the local OpenSSH Ed25519 host key")

    account = pwd.getpwnam("developer")
    key_dir = state / "root-ssh"
    if key_dir.is_symlink():
        fail("Developer root bridge directory may not be a symlink")
    key_dir.mkdir(parents=True, exist_ok=True)
    os.chown(key_dir, account.pw_uid, account.pw_gid)
    os.chmod(key_dir, 0o700)

    private_key = key_dir / "id_ed25519"
    public_key_path = key_dir / "id_ed25519.pub"
    known_hosts = key_dir / "known_hosts"
    for path in (private_key, public_key_path, known_hosts):
        if path.is_symlink():
            fail(f"Developer root bridge path may not be a symlink: {path}")

    if not private_key.exists():
        run(
            "runuser",
            "-u",
            "developer",
            "--",
            "ssh-keygen",
            "-q",
            "-t",
            "ed25519",
            "-N",
            "",
            "-C",
            MARKER,
            "-f",
            private_key,
        )
    os.chown(private_key, account.pw_uid, account.pw_gid)
    os.chmod(private_key, 0o600)

    key = public_key(private_key)
    atomic_write(
        public_key_path,
        f"{key} {MARKER}\n".encode(),
        0o600,
        account.pw_uid,
        account.pw_gid,
    )

    host_parts = HOST_PUBLIC_KEY.read_text(encoding="utf-8").split()
    if len(host_parts) < 2 or host_parts[0] != "ssh-ed25519":
        fail("Local OpenSSH Ed25519 host public key is invalid")
    atomic_write(
        known_hosts,
        f"127.0.0.1 {host_parts[0]} {host_parts[1]}\n".encode(),
        0o600,
        account.pw_uid,
        account.pw_gid,
    )

    if ROOT_SSH.is_symlink() or AUTHORIZED_KEYS.is_symlink():
        fail("Root SSH authorization paths may not be symlinks")
    ROOT_SSH.mkdir(parents=True, exist_ok=True)
    os.chown(ROOT_SSH, 0, 0)
    os.chmod(ROOT_SSH, 0o700)
    existing = (
        AUTHORIZED_KEYS.read_text(encoding="utf-8").splitlines()
        if AUTHORIZED_KEYS.exists()
        else []
    )
    retained = [line for line in existing if not line.rstrip().endswith(f" {MARKER}")]
    retained.append(f'from="127.0.0.1",restrict {key} {MARKER}')
    atomic_write(
        AUTHORIZED_KEYS,
        ("\n".join(retained) + "\n").encode(),
        0o600,
        0,
        0,
    )

    result = run(
        "runuser",
        "-u",
        "developer",
        "--",
        "ssh",
        "-F",
        "/dev/null",
        "-i",
        private_key,
        "-o",
        "BatchMode=yes",
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        f"UserKnownHostsFile={known_hosts}",
        "-o",
        "GlobalKnownHostsFile=/dev/null",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "PasswordAuthentication=no",
        "-o",
        "KbdInteractiveAuthentication=no",
        "-o",
        "PreferredAuthentications=publickey",
        "-o",
        "ConnectTimeout=5",
        "root@127.0.0.1",
        "id",
        "-u",
        capture=True,
    )
    if result.stdout.strip() != "0":
        fail("Developer localhost root SSH bridge did not return uid 0")
    return {
        "host": "127.0.0.1",
        "private_key": str(private_key),
        "known_hosts": str(known_hosts),
        "authorized_key_restriction": 'from="127.0.0.1",restrict',
        "verified_uid": 0,
    }


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Provision Developer localhost-only root SSH access."
    )
    parser.add_argument("--state", type=Path, required=True)
    arguments = parser.parse_args()
    print(json.dumps(provision(arguments.state), sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"Developer root bridge provisioning failed: {error}", file=sys.stderr)
        raise SystemExit(1)
