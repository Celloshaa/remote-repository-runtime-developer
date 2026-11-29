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


    def test_previous_release_candidate_uses_highest_valid_version(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            releases = Path(directory)
            active = releases / ("a" * 40)
            previous = releases / ("b" * 40)
            older = releases / ("c" * 40)
            invalid = releases / ("d" * 40)
            for path, version in (
                (active, "2.4.19"),
                (previous, "2.4.18"),
                (older, "2.4.15"),
                (invalid, "9.9.9"),
            ):
                path.mkdir()
                source_commit = path.name if path != invalid else "e" * 40
                (path / "release.json").write_text(
                    __import__("json").dumps(
                        {"version": version, "source_commit": source_commit}
                    ),
                    encoding="utf-8",
                )

            with mock.patch.object(UPDATER, "RELEASES", releases):
                selected = UPDATER.previous_release_candidate(active)

            self.assertEqual(selected, previous)



class OnlineSurfaceTests(unittest.TestCase):
    def test_online_surface_inventory_is_exact(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            package = Path(directory)
            surface = package / "online-surface"
            assets = surface / "assets"
            assets.mkdir(parents=True)
            (surface / "worker.mjs").write_text("export default {};\n", encoding="utf-8")
            (surface / "edge.json").write_text(
                '{"compatibility_date":"2026-08-13"}\n', encoding="utf-8"
            )
            (assets / "index.html").write_text("<html/>\n", encoding="utf-8")
            files = {
                relative: UPDATER.digest(surface / relative)
                for relative in ["worker.mjs", "edge.json", "assets/index.html"]
            }
            manifest = {
                "schema": 1,
                "purpose": "developer-online-surface",
                "source_commit": "a" * 40,
                "online_surface_digest": "b" * 64,
                "files": files,
            }
            (surface / "manifest.json").write_text(
                __import__("json").dumps(manifest), encoding="utf-8"
            )
            release = {"online_surface_digest": "b" * 64}

            verified = UPDATER.verify_online_surface(package, release, "a" * 40)
            self.assertEqual(verified["source_commit"], "a" * 40)

            (assets / "untracked.txt").write_text("unexpected", encoding="utf-8")
            with self.assertRaisesRegex(RuntimeError, "inventory"):
                UPDATER.verify_online_surface(package, release, "a" * 40)

    def test_reconcile_requires_exact_release_identity(self) -> None:
        release = {
            "source_commit": "a" * 40,
            "online_surface_digest": "b" * 64,
        }
        response = mock.Mock(
            returncode=0,
            stdout=__import__("json").dumps(
                {
                    "changed": True,
                    "source_commit": "a" * 40,
                    "release_digest": "b" * 64,
                    "public_origin": "https://developer.7x0.ir",
                }
            ),
            stderr="",
        )
        with mock.patch.object(UPDATER, "run", return_value=response):
            online = UPDATER.reconcile_online_surface(Path("/release"), release)
        self.assertTrue(online["changed"])

        response.stdout = __import__("json").dumps(
            {
                "changed": False,
                "source_commit": "c" * 40,
                "release_digest": "b" * 64,
                "public_origin": "https://developer.7x0.ir",
            }
        )
        with mock.patch.object(UPDATER, "run", return_value=response):
            with self.assertRaisesRegex(RuntimeError, "mismatched release identity"):
                UPDATER.reconcile_online_surface(Path("/release"), release)

if __name__ == "__main__":
    unittest.main()
