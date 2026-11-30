"""Publish/verify the canonical hosted package using a GitHub draft release."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import zipfile


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True)


def release_for(repo, tag):
    pages = json.loads(gh("api", f"repos/{repo}/releases?per_page=100", "--paginate", "--slurp"))
    matches = [release for page in pages for release in page if release["tag_name"] == tag]
    if len(matches) > 1:
        raise RuntimeError("Release tag has ambiguous ownership")
    return matches[0] if matches else None


def identity(release, source, build, asset_id, digest, name):
    if release is None or release.get("target_commitish") != source:
        raise RuntimeError("Release does not belong to the exact source SHA")
    expected = [f"Source: {source}", f"Build run: {build}", "Artifact transport: release-asset",
                f"Artifact id: {asset_id}", f"Artifact digest: {digest}"]
    if any(line not in (release.get("body") or "").splitlines() for line in expected):
        raise RuntimeError("Release provenance does not match the accepted package")
    matches = [asset for asset in release.get("assets", []) if str(asset["id"]) == str(asset_id)]
    if len(matches) != 1 or matches[0].get("name") != name or matches[0].get("state") != "uploaded" or matches[0].get("digest") != digest:
        raise RuntimeError("Release asset identity/digest does not match the accepted package")
    return matches[0]


def package_archive(directory, archive):
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_STORED) as bundle:
        for path in sorted(directory.rglob("*")):
            if path.is_file():
                bundle.write(path, path.relative_to(directory))
    digest = hashlib.sha256()
    with archive.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return "sha256:" + digest.hexdigest()


def publish(repo, tag, source, build, name):
    archive = Path(name)
    digest = package_archive(Path("linux-release-artifact"), archive)
    release = release_for(repo, tag)
    if release is None:
        gh("release", "create", tag, "--repo", repo, "--draft", "--target", source,
           "--title", f"Developer {tag[1:]}", "--notes", f"Source: {source}\nBuild run: {build}\nArtifact transport: release-asset\n")
    elif not release.get("draft") or release.get("target_commitish") != source:
        raise RuntimeError("Refusing to replace a published release or another source candidate")
    gh("release", "upload", tag, str(archive), "--repo", repo)
    release = release_for(repo, tag)
    asset = next(item for item in release["assets"] if item["name"] == name)
    notes = "\n".join([f"Source: {source}", f"Build run: {build}", "Artifact transport: release-asset",
                       f"Artifact id: {asset['id']}", f"Artifact digest: {digest}", ""])
    notes_file = Path("release-asset-notes.txt")
    notes_file.write_text(notes)
    gh("release", "edit", tag, "--repo", repo, "--notes-file", str(notes_file))
    return identity(release_for(repo, tag), source, build, asset["id"], digest, name)


def main():
    repo = os.environ["GITHUB_REPOSITORY"]
    source = os.environ["DEVELOPER_SOURCE_SHA"].lower()
    tag = "v" + os.environ["RELEASE_VERSION"]
    name = f"developer-linux-release-x86_64-{source}.zip"
    if sys.argv[1] == "publish":
        asset = publish(repo, tag, source, os.environ["GITHUB_RUN_ID"], name)
    elif sys.argv[1] == "verify":
        build = os.environ["ACCEPTED_BUILD_RUN_ID"]
        run = json.loads(gh("api", f"repos/{repo}/actions/runs/{build}"))
        if run.get("conclusion") != "success" or run.get("head_sha") != source or run.get("path") != ".github/workflows/developer-delivery.yml":
            raise RuntimeError("Accepted asset has no successful canonical exact-SHA build")
        asset = identity(release_for(repo, tag), source, build, os.environ["ACCEPTED_ARTIFACT_ID"],
                         os.environ["ACCEPTED_ARTIFACT_DIGEST"].lower(), name)
    else:
        raise RuntimeError("Unsupported release asset operation")
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        output.write(f"artifact_id={asset['id']}\nartifact_digest={asset['digest']}\n")
        output.write(f"build_run_id={os.environ.get('ACCEPTED_BUILD_RUN_ID') or os.environ['GITHUB_RUN_ID']}\n")
    print(json.dumps({key: asset[key] for key in ["id", "name", "digest", "url"]}))


if __name__ == "__main__":
    main()
