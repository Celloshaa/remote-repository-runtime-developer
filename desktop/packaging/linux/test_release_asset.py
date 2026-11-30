"""Focused provenance tests; run only in the canonical hosted Linux updater gate."""
import hashlib
from pathlib import Path
import tempfile
import zipfile
import unittest
from unittest import mock
import release_asset


class ReleaseAssetTests(unittest.TestCase):
    def test_publication_preserves_canonical_package_paths_and_bytes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            package = root / "canonical"
            package.mkdir()
            (package / "release.tar.gz").write_bytes(b"canonical bytes")
            (package / "provenance.json").write_text('{"source":"exact"}')
            archive = root / "package.zip"
            digest = release_asset.package_archive(package, archive)
            self.assertEqual(digest, "sha256:" + hashlib.sha256(archive.read_bytes()).hexdigest())
            with zipfile.ZipFile(archive) as bundle:
                self.assertEqual(set(bundle.namelist()), {"release.tar.gz", "provenance.json"})
                self.assertEqual(bundle.read("release.tar.gz"), b"canonical bytes")

    def fixture(self):
        return {"target_commitish": "a" * 40, "draft": True,
                "body": "Source: " + "a" * 40 + "\nBuild run: 42\nArtifact transport: release-asset\nArtifact id: 7\nArtifact digest: sha256:abc\n",
                "assets": [{"id": 7, "name": "package.zip", "state": "uploaded", "digest": "sha256:abc"}]}

    def test_draft_and_published_release_retain_same_asset_identity(self):
        release = self.fixture()
        for draft in (True, False):
            release["draft"] = draft
            self.assertEqual(release_asset.identity(release, "a" * 40, "42", "7", "sha256:abc", "package.zip")["id"], 7)

    def test_wrong_source_build_asset_name_and_digest_are_rejected(self):
        for source, build, asset, digest, name in [("b" * 40, "42", "7", "sha256:abc", "package.zip"),
                ("a" * 40, "43", "7", "sha256:abc", "package.zip"),
                ("a" * 40, "42", "8", "sha256:abc", "package.zip"),
                ("a" * 40, "42", "7", "sha256:bad", "package.zip"),
                ("a" * 40, "42", "7", "sha256:abc", "other.zip")]:
            with self.assertRaises(RuntimeError):
                release_asset.identity(self.fixture(), source, build, asset, digest, name)
        release = self.fixture(); release["assets"][0]["digest"] = "sha256:changed"
        with self.assertRaises(RuntimeError):
            release_asset.identity(release, "a" * 40, "42", "7", "sha256:abc", "package.zip")

    def test_draft_discovery_uses_authenticated_release_inventory(self):
        import json
        with mock.patch.object(release_asset, "gh", return_value=json.dumps([[{"tag_name": "v2.5.0", "draft": True}]])):
            self.assertTrue(release_asset.release_for("owner/repo", "v2.5.0")["draft"])


if __name__ == "__main__":
    unittest.main()
