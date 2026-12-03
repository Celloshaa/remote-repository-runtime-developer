#!/usr/bin/env python3
"""Focused regressions for Developer online-surface deployment."""

from __future__ import annotations

import base64
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest import mock


HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "developer_deploy_online_surface", HERE / "deploy-online-surface.py"
)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError("cannot load online-surface deployer module")
DEPLOY = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(DEPLOY)


def reference_asset_hash(path: str, raw: bytes) -> str:
    extension = path.rsplit(".", 1)[1] if "." in path.rsplit("/", 1)[-1] else ""
    return hashlib.sha256(base64.b64encode(raw) + extension.encode()).hexdigest()[:32]


def reference_surface_digest(worker: bytes, edge: bytes, assets: list[tuple[str, bytes]]) -> str:
    value = hashlib.sha256()
    value.update(struct.pack("<Q", len(worker)))
    value.update(worker)
    value.update(struct.pack("<Q", len(edge)))
    value.update(edge)
    for path, raw in sorted(assets):
        encoded = path.encode()
        value.update(struct.pack("<Q", len(encoded)))
        value.update(encoded)
        value.update(struct.pack("<Q", len(raw)))
        value.update(raw)
    return value.hexdigest()


class DigestTests(unittest.TestCase):
    def test_asset_hash_matches_setup_algorithm(self) -> None:
        raw = b"console.log('developer');\n"
        self.assertEqual(
            DEPLOY.asset_hash("/_assets/app.js", raw),
            reference_asset_hash("/_assets/app.js", raw),
        )

    def test_online_surface_digest_matches_setup_algorithm(self) -> None:
        worker = b"export default {};\n"
        edge = b'{"compatibility_date":"2026-08-13"}\n'
        assets = [("/index.html", b"<html/>"), ("/_assets/app.js", b"app")]
        self.assertEqual(
            DEPLOY.online_surface_digest(worker, edge, assets),
            reference_surface_digest(worker, edge, assets),
        )


class BindingTests(unittest.TestCase):
    def settings(self) -> dict:
        return {
            "bindings": [
                {"type": "plain_text", "name": "PUBLIC_ORIGIN", "text": "https://developer.7x0.ir"},
                {"type": "plain_text", "name": "WORKER_SCRIPT", "text": "developer"},
                {
                    "type": "plain_text",
                    "name": "RUNNERS",
                    "text": '[{"slug":"arsham","lease_owner":"arsham","origin":"https://runner-arsham.7x0.ir","tunnel_id":"t1"}]',
                },
                {"type": "plain_text", "name": "ACCESS_TEAM_DOMAIN", "text": "team.example"},
                {"type": "plain_text", "name": "DEVELOPER_RELEASE_DIGEST", "text": "a" * 64},
                {"type": "secret_text", "name": "CLOUDFLARE_API_TOKEN"},
                {"type": "secret_text", "name": "RUNNER_ACCESS_CLIENT_SECRET"},
                {"type": "version_metadata", "name": "CF_VERSION_METADATA"},
                {"type": "assets", "name": "ASSETS"},
                {"type": "service", "name": "LEGACY_WINDOWS", "service": "developer", "environment": "production"},
                {"type": "d1", "name": "OWNER_SELECTION", "id": "owner-selection-database"},
                {"type": "kv_namespace", "name": "PUSH_SUBSCRIPTIONS", "namespace_id": "push-kv"},
            ]
        }

    def test_deployment_bindings_preserve_visible_and_secret_baseline(self) -> None:
        bindings, baseline = DEPLOY.deployment_bindings(self.settings(), "b" * 64)
        rendered = {
            item["name"]: item
            for item in bindings
            if item["type"] == "plain_text"
        }
        self.assertEqual(rendered["PUBLIC_ORIGIN"]["text"], "https://developer.7x0.ir")
        self.assertEqual(rendered["WORKER_SCRIPT"]["text"], "developer")
        self.assertEqual(rendered["DEVELOPER_RELEASE_DIGEST"]["text"], "b" * 64)
        self.assertNotIn("CLOUDFLARE_API_TOKEN", {item["name"] for item in bindings})
        self.assertEqual(
            baseline["secrets"],
            {
                "CLOUDFLARE_API_TOKEN": "secret_text",
                "RUNNER_ACCESS_CLIENT_SECRET": "secret_text",
            },
        )
        self.assertNotIn("DEVELOPER_RELEASE_DIGEST", baseline["plain"])
        self.assertIn({"type": "d1", "name": "OWNER_SELECTION", "id": "owner-selection-database"}, bindings)
        self.assertIn({"type": "service", "name": "LEGACY_WINDOWS", "service": "developer", "environment": "production"}, bindings)
        self.assertIn({"type": "kv_namespace", "name": "PUSH_SUBSCRIPTIONS", "namespace_id": "push-kv"}, bindings)

    def test_push_namespace_reuses_existing_or_creates_one_exact_namespace(self) -> None:
        existing = self.settings()
        api = mock.Mock()
        self.assertIs(DEPLOY.ensure_push_namespace(api, "account", "developer", existing), existing)
        api.get.assert_not_called()

        missing = self.settings()
        missing["bindings"] = [entry for entry in missing["bindings"] if entry.get("name") != "PUSH_SUBSCRIPTIONS"]
        api = mock.Mock()
        api.get.return_value = [{"id": "existing-kv", "title": "developer-push-subscriptions"}]
        reused = DEPLOY.ensure_push_namespace(api, "account", "developer", missing)
        self.assertIn({"type": "kv_namespace", "name": "PUSH_SUBSCRIPTIONS", "namespace_id": "existing-kv"}, reused["bindings"])
        api.post_json.assert_not_called()

        api = mock.Mock()
        api.get.return_value = []
        api.post_json.return_value = {"id": "created-kv"}
        created = DEPLOY.ensure_push_namespace(api, "account", "developer", missing)
        self.assertIn({"type": "kv_namespace", "name": "PUSH_SUBSCRIPTIONS", "namespace_id": "created-kv"}, created["bindings"])
        api.post_json.assert_called_once_with(
            "/accounts/account/storage/kv/namespaces",
            {"title": "developer-push-subscriptions"},
        )

    def test_unknown_binding_type_is_rejected(self) -> None:
        settings = self.settings()
        settings["bindings"].append({"type": "kv_namespace", "name": "UNEXPECTED"})
        with self.assertRaisesRegex(RuntimeError, "unsupported binding type"):
            DEPLOY.binding_snapshot(settings)


class DiscoveryTests(unittest.TestCase):
    class FakeCloudflare:
        def __init__(self, origin: str):
            self.origin = origin

        def get(self, path: str):
            if path.startswith("/accounts?"):
                return [{"id": "account"}]
            if path.startswith("/zones?"):
                if "name=7x0.ir" in path:
                    return [{"id": "zone", "name": "7x0.ir"}]
                return []
            if path == "/zones/zone/workers/routes":
                return [{"pattern": "developer.7x0.ir/*", "script": "developer-server-router"}]
            if path == "/accounts/account/workers/scripts/developer-server-router/settings":
                return {
                    "bindings": [
                        {"type": "plain_text", "name": "PUBLIC_ORIGIN", "text": self.origin},
                        {"type": "plain_text", "name": "WORKER_SCRIPT", "text": "developer-server-router"},
                        {"type": "plain_text", "name": "RUNNERS", "text": "[]"},
                        {"type": "plain_text", "name": "SERVER_RUNNERS", "text": "[]"},
                        {"type": "secret_text", "name": "CLOUDFLARE_API_TOKEN"},
                        {"type": "version_metadata", "name": "CF_VERSION_METADATA"},
                        {"type": "assets", "name": "ASSETS"},
                    ]
                }
            raise AssertionError(path)

    def test_discovery_requires_exact_public_origin_ownership(self) -> None:
        account, zone, service, _ = DEPLOY.discover_target(
            self.FakeCloudflare("https://developer.7x0.ir"),
            "https://developer.7x0.ir",
        )
        self.assertEqual((account, zone, service), ("account", "zone", "developer-server-router"))
        with self.assertRaisesRegex(RuntimeError, "ownership binding"):
            DEPLOY.discover_target(
                self.FakeCloudflare("https://other.7x0.ir"),
                "https://developer.7x0.ir",
            )


class SurfaceTests(unittest.TestCase):
    def test_verified_surface_requires_exact_inventory_and_digest(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            surface = Path(directory)
            assets = surface / "assets"
            assets.mkdir()
            worker = b"export default {};\n"
            edge = b'{"compatibility_date":"2026-08-13"}\n'
            html = b"<html>Developer</html>\n"
            (surface / "worker.mjs").write_bytes(worker)
            (surface / "edge.json").write_bytes(edge)
            (assets / "index.html").write_bytes(html)
            asset_entries = [("/index.html", html)]
            surface_digest = reference_surface_digest(worker, edge, asset_entries)
            files = {
                "worker.mjs": hashlib.sha256(worker).hexdigest(),
                "edge.json": hashlib.sha256(edge).hexdigest(),
                "assets/index.html": hashlib.sha256(html).hexdigest(),
            }
            manifest = {
                "schema": 1,
                "purpose": "developer-online-surface",
                "source_commit": "a" * 40,
                "compatibility_date": "2026-08-13",
                "online_surface_digest": surface_digest,
                "files": files,
            }
            (surface / "manifest.json").write_text(
                json.dumps(manifest, indent=2, sort_keys=True) + "\n",
                encoding="utf-8",
            )

            verified, actual_worker, actual_edge, actual_assets = DEPLOY.verify_surface(
                surface, "a" * 40
            )
            self.assertEqual(verified["online_surface_digest"], surface_digest)
            self.assertEqual(actual_worker, worker)
            self.assertEqual(actual_edge["compatibility_date"], "2026-08-13")
            self.assertEqual(actual_assets, asset_entries)

            (assets / "unexpected.txt").write_text("not in manifest", encoding="utf-8")
            with self.assertRaisesRegex(RuntimeError, "inventory"):
                DEPLOY.verify_surface(surface, "a" * 40)




class TransactionTests(unittest.TestCase):
    def test_stage_uploads_version_without_deployment(self) -> None:
        api = mock.Mock()
        api.multipart.return_value = {"id": "candidate-version"}
        settings = {"bindings": []}
        with (
            mock.patch.object(
                DEPLOY,
                "verify_surface",
                return_value=(
                    {"online_surface_digest": "b" * 64},
                    b"worker",
                    {"compatibility_date": "2026-08-13"},
                    [("/index.html", b"html")],
                ),
            ),
            mock.patch.object(
                DEPLOY,
                "discover_target",
                return_value=("account", "zone", "developer", settings),
            ),
            mock.patch.object(
                DEPLOY,
                "current_deployment",
                side_effect=[
                    ("previous-deployment", "previous-version"),
                    ("previous-deployment", "previous-version"),
                ],
            ),
            mock.patch.object(DEPLOY, "ensure_push_namespace", return_value=settings),
            mock.patch.object(
                DEPLOY,
                "deployment_bindings",
                return_value=([{"type": "plain_text", "name": "X", "text": "Y"}], {}),
            ),
            mock.patch.object(
                DEPLOY,
                "binding_snapshot",
                return_value=({"DEVELOPER_RELEASE_DIGEST": "a" * 64}, {}, set(), set()),
            ),
            mock.patch.object(DEPLOY, "upload_assets", return_value="asset-jwt"),
        ):
            result = DEPLOY.stage(
                api,
                "https://developer.7x0.ir",
                Path("/surface"),
                "c" * 40,
            )

        api.multipart.assert_called_once()
        method, path, fields, _ = api.multipart.call_args.args
        self.assertEqual(method, "POST")
        self.assertEqual(path, "/accounts/account/workers/scripts/developer/versions")
        metadata = json.loads(fields["metadata"])
        self.assertIn("fetch_redirect_error", metadata["compatibility_flags"])
        self.assertEqual(metadata["annotations"]["workers/commit_sha"], "c" * 40)
        api.post_json.assert_not_called()
        self.assertEqual(result["candidate_version_id"], "candidate-version")
        self.assertEqual(result["previous_version_id"], "previous-version")

    def test_promote_creates_explicit_100_percent_deployment(self) -> None:
        api = mock.Mock()
        api.post_json.return_value = {"id": "new-deployment"}
        with (
            mock.patch.object(
                DEPLOY,
                "verify_surface",
                return_value=({"online_surface_digest": "b" * 64}, b"", {}, []),
            ),
            mock.patch.object(
                DEPLOY,
                "discover_target",
                return_value=("account", "zone", "developer", {"bindings": []}),
            ),
            mock.patch.object(
                DEPLOY,
                "current_deployment",
                side_effect=[("old-deployment", "previous-version"), ("new-deployment", "candidate-version")],
            ),
        ):
            result = DEPLOY.deploy_version(
                api,
                "https://developer.7x0.ir",
                Path("/surface"),
                "c" * 40,
                "candidate-version",
                "promote",
            )

        _, payload = api.post_json.call_args.args
        self.assertEqual(
            payload["versions"],
            [{"version_id": "candidate-version", "percentage": 100}],
        )
        self.assertEqual(result["version_id"], "candidate-version")

    def test_rollback_uses_retained_worker_version_without_legacy_surface(self) -> None:
        api = mock.Mock()
        api.post_json.return_value = {"id": "restored-deployment"}
        with (
            mock.patch.object(DEPLOY, "verify_surface") as verify,
            mock.patch.object(DEPLOY, "discover_target", return_value=("account", "zone", "developer", {})),
            mock.patch.object(DEPLOY, "current_deployment", side_effect=[
                ("candidate-deployment", "candidate"), ("restored-deployment", "legacy"),
            ]),
        ):
            result = DEPLOY.deploy_version(
                api, "https://developer.7x0.ir", Path("/legacy/absent"), "b" * 40, "legacy", "rollback",
            )
        verify.assert_not_called()
        self.assertEqual(api.post_json.call_args.args[1]["versions"], [{"version_id": "legacy", "percentage": 100}])
        self.assertEqual(result["version_id"], "legacy")
        self.assertIsNone(result["release_digest"])
if __name__ == "__main__":
    unittest.main()
