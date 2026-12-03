#!/usr/bin/env python3
"""Promote one verified Developer Worker/UI surface using the target's owner credential."""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import mimetypes
import os
from pathlib import Path, PurePosixPath
import re
import secrets
import struct
import sys
from urllib.parse import urlencode, urlsplit
from urllib.request import Request, ProxyHandler, build_opener


API = "https://api.cloudflare.com/client/v4"
HEX40 = re.compile(r"^[0-9a-f]{40}$")
HEX64 = re.compile(r"^[0-9a-f]{64}$")
KEEP_BINDINGS = ["secret_text", "secret_key"]
PUSH_KV_BINDING = "PUSH_SUBSCRIPTIONS"
RUN_WORKER_FIRST = ["/", "/r/*", "!/_assets/*"]
CREDENTIAL = "cloudflare.owner"


def fail(message: str) -> None:
    raise RuntimeError(message)


def digest(path: Path) -> str:
    value = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            value.update(block)
    return value.hexdigest()


def safe_relative(value: str) -> PurePosixPath:
    path = PurePosixPath(value)
    if not value or path.is_absolute() or ".." in path.parts or "." in path.parts:
        fail(f"unsafe online-surface path: {value!r}")
    return path


def canonical_public_origin(value: str) -> tuple[str, str]:
    parsed = urlsplit(value)
    if (
        parsed.scheme != "https"
        or not parsed.hostname
        or parsed.username
        or parsed.password
        or parsed.port is not None
        or parsed.path not in ("", "/")
        or parsed.query
        or parsed.fragment
    ):
        fail("Developer PUBLIC_ORIGIN must be an exact HTTPS origin")
    origin = f"https://{parsed.hostname.lower()}"
    return origin, parsed.hostname.lower()


def asset_hash(path: str, raw: bytes) -> str:
    encoded = base64.b64encode(raw)
    extension = path.rsplit(".", 1)[1] if "." in path.rsplit("/", 1)[-1] else ""
    value = hashlib.sha256(encoded + extension.encode("utf-8")).hexdigest()
    return value[:32]


def online_surface_digest(worker: bytes, edge_json: bytes, assets: list[tuple[str, bytes]]) -> str:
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


def verify_surface(surface: Path, expected_source: str) -> tuple[dict, bytes, dict, list[tuple[str, bytes]]]:
    manifest_path = surface / "manifest.json"
    try:
        manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"invalid online-surface manifest: {error}")
    if (
        not isinstance(manifest, dict)
        or manifest.get("schema") != 1
        or manifest.get("purpose") != "developer-online-surface"
        or manifest.get("source_commit") != expected_source
    ):
        fail("online-surface manifest provenance mismatch")
    expected_digest = str(manifest.get("online_surface_digest", "")).lower()
    if not HEX64.fullmatch(expected_digest):
        fail("online-surface manifest has no valid digest")
    files = manifest.get("files")
    if not isinstance(files, dict) or not files:
        fail("online-surface manifest file inventory is invalid")
    expected_files: set[str] = set()
    for relative, expected in files.items():
        if not isinstance(relative, str) or not isinstance(expected, str) or not HEX64.fullmatch(expected.lower()):
            fail("online-surface manifest file digest entry is invalid")
        posix = safe_relative(relative)
        target = surface.joinpath(*posix.parts)
        if not target.is_file() or target.is_symlink() or digest(target) != expected.lower():
            fail(f"online-surface checksum mismatch: {relative}")
        expected_files.add(relative)
    actual_files = {
        path.relative_to(surface).as_posix()
        for path in surface.rglob("*")
        if path.is_file() and not path.is_symlink() and path != manifest_path
    }
    if actual_files != expected_files:
        fail("online-surface manifest inventory does not match the payload tree")
    worker_path = surface / "worker.mjs"
    edge_path = surface / "edge.json"
    assets_root = surface / "assets"
    if not worker_path.is_file() or not edge_path.is_file() or not assets_root.is_dir():
        fail("online-surface payload is incomplete")
    try:
        edge = json.loads(edge_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"invalid online-surface edge.json: {error}")
    compatibility_date = edge.get("compatibility_date") if isinstance(edge, dict) else None
    if not isinstance(compatibility_date, str) or not re.fullmatch(r"\d{4}-\d{2}-\d{2}", compatibility_date):
        fail("online-surface compatibility_date is invalid")
    worker = worker_path.read_bytes()
    edge_bytes = edge_path.read_bytes()
    assets: list[tuple[str, bytes]] = []
    for path in sorted(assets_root.rglob("*")):
        if path.is_file() and not path.is_symlink():
            assets.append(("/" + path.relative_to(assets_root).as_posix(), path.read_bytes()))
    if not assets:
        fail("online-surface contains no UI assets")
    actual_digest = online_surface_digest(worker, edge_bytes, assets)
    if actual_digest != expected_digest:
        fail("online-surface digest mismatch")
    return manifest, worker, edge, assets


class Cloudflare:
    def __init__(self, token: str):
        self.token = token.strip()
        if not self.token:
            fail("Cloudflare owner credential is empty")
        self.opener = build_opener(ProxyHandler({}))

    def request(
        self,
        method: str,
        path: str,
        *,
        body: bytes | None = None,
        content_type: str | None = None,
        bearer: str | None = None,
    ):
        headers = {
            "Accept": "application/json",
            "Authorization": f"Bearer {bearer or self.token}",
            "User-Agent": "Developer-Online-Surface",
        }
        if content_type:
            headers["Content-Type"] = content_type
        request = Request(API + path, data=body, headers=headers, method=method)
        try:
            with self.opener.open(request, timeout=30) as response:
                raw = response.read()
        except Exception as error:
            fail(f"Cloudflare API {method} {path} failed: {error}")
        try:
            payload = json.loads(raw)
        except ValueError as error:
            fail(f"Cloudflare API {method} {path} returned invalid JSON: {error}")
        if not isinstance(payload, dict) or payload.get("success") is not True:
            fail(f"Cloudflare API {method} {path} rejected the request")
        return payload.get("result")

    def get(self, path: str):
        return self.request("GET", path)

    def post_json(self, path: str, value):
        return self.request(
            "POST",
            path,
            body=json.dumps(value, separators=(",", ":")).encode("utf-8"),
            content_type="application/json",
        )

    def multipart(self, method: str, path: str, fields: dict[str, str], files, *, bearer: str | None = None):
        boundary = "developer-" + secrets.token_hex(16)
        body = bytearray()
        for name, value in fields.items():
            body.extend(f"--{boundary}\r\n".encode())
            body.extend(f'Content-Disposition: form-data; name="{name}"\r\n\r\n'.encode())
            body.extend(value.encode("utf-8"))
            body.extend(b"\r\n")
        for name, filename, content_type, raw in files:
            body.extend(f"--{boundary}\r\n".encode())
            body.extend(
                f'Content-Disposition: form-data; name="{name}"; filename="{filename}"\r\n'.encode()
            )
            body.extend(f"Content-Type: {content_type}\r\n\r\n".encode())
            body.extend(raw)
            body.extend(b"\r\n")
        body.extend(f"--{boundary}--\r\n".encode())
        return self.request(
            method,
            path,
            body=bytes(body),
            content_type=f"multipart/form-data; boundary={boundary}",
            bearer=bearer,
        )


def binding_snapshot(settings: dict) -> tuple[dict[str, str], dict[str, str], set[str], set[str]]:
    plain: dict[str, str] = {}
    secret_types: dict[str, str] = {}
    assets: set[str] = set()
    versions: set[str] = set()
    bindings = settings.get("bindings")
    if not isinstance(bindings, list):
        fail("Worker settings contain no bindings list")
    for entry in bindings:
        if not isinstance(entry, dict):
            fail("Worker settings contain an invalid binding")
        name = entry.get("name")
        kind = entry.get("type")
        if not isinstance(name, str) or not isinstance(kind, str) or not name or not kind:
            fail("Worker settings contain an invalid binding identity")
        if kind == "plain_text":
            text = entry.get("text")
            if not isinstance(text, str):
                fail(f"Worker plain-text binding {name} has no text")
            if name in plain:
                fail(f"Worker contains duplicate binding {name}")
            plain[name] = text
        elif kind in KEEP_BINDINGS:
            secret_types[name] = kind
        elif (kind, name) in {
            ("d1", "OWNER_SELECTION"),
            ("service", "LEGACY_WINDOWS"),
            ("kv_namespace", PUSH_KV_BINDING),
        }:
            # Existing typed bindings are copied separately.
            continue
        elif kind == "assets":
            assets.add(name)
        elif kind == "version_metadata":
            versions.add(name)
        else:
            fail(f"Worker contains unsupported binding type {kind} for {name}")
    return plain, secret_types, assets, versions


def deployment_bindings(settings: dict, target_digest: str) -> tuple[list[dict], dict]:
    plain, secrets_before, assets_before, versions_before = binding_snapshot(settings)
    if "PUBLIC_ORIGIN" not in plain:
        fail("Developer Worker has no PUBLIC_ORIGIN ownership binding")
    if "RUNNERS" not in plain:
        fail("Developer Worker has no RUNNERS binding")
    try:
        runners = json.loads(plain["RUNNERS"])
    except ValueError as error:
        fail(f"Worker RUNNERS binding is invalid JSON: {error}")
    if not isinstance(runners, list):
        fail("Worker RUNNERS binding is not a list")
    if assets_before != {"ASSETS"} or versions_before != {"CF_VERSION_METADATA"}:
        fail("Developer Worker managed binding identities are not canonical")
    plain["DEVELOPER_RELEASE_DIGEST"] = target_digest
    bindings = [
        {"type": "version_metadata", "name": "CF_VERSION_METADATA"},
        {"type": "assets", "name": "ASSETS"},
    ]
    bindings.extend(
        {"type": "plain_text", "name": name, "text": value}
        for name, value in plain.items()
    )
    for entry in settings["bindings"]:
        name, kind = entry["name"], entry["type"]
        if (kind, name) == ("d1", "OWNER_SELECTION"):
            database_id = entry.get("id") or entry.get("database_id")
            if not isinstance(database_id, str) or not database_id:
                fail("Worker OWNER_SELECTION has no database identity")
            bindings.append({"type": kind, "name": name, "id": database_id})
        elif (kind, name) == ("service", "LEGACY_WINDOWS"):
            target = entry.get("service")
            if not isinstance(target, str) or not target:
                fail("Worker LEGACY_WINDOWS has no service identity")
            service_binding = {"type": kind, "name": name, "service": target}
            if isinstance(entry.get("environment"), str):
                service_binding["environment"] = entry["environment"]
            bindings.append(service_binding)
        elif (kind, name) == ("kv_namespace", PUSH_KV_BINDING):
            namespace_id = entry.get("namespace_id") or entry.get("id")
            if not isinstance(namespace_id, str) or not namespace_id:
                fail("Worker PUSH_SUBSCRIPTIONS has no KV namespace identity")
            bindings.append({"type": kind, "name": name, "namespace_id": namespace_id})
    baseline = {
        "plain": {key: value for key, value in plain.items() if key != "DEVELOPER_RELEASE_DIGEST"},
        "secrets": secrets_before,
        "assets": assets_before,
        "versions": versions_before,
    }
    return bindings, baseline


def ensure_push_namespace(api: Cloudflare, account: str, service: str, settings: dict) -> dict:
    bindings = settings.get("bindings")
    if not isinstance(bindings, list):
        fail("Worker settings contain no bindings list")
    existing = [
        entry for entry in bindings
        if isinstance(entry, dict)
        and entry.get("type") == "kv_namespace"
        and entry.get("name") == PUSH_KV_BINDING
    ]
    if len(existing) > 1:
        fail("Worker contains duplicate PUSH_SUBSCRIPTIONS bindings")
    if existing:
        namespace_id = existing[0].get("namespace_id") or existing[0].get("id")
        if not isinstance(namespace_id, str) or not namespace_id:
            fail("Worker PUSH_SUBSCRIPTIONS has no KV namespace identity")
        return settings

    title = f"{service}-push-subscriptions"
    namespaces = api.get(f"/accounts/{account}/storage/kv/namespaces?per_page=1000")
    matches = [
        item for item in (namespaces if isinstance(namespaces, list) else [])
        if isinstance(item, dict) and item.get("title") == title and isinstance(item.get("id"), str)
    ]
    if len(matches) > 1:
        fail("Cloudflare push KV namespace identity is ambiguous")
    if matches:
        namespace_id = matches[0]["id"]
    else:
        created = api.post_json(f"/accounts/{account}/storage/kv/namespaces", {"title": title})
        namespace_id = created.get("id") if isinstance(created, dict) else None
        if not isinstance(namespace_id, str) or not namespace_id:
            fail("Cloudflare push KV namespace creation returned no identity")

    updated = dict(settings)
    updated["bindings"] = [
        *bindings,
        {"type": "kv_namespace", "name": PUSH_KV_BINDING, "namespace_id": namespace_id},
    ]
    return updated


def discover_target(api: Cloudflare, public_origin: str) -> tuple[str, str, str, dict]:
    expected_origin, hostname = canonical_public_origin(public_origin)
    accounts = api.get("/accounts?per_page=50")
    if not isinstance(accounts, list) or not accounts:
        fail("Cloudflare owner credential exposes no accounts")
    matches: list[tuple[str, str]] = []
    labels = hostname.split(".")
    for account in accounts:
        if not isinstance(account, dict) or not isinstance(account.get("id"), str):
            continue
        account_id = account["id"]
        for offset in range(1, len(labels) - 1):
            candidate = ".".join(labels[offset:])
            query = urlencode(
                {"account.id": account_id, "name": candidate, "status": "active", "per_page": 50}
            )
            zones = api.get(f"/zones?{query}")
            if isinstance(zones, list):
                for zone in zones:
                    if isinstance(zone, dict) and zone.get("name") == candidate and isinstance(zone.get("id"), str):
                        matches.append((account_id, zone["id"]))
    if len(set(matches)) != 1:
        fail("Cloudflare zone ownership for Developer PUBLIC_ORIGIN is ambiguous")
    account_id, zone_id = matches[0]
    # An exact Worker Route runs in front of a custom-domain Worker for the
    # same hostname. The latter remains the separate legacy Windows service.
    routes = api.get(f"/zones/{zone_id}/workers/routes")
    exact = [
        item.get("script")
        for item in (routes if isinstance(routes, list) else [])
        if isinstance(item, dict)
        and item.get("pattern") in {f"{hostname}/*", f"https://{hostname}/*"}
    ]
    if len(exact) != 1 or not isinstance(exact[0], str) or not exact[0]:
        fail("Developer public route does not resolve to exactly one shared production Worker")
    service = exact[0]
    settings = api.get(f"/accounts/{account_id}/workers/scripts/{service}/settings")
    if not isinstance(settings, dict):
        fail("Developer Worker settings are not readable")
    plain, _, _, _ = binding_snapshot(settings)
    if plain.get("PUBLIC_ORIGIN") != expected_origin:
        fail("Developer Worker PUBLIC_ORIGIN ownership binding does not match this deployment")
    if plain.get("WORKER_SCRIPT") not in (None, service):
        fail("Developer Worker service differs from WORKER_SCRIPT binding")
    if "SERVER_RUNNERS" not in plain:
        fail("Developer public route has no Server Runner registry")
    return account_id, zone_id, service, settings


def mime_type(path: str) -> str:
    extension = path.rsplit(".", 1)[1].lower() if "." in path.rsplit("/", 1)[-1] else ""
    known = {
        "html": "text/html",
        "js": "text/javascript",
        "mjs": "text/javascript",
        "css": "text/css",
        "json": "application/json",
        "map": "application/json",
        "svg": "image/svg+xml",
        "png": "image/png",
        "jpg": "image/jpeg",
        "jpeg": "image/jpeg",
        "webp": "image/webp",
        "gif": "image/gif",
        "ico": "image/vnd.microsoft.icon",
        "woff2": "font/woff2",
        "woff": "font/woff",
        "ttf": "font/ttf",
        "wasm": "application/wasm",
        "txt": "text/plain",
    }
    return known.get(extension, mimetypes.guess_type(path)[0] or "application/octet-stream")


def upload_assets(api: Cloudflare, account: str, service: str, assets: list[tuple[str, bytes]]) -> str:
    prepared = [
        {
            "path": path,
            "hash": asset_hash(path, raw),
            "size": len(raw),
            "base64": base64.b64encode(raw).decode("ascii"),
        }
        for path, raw in assets
    ]
    manifest = {item["path"]: {"hash": item["hash"], "size": item["size"]} for item in prepared}
    session = api.post_json(
        f"/accounts/{account}/workers/scripts/{service}/assets-upload-session",
        {"manifest": manifest},
    )
    if not isinstance(session, dict):
        fail("Cloudflare asset upload session is invalid")
    jwt = session.get("jwt")
    buckets = session.get("buckets", [])
    if not isinstance(jwt, str) or not isinstance(buckets, list):
        fail("Cloudflare asset upload session is incomplete")
    completion = jwt
    by_hash = {item["hash"]: item for item in prepared}
    for bucket in buckets:
        if not isinstance(bucket, list):
            fail("Cloudflare asset upload bucket is invalid")
        files = []
        for hash_value in bucket:
            item = by_hash.get(hash_value)
            if item is None:
                fail(f"Cloudflare asked for unknown asset {hash_value}")
            files.append(
                (
                    hash_value,
                    hash_value,
                    mime_type(item["path"]),
                    item["base64"].encode("ascii"),
                )
            )
        uploaded = api.multipart(
            "POST",
            f"/accounts/{account}/workers/assets/upload?base64=true",
            {},
            files,
            bearer=jwt,
        )
        if isinstance(uploaded, dict) and isinstance(uploaded.get("jwt"), str):
            completion = uploaded["jwt"]
    if not completion:
        fail("Cloudflare returned no asset completion token")
    return completion


def current_deployment(api: Cloudflare, account: str, service: str) -> tuple[str, str]:
    result = api.get(f"/accounts/{account}/workers/scripts/{service}/deployments")
    deployments = result.get("deployments") if isinstance(result, dict) else result
    if not isinstance(deployments, list) or not deployments:
        fail("Developer Worker has no current deployment")
    current = deployments[0]
    versions = current.get("versions") if isinstance(current, dict) else None
    if not isinstance(current, dict) or not isinstance(current.get("id"), str):
        fail("Developer Worker current deployment identity is invalid")
    if not isinstance(versions, list) or len(versions) != 1:
        fail("Developer Worker current deployment is not one exact production version")
    version = versions[0]
    if (
        not isinstance(version, dict)
        or not isinstance(version.get("version_id"), str)
        or float(version.get("percentage", 0)) != 100.0
    ):
        fail("Developer Worker current deployment is not 100% on one version")
    return current["id"], version["version_id"]


def stage(
    api: Cloudflare,
    public_origin: str,
    surface: Path,
    expected_source: str,
) -> dict:
    manifest, worker, edge, assets = verify_surface(surface, expected_source)
    target_digest = manifest["online_surface_digest"]
    account, zone, service, settings = discover_target(api, public_origin)
    previous_deployment_id, previous_version_id = current_deployment(api, account, service)
    settings = ensure_push_namespace(api, account, service, settings)
    bindings, _ = deployment_bindings(settings, target_digest)
    current_digest = binding_snapshot(settings)[0].get("DEVELOPER_RELEASE_DIGEST")
    if current_digest == target_digest:
        # Script settings can describe a staged Version. Verify the digest on
        # the actual traffic-serving version before treating the retry as done.
        active = api.get(f"/accounts/{account}/workers/scripts/{service}/versions/{previous_version_id}")
        active_bindings = active.get("resources", {}).get("bindings", []) if isinstance(active, dict) else []
        current_digest = next(
            (item.get("text") for item in active_bindings
             if isinstance(item, dict) and item.get("name") == "DEVELOPER_RELEASE_DIGEST"),
            None,
        )
    if current_digest == target_digest:
        return {
            "operation": "stage",
            "changed": False,
            "account_id": account,
            "zone_id": zone,
            "worker_script": service,
            "public_origin": canonical_public_origin(public_origin)[0],
            "release_digest": target_digest,
            "source_commit": expected_source,
            "candidate_version_id": previous_version_id,
            "previous_version_id": previous_version_id,
            "previous_deployment_id": previous_deployment_id,
        }

    assets_jwt = upload_assets(api, account, service, assets)
    metadata = {
        "main_module": "worker.mjs",
        "compatibility_date": edge["compatibility_date"],
        "compatibility_flags": ["request_signal_passthrough", "global_fetch_strictly_public", "fetch_redirect_error"],
        "bindings": bindings,
        "keep_bindings": KEEP_BINDINGS,
        "observability": {
            "enabled": True,
            "head_sampling_rate": 1,
            "logs": {
                "enabled": True,
                "invocation_logs": True,
                "head_sampling_rate": 1,
                "persist": True,
                "redact_query_string": True,
            },
        },
        "assets": {"jwt": assets_jwt, "config": {"run_worker_first": RUN_WORKER_FIRST}},
        "annotations": {
            "workers/commit_sha": expected_source,
            "workers/message": f"Developer staged release {expected_source}",
            "workers/tag": f"developer-{expected_source[:12]}",
        },
    }
    version = api.multipart(
        "POST",
        f"/accounts/{account}/workers/scripts/{service}/versions",
        {"metadata": json.dumps(metadata, separators=(",", ":"))},
        [("worker.mjs", "worker.mjs", "application/javascript+module", worker)],
    )
    candidate_version_id = version.get("id") if isinstance(version, dict) else None
    if not isinstance(candidate_version_id, str) or not candidate_version_id:
        fail("Cloudflare Version upload returned no candidate version identity")

    deployment_after, version_after = current_deployment(api, account, service)
    if deployment_after != previous_deployment_id or version_after != previous_version_id:
        fail("Cloudflare Version staging unexpectedly changed production deployment")

    return {
        "operation": "stage",
        "changed": True,
        "account_id": account,
        "zone_id": zone,
        "worker_script": service,
        "public_origin": canonical_public_origin(public_origin)[0],
        "release_digest": target_digest,
        "source_commit": expected_source,
        "candidate_version_id": candidate_version_id,
        "previous_version_id": previous_version_id,
        "previous_deployment_id": previous_deployment_id,
    }


def deploy_version(
    api: Cloudflare,
    public_origin: str,
    surface: Path,
    expected_source: str,
    version_id: str,
    operation: str,
) -> dict:
    # A retained Cloudflare version carries its own code, assets and bindings.
    # The old Runner package may predate the online-surface layout entirely.
    manifest = None if operation == "rollback" else verify_surface(surface, expected_source)[0]
    account, zone, service, _ = discover_target(api, public_origin)
    active_deployment_id, active_version_id = current_deployment(api, account, service)
    changed = active_version_id != version_id
    if changed:
        deployed = api.post_json(
            f"/accounts/{account}/workers/scripts/{service}/deployments",
            {
                "strategy": "percentage",
                "versions": [{"version_id": version_id, "percentage": 100}],
                "annotations": {
                    "workers/message": f"Developer {operation} {expected_source}",
                },
            },
        )
        deployment_id = deployed.get("id") if isinstance(deployed, dict) else None
        if not isinstance(deployment_id, str) or not deployment_id:
            fail(f"Cloudflare {operation} returned no deployment identity")
        active_deployment_id, active_version_id = current_deployment(api, account, service)
    if active_version_id != version_id:
        fail(f"Cloudflare {operation} did not activate the requested version")
    return {
        "operation": operation,
        "changed": changed,
        "account_id": account,
        "zone_id": zone,
        "worker_script": service,
        "public_origin": canonical_public_origin(public_origin)[0],
        "release_digest": manifest["online_surface_digest"] if manifest else None,
        "source_commit": expected_source,
        "version_id": version_id,
        "deployment_id": active_deployment_id,
    }


def parse_arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Stage, promote, or roll back one verified Developer Worker/UI surface."
    )
    parser.add_argument("--operation", required=True, choices=("stage", "promote", "rollback"))
    parser.add_argument("--state", required=True)
    parser.add_argument("--surface", required=True)
    parser.add_argument("--expected-source", required=True)
    parser.add_argument("--version-id")
    return parser.parse_args()


def main() -> None:
    arguments = parse_arguments()
    source = arguments.expected_source.lower()
    if not HEX40.fullmatch(source):
        fail("expected source must be one full lowercase Git commit")
    state = Path(arguments.state)
    surface = Path(arguments.surface)
    install_path = state / "install.json"
    try:
        install = json.loads(install_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        fail(f"cannot read Developer install identity: {error}")
    public_origin = install.get("public_origin") if isinstance(install, dict) else None
    if not isinstance(public_origin, str):
        fail("Developer install identity has no public_origin")
    credential = state / "credentials" / CREDENTIAL
    token = credential.read_text(encoding="utf-8").strip()
    api = Cloudflare(token)
    if arguments.operation == "stage":
        if arguments.version_id:
            fail("--version-id is invalid for stage")
        result = stage(api, public_origin, surface, source)
    else:
        if not isinstance(arguments.version_id, str) or not arguments.version_id:
            fail(f"--version-id is required for {arguments.operation}")
        result = deploy_version(
            api,
            public_origin,
            surface,
            source,
            arguments.version_id,
            arguments.operation,
        )
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except Exception as error:
        print(f"Developer online-surface deployment failed: {error}", file=sys.stderr)
        raise SystemExit(1)
