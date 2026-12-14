#!/usr/bin/env python3
"""Authorize Developer builds from reusable hosted verification evidence."""

from __future__ import annotations

import json
import os
from pathlib import Path
import subprocess
import sys
from typing import Callable, Iterable

EVIDENCE_SCHEMA = 1
CANONICAL_WORKFLOWS = {
    ".github/workflows/developer-delivery.yml",
    ".github/workflows/linux.yml",
}
REQUIRED_SCOPES = {
    "generated",
    "linux-updater",
    "linux-components",
    "runner",
    "ingress-ui",
    "delivery",
}
TARGETED_JOB_SCOPES = {
    "verify-generated": {"generated"},
    "verify-linux-updater": {"linux-updater"},
    "verify-linux-components": {"linux-components"},
    "verify-runner": {"runner"},
    "verify-ingress-ui": {"ingress-ui"},
    "verify-delivery": {"delivery"},
}
FULL_JOB = "verify-full"
FILTERED_RUNNER_JOB = "verify-runner-filtered"
SCHEMA_MARKER = 'DEVELOPER_EVIDENCE_SCHEMA: "1"'


def run_text(args: list[str]) -> str:
    return subprocess.check_output(args, text=True).strip()


def api_json(path: str) -> dict:
    return json.loads(run_text(["gh", "api", path]))


def git_is_ancestor(ancestor: str, descendant: str) -> bool:
    return subprocess.run(
        ["git", "merge-base", "--is-ancestor", ancestor, descendant],
        check=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    ).returncode == 0


def git_changed_paths(ancestor: str, descendant: str) -> list[str]:
    if ancestor == descendant:
        return []
    output = run_text(["git", "diff", "--name-only", f"{ancestor}..{descendant}"])
    return [line for line in output.splitlines() if line]


def evidence_schema_present(sha: str) -> bool:
    result = subprocess.run(
        ["git", "show", f"{sha}:.github/workflows/developer-delivery.yml"],
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    return result.returncode == 0 and SCHEMA_MARKER in result.stdout


def scopes_invalidated_by_path(path: str) -> set[str]:
    if path == "release.toml":
        return set(REQUIRED_SCOPES)
    if path.startswith(".github/workflows/") or path.startswith(".github/scripts/"):
        return set(REQUIRED_SCOPES)
    if path == "AGENTS.md" or path == "ops/codex/AGENTS.md":
        return {"delivery"}
    if path.startswith("skills/efficient-continuous-delivery/"):
        return {"delivery", "runner"}
    if path == "CONTRACT.json":
        return {"generated", "runner", "ingress-ui"}
    if path in {"runner/src/contract.rs", "edge/src/contract.ts", "ui/src/types/contract.ts"}:
        scope = "runner" if path.startswith("runner/") else "ingress-ui"
        return {"generated", scope}
    if path == "xtask/src/gates.rs":
        return {"delivery"}
    if path.startswith("xtask/") or path.startswith("tools/xtask/"):
        return {"generated"}
    if path in {"Cargo.toml", "Cargo.lock"} or path.startswith("patches/"):
        return {"generated", "runner"}
    if path.startswith("runner/"):
        scopes = {"runner"}
        if path == "runner/src/engineering.rs":
            scopes.add("delivery")
        return scopes
    if path.startswith("edge/") or path.startswith("ui/"):
        return {"ingress-ui"}
    if path in {"package.json", "pnpm-lock.yaml", "pnpm-workspace.yaml"}:
        return {"ingress-ui"}
    if path.startswith("setup/"):
        return {"linux-components"}
    if path == "desktop/packaging/linux/build-components.py":
        return {"linux-components"}
    if path == "desktop/packaging/linux/build-release.py":
        return {"linux-components", "linux-updater"}
    if path.startswith("desktop/packaging/linux/"):
        return {"linux-updater"}
    if path.endswith(".md") or path in {".gitignore", "LICENSE", "LICENSE.txt"}:
        return set()
    return set(REQUIRED_SCOPES)


def invalidated_scopes(paths: Iterable[str]) -> set[str]:
    invalidated: set[str] = set()
    for path in paths:
        invalidated.update(scopes_invalidated_by_path(path))
    return invalidated


def normalized_job_name(job: dict) -> str:
    return str(job.get("name", "")).split("/")[-1].strip()


def scopes_from_jobs(jobs: Iterable[dict], *, schema_present: bool) -> set[str]:
    names = {
        normalized_job_name(job)
        for job in jobs
        if job.get("conclusion") == "success"
    }
    if FULL_JOB in names:
        return set(REQUIRED_SCOPES)
    if not schema_present:
        return set()
    scopes: set[str] = set()
    for name, covered in TARGETED_JOB_SCOPES.items():
        if name in names:
            scopes.update(covered)
    # A filtered Runner result is development evidence only and never covers the
    # complete Runner property required for build authorization.
    if FILTERED_RUNNER_JOB in names:
        scopes.discard("runner")
    return scopes


def parse_run_ids(legacy_run_id: str, evidence_run_ids: str) -> list[str]:
    values: list[str] = []
    for raw in [legacy_run_id, *evidence_run_ids.replace(",", " ").split()]:
        value = raw.strip()
        if not value:
            continue
        if not value.isdigit():
            raise ValueError(f"verification run id is not numeric: {value!r}")
        if value not in values:
            values.append(value)
    if not values:
        raise ValueError(
            "build requires verified_run_id or verification_evidence_run_ids"
        )
    return values


def evaluate_receipts(
    candidate_sha: str,
    run_ids: list[str],
    *,
    fetch_run: Callable[[str], dict],
    fetch_jobs: Callable[[str], list[dict]],
    is_ancestor: Callable[[str, str], bool],
    changed_paths: Callable[[str, str], list[str]],
    schema_present: Callable[[str], bool],
) -> tuple[set[str], list[dict]]:
    coverage: set[str] = set()
    receipts: list[dict] = []
    for run_id in run_ids:
        run = fetch_run(run_id)
        run_sha = str(run.get("head_sha", "")).lower()
        if (
            str(run.get("id")) != run_id
            or run.get("path") not in CANONICAL_WORKFLOWS
            or run.get("status") != "completed"
            or run.get("conclusion") != "success"
            or len(run_sha) != 40
            or not is_ancestor(run_sha, candidate_sha)
        ):
            raise ValueError(
                f"run {run_id} is not successful canonical verification evidence "
                f"on the candidate lineage"
            )

        jobs = fetch_jobs(run_id)
        schema = schema_present(run_sha)
        declared = scopes_from_jobs(jobs, schema_present=schema)
        if not declared:
            raise ValueError(
                f"run {run_id} has no build-authorizing verification receipt"
            )
        changed = changed_paths(run_sha, candidate_sha)
        invalidated = invalidated_scopes(changed)
        valid = declared - invalidated
        coverage.update(valid)
        receipts.append(
            {
                "run_id": run_id,
                "source_sha": run_sha,
                "declared_scopes": sorted(declared),
                "invalidated_scopes": sorted(declared & invalidated),
                "valid_scopes": sorted(valid),
            }
        )

    missing = REQUIRED_SCOPES - coverage
    if missing:
        raise ValueError(
            "verification evidence is incomplete; missing scopes: "
            + ", ".join(sorted(missing))
        )
    return coverage, receipts


def main() -> int:
    candidate_sha = os.environ["DEVELOPER_SOURCE_SHA"].strip().lower()
    if len(candidate_sha) != 40:
        raise SystemExit("DEVELOPER_SOURCE_SHA must be a full Git commit")

    legacy_run = os.environ.get("VERIFIED_RUN_ID", "").strip()
    evidence_runs = os.environ.get("VERIFICATION_EVIDENCE_RUN_IDS", "").strip()
    try:
        run_ids = parse_run_ids(legacy_run, evidence_runs)
        coverage, receipts = evaluate_receipts(
            candidate_sha,
            run_ids,
            fetch_run=lambda run_id: api_json(
                f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{run_id}"
            ),
            fetch_jobs=lambda run_id: api_json(
                f"repos/{os.environ['GITHUB_REPOSITORY']}/actions/runs/{run_id}/jobs?per_page=100"
            ).get("jobs", []),
            is_ancestor=git_is_ancestor,
            changed_paths=git_changed_paths,
            schema_present=evidence_schema_present,
        )
    except ValueError as error:
        raise SystemExit(str(error)) from error

    runner_receipts = [
        receipt for receipt in receipts if "runner" in receipt["valid_scopes"]
    ]
    primary_run = (
        legacy_run
        if legacy_run
        else (runner_receipts[-1]["run_id"] if runner_receipts else run_ids[-1])
    )
    normalized_ids = ",".join(run_ids)
    evidence_json = json.dumps(receipts, sort_keys=True, separators=(",", ":"))

    github_env = os.environ.get("GITHUB_ENV")
    if github_env:
        with open(github_env, "a", encoding="utf-8") as out:
            out.write(f"DEVELOPER_VERIFIED_RUN_ID={primary_run}\n")
            out.write(f"DEVELOPER_VERIFICATION_EVIDENCE_RUN_IDS={normalized_ids}\n")
            out.write(
                "DEVELOPER_VERIFICATION_EVIDENCE_JSON<<DEVELOPER_EOF\n"
                + evidence_json
                + "\nDEVELOPER_EOF\n"
            )

    print(f"verification_evidence_run_ids={normalized_ids}")
    print(f"verification_primary_run_id={primary_run}")
    print("verification_coverage=" + ",".join(sorted(coverage)))
    print("verification_receipts=" + evidence_json)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
