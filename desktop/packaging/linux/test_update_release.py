#!/usr/bin/env python3
"""Focused regressions for the Linux release updater."""

from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import stat
import tarfile
import tempfile
import unittest
from unittest import mock


HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "developer_update_release", HERE / "update-release.py"
)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("cannot load Linux updater module")
UPDATER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(UPDATER)


class SnapshotTests(unittest.TestCase):
    def test_restore_preserves_original_owner_mode_and_content(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "runtime.json"
            path.write_bytes(b'{"state":"before"}\n')
            os.chmod(path, 0o600)
            snapshot = UPDATER.snapshot_file(path)
            path.write_bytes(b'{"state":"after"}\n')
            os.chmod(path, 0o644)

            with mock.patch.object(UPDATER.os, "chown") as chown:
                UPDATER.restore_snapshot(path, snapshot)

            self.assertEqual(path.read_bytes(), b'{"state":"before"}\n')
            self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
            self.assertEqual(chown.call_count, 1)
            self.assertEqual(chown.call_args.args[1:], snapshot[3:5])


class StagingTests(unittest.TestCase):
    def test_release_archive_is_extracted_directly_into_release_stage(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            releases = root / "releases"
            releases.mkdir()
            package = root / "developer-test"
            package.mkdir()
            (package / "sentinel.txt").write_text("candidate\n", encoding="utf-8")
            archive = root / "candidate.tar.gz"
            with tarfile.open(archive, "w:gz") as bundle:
                bundle.add(package, arcname=package.name)

            destination = releases / ("a" * 40)
            with (
                mock.patch.object(UPDATER, "RELEASES", releases),
                mock.patch.object(
                    UPDATER,
                    "verify_release_tree",
                    return_value=({"version": "test"}, {"schema": 1}),
                ),
                mock.patch.object(
                    UPDATER.shutil,
                    "copytree",
                    side_effect=AssertionError("release tree must not be copied twice"),
                ),
            ):
                release, manifest = UPDATER.stage_release_archive(
                    archive, destination, "a" * 40
                )

            self.assertEqual(release["version"], "test")
            self.assertEqual(manifest["schema"], 1)
            self.assertEqual(
                (destination / "sentinel.txt").read_text(encoding="utf-8"),
                "candidate\n",
            )
            self.assertFalse(any(releases.glob(".stage-*")))


class CleanupTests(unittest.TestCase):
    def test_cleanup_and_prune_keep_only_active_previous_and_nonrelease_paths(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            releases = Path(directory)
            active = releases / ("a" * 40)
            previous = releases / ("b" * 40)
            old = releases / ("c" * 40)
            for path in (active, previous, old):
                path.mkdir()
                (path / "marker").write_text(path.name, encoding="utf-8")
            nonrelease = releases / "manual-notes"
            nonrelease.mkdir()
            orphan = releases / ".stage-orphan"
            orphan.mkdir()
            symlink = releases / ("d" * 40)
            symlink.symlink_to(nonrelease, target_is_directory=True)

            with mock.patch.object(UPDATER, "RELEASES", releases):
                removed_stages = UPDATER.cleanup_orphan_stages()
                pruned, errors = UPDATER.prune_releases(active, previous)

            self.assertEqual(removed_stages, [".stage-orphan"])
            self.assertEqual(pruned, ["c" * 40])
            self.assertEqual(errors, [])
            self.assertTrue(active.is_dir())
            self.assertTrue(previous.is_dir())
            self.assertTrue(nonrelease.is_dir())
            self.assertTrue(symlink.is_symlink())


if __name__ == "__main__":
    unittest.main()
