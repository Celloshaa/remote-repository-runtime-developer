#!/usr/bin/env python3
"""Focused regressions for the Linux release updater."""

from __future__ import annotations

import importlib.util
import io
import json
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


class BrowserDisplayTests(unittest.TestCase):
    def test_obsolete_housekeeping_removal_targets_only_exact_legacy_units(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            units = [root / "developer-runtime-housekeeping.timer", root / "developer-runtime-housekeeping.service"]
            for path in units:
                path.write_text("obsolete")
            real_path = Path
            def mapped(value):
                return root if value == "/etc/systemd/system" else real_path(value)
            with mock.patch.object(UPDATER, "Path", side_effect=mapped), mock.patch.object(UPDATER.subprocess, "run") as run:
                UPDATER.remove_obsolete_housekeeping()
                self.assertTrue(all(not path.exists() for path in units))
                self.assertEqual(run.call_args_list[0].args[0], ["systemctl", "disable", "--now", *[path.name for path in units]])
                self.assertEqual(run.call_args_list[1].args[0], ["systemctl", "daemon-reload"])
                run.reset_mock()
                UPDATER.remove_obsolete_housekeeping()
                run.assert_not_called()

    def test_release_asset_transport_has_explicit_repository_and_asset_identity(self):
        url = "https://api.github.com/repos/owner/repo/releases/assets/7"
        self.assertEqual(UPDATER.artifact_identity(url, "7", "owner/repo", "release-asset"), "owner/repo")
        for candidate in [url.replace("/7", "/8"), url.replace("owner/repo", "other/repo"), url.replace("api.github.com", "elsewhere.test"), url + "?download=1"]:
            with self.assertRaises(RuntimeError):
                UPDATER.artifact_identity(candidate, "7", "owner/repo", "release-asset")
        with self.assertRaises(RuntimeError):
            UPDATER.artifact_identity(url, "7", "owner/repo")

    def test_existing_node_atomic_runtime_requires_no_install(self) -> None:
        with mock.patch.object(UPDATER.ctypes, "CDLL", return_value=object()), mock.patch.object(UPDATER, "run") as run:
            UPDATER.ensure_node_runtime_dependency()
            run.assert_not_called()

    def test_missing_node_atomic_runtime_installs_libatomic1(self) -> None:
        with (
            mock.patch.object(UPDATER.ctypes, "CDLL", side_effect=[OSError("missing"), object()]),
            mock.patch.object(UPDATER.shutil, "which", return_value="/usr/bin/apt-get"),
            mock.patch.object(UPDATER, "run") as run,
        ):
            UPDATER.ensure_node_runtime_dependency()
        self.assertEqual(
            run.call_args_list,
            [
                mock.call("apt-get", "update"),
                mock.call("apt-get", "install", "-y", "--no-install-recommends", "libatomic1"),
            ],
        )

    def test_missing_package_manager_fails_before_activation(self) -> None:
        with mock.patch.object(UPDATER.ctypes, "CDLL", side_effect=OSError("missing")), mock.patch.object(UPDATER.shutil, "which", return_value=None):
            with self.assertRaisesRegex(RuntimeError, "Install libatomic1"):
                UPDATER.ensure_node_runtime_dependency()


class ActiveReleaseProbeTests(unittest.TestCase):
    BUILD = "a" * 64
    MANIFEST = {"binary_sha256": BUILD, "version": "2.5.29"}
    DIAGNOSTIC = {
        "local": {"build_sha256": BUILD},
        "slug": "developer",
        "listen": "127.0.0.1:8765",
    }

    def run_results(self):
        return [
            mock.Mock(returncode=0, stdout=""),
            mock.Mock(returncode=0, stdout=json.dumps(self.DIAGNOSTIC)),
        ]

    @staticmethod
    def response(value):
        return io.BytesIO(json.dumps(value).encode("utf-8"))

    def test_baseline_probe_uses_version_identity_without_capabilities(self) -> None:
        opener = mock.Mock()
        opener.open.return_value = self.response({
            "build_sha256": self.BUILD,
            "release_version": "2.5.29",
        })
        with (
            mock.patch.object(UPDATER, "run", side_effect=self.run_results()),
            mock.patch.object(UPDATER, "build_opener", return_value=opener),
        ):
            health = UPDATER.probe_active_release(
                Path("/release"), self.MANIFEST, require_capabilities=False
            )

        self.assertFalse(health["capabilities_ready"])
        self.assertEqual(health["release_version"], "2.5.29")
        self.assertEqual(opener.open.call_count, 1)
        request = opener.open.call_args.args[0]
        self.assertEqual(request.full_url, "http://127.0.0.1:8765/version")

    def test_candidate_probe_requires_capabilities_after_version_identity(self) -> None:
        opener = mock.Mock()
        opener.open.side_effect = [
            self.response({
                "build_sha256": self.BUILD,
                "release_version": "2.5.29",
            }),
            self.response({}),
        ]
        with (
            mock.patch.object(UPDATER, "run", side_effect=self.run_results()),
            mock.patch.object(UPDATER, "build_opener", return_value=opener),
        ):
            health = UPDATER.probe_active_release(Path("/release"), self.MANIFEST)

        self.assertTrue(health["capabilities_ready"])
        self.assertEqual(
            [call.args[0].full_url for call in opener.open.call_args_list],
            [
                "http://127.0.0.1:8765/version",
                "http://127.0.0.1:8765/r/developer/capabilities",
            ],
        )

    def test_probe_rejects_mismatched_version_identity(self) -> None:
        opener = mock.Mock()
        opener.open.return_value = self.response({
            "build_sha256": self.BUILD,
            "release_version": "2.5.28",
        })
        with (
            mock.patch.object(UPDATER, "run", side_effect=self.run_results()),
            mock.patch.object(UPDATER, "build_opener", return_value=opener),
            self.assertRaisesRegex(RuntimeError, "live /version identity does not match"),
        ):
            UPDATER.probe_active_release(
                Path("/release"), self.MANIFEST, require_capabilities=False
            )


class DevelopmentActivationTests(unittest.TestCase):
    def test_existing_development_release_never_contacts_the_public_worker(self):
        source = "a" * 40
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            release = root / "releases" / source
            with (
                mock.patch.object(UPDATER, "ROOT", root),
                mock.patch.object(UPDATER.os, "geteuid", return_value=0),
                mock.patch.object(UPDATER.sys, "argv", [
                    "update-release.py", "--development-only", "--artifact-id", "7",
                    "--artifact-transport", "release-asset",
                    "--artifact-url", "https://api.github.com/repos/owner/repo/releases/assets/7",
                    "--artifact-digest", "sha256:" + "b" * 64, "--source-sha", source,
                    "--repository", "owner/repo",
                ]),
                mock.patch.object(UPDATER, "cleanup_orphan_stages", return_value=[]),
                mock.patch.object(UPDATER, "cleanup_stale_legacy_release_stages", return_value=([], [])),
                mock.patch.object(UPDATER, "require_current_release", return_value=(release, {}, {})),
                mock.patch.object(UPDATER, "probe_active_release", return_value={"ready": True}),
                mock.patch.object(UPDATER, "run_online_surface") as online,
                mock.patch("builtins.print"),
            ):
                UPDATER.main()
            online.assert_not_called()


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


    def test_stale_legacy_release_cleanup_is_age_pattern_and_symlink_guarded(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            stale = root / "developer-release-123"
            fresh = root / "developer-release-456"
            current_updater = root / "developer-release-update-789"
            invalid = root / "developer-release-abc"
            regular_file = root / "developer-release-321"
            symlink_target = root / "manual-target"
            symlink = root / "developer-release-999"
            for path in (stale, fresh, current_updater, invalid, symlink_target):
                path.mkdir()
            regular_file.write_text("keep\n", encoding="utf-8")
            symlink.symlink_to(symlink_target, target_is_directory=True)
            now = 1_000_000.0
            os.utime(
                stale,
                (now - UPDATER.LEGACY_RELEASE_STAGE_MIN_AGE_SECONDS - 1,) * 2,
            )
            os.utime(
                fresh,
                (now - UPDATER.LEGACY_RELEASE_STAGE_MIN_AGE_SECONDS + 1,) * 2,
            )
            os.utime(
                current_updater,
                (now - UPDATER.LEGACY_RELEASE_STAGE_MIN_AGE_SECONDS - 1,) * 2,
            )

            with mock.patch.object(UPDATER, "LEGACY_RELEASE_STAGE_ROOT", root):
                removed, errors = UPDATER.cleanup_stale_legacy_release_stages(now=now)

            self.assertEqual(removed, ["developer-release-123"])
            self.assertEqual(errors, [])
            self.assertFalse(stale.exists())
            self.assertTrue(fresh.is_dir())
            self.assertTrue(current_updater.is_dir())
            self.assertTrue(invalid.is_dir())
            self.assertTrue(regular_file.is_file())
            self.assertTrue(symlink.is_symlink())
            self.assertTrue(symlink_target.is_dir())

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

    def test_online_surface_operation_requires_exact_release_identity(self) -> None:
        release = {
            "source_commit": "a" * 40,
            "online_surface_digest": "b" * 64,
        }
        response = mock.Mock(
            returncode=0,
            stdout=__import__("json").dumps(
                {
                    "operation": "stage",
                    "changed": True,
                    "source_commit": "a" * 40,
                    "release_digest": "b" * 64,
                    "public_origin": "https://developer.7x0.ir",
                    "candidate_version_id": "candidate",
                    "previous_version_id": "previous",
                }
            ),
            stderr="",
        )
        with mock.patch.object(UPDATER, "run", return_value=response) as run:
            online = UPDATER.run_online_surface(
                Path("/release"),
                Path("/release"),
                release,
                "stage",
            )
        self.assertEqual(online["candidate_version_id"], "candidate")
        command = run.call_args.args
        self.assertIn("--operation", command)
        self.assertIn("stage", command)

        response.stdout = __import__("json").dumps(
            {
                "operation": "stage",
                "changed": False,
                "source_commit": "c" * 40,
                "release_digest": "b" * 64,
                "public_origin": "https://developer.7x0.ir",
                "candidate_version_id": "candidate",
                "previous_version_id": "previous",
            }
        )
        with mock.patch.object(UPDATER, "run", return_value=response):
            with self.assertRaisesRegex(RuntimeError, "mismatched release identity"):
                UPDATER.run_online_surface(
                    Path("/release"),
                    Path("/release"),
                    release,
                    "stage",
                )

    def test_acceptance_rollback_restores_hosted_before_local_pointer(self) -> None:
        previous_sha = "b" * 40
        current = Path("/releases") / ("a" * 40)
        previous = Path("/releases") / previous_sha
        current_release = {
            "source_commit": "a" * 40,
            "online_surface_digest": "c" * 64,
        }
        previous_release = {
            "source_commit": previous_sha,
            "component_manifest_sha256": "x",
            "component_archive_sha256": "y",
        }
        events: list[str] = []

        with (
            mock.patch.object(UPDATER, "RELEASES", Path("/releases")),
            mock.patch.object(
                UPDATER,
                "require_current_release",
                return_value=(current, current_release, {}),
            ),
            mock.patch.object(
                UPDATER,
                "verify_release_tree",
                return_value=(previous_release, {"component_manifest_sha256": "x", "component_archive_sha256": "y"}),
            ),
            mock.patch.object(
                UPDATER,
                "run_online_surface",
                side_effect=lambda *args, **kwargs: events.append("hosted")
                or {"version_id": "previous-worker"},
            ),
            mock.patch.object(UPDATER, "run", return_value=mock.Mock(returncode=0)),
            mock.patch.object(
                UPDATER,
                "replace_pointer",
                side_effect=lambda *args, **kwargs: events.append("local-pointer"),
            ),
            mock.patch.object(UPDATER, "atomic_copy"),
            mock.patch.object(UPDATER, "sync_delivery_skill") as sync_skill,
            mock.patch.object(UPDATER, "configure_components") as configure,
            mock.patch.object(
                UPDATER,
                "probe_active_release",
                return_value={"build_sha256": "ok"},
            ) as probe,
        ):
            result = UPDATER.rollback_after_acceptance(previous_sha, "previous-worker")

        self.assertLess(events.index("hosted"), events.index("local-pointer"))
        configure.assert_called_once_with(previous, previous_release)
        sync_skill.assert_called_once_with(previous)
        probe.assert_called_once_with(previous, previous_release, require_capabilities=False)
        self.assertEqual(result["source_sha"], previous_sha)

if __name__ == "__main__":
    unittest.main()
