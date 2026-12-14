#!/usr/bin/env python3
from __future__ import annotations

import unittest

import verify_delivery_evidence as v


A = "a" * 40
B = "b" * 40


def run(run_id: str, sha: str) -> dict:
    return {
        "id": int(run_id),
        "head_sha": sha,
        "path": ".github/workflows/developer-delivery.yml",
        "status": "completed",
        "conclusion": "success",
    }


def job(name: str) -> dict:
    return {"name": name, "conclusion": "success"}


class DeliveryEvidenceTests(unittest.TestCase):
    def test_parse_run_ids_is_backward_compatible_and_deduplicated(self) -> None:
        self.assertEqual(v.parse_run_ids("11", "12, 11 13"), ["11", "12", "13"])
        with self.assertRaisesRegex(ValueError, "requires"):
            v.parse_run_ids("", "")

    def test_packaging_only_change_reuses_full_ancestor_plus_targeted_receipt(self) -> None:
        runs = {"11": run("11", A), "12": run("12", B)}
        jobs = {
            "11": [job("verify-full")],
            "12": [job("verify-linux-components")],
        }
        coverage, receipts = v.evaluate_receipts(
            B,
            ["11", "12"],
            fetch_run=runs.__getitem__,
            fetch_jobs=jobs.__getitem__,
            is_ancestor=lambda ancestor, descendant: True,
            changed_paths=lambda ancestor, descendant: (
                ["setup/terminal/package.json"] if ancestor == A else []
            ),
            schema_present=lambda sha: sha == B,
        )
        self.assertEqual(coverage, v.REQUIRED_SCOPES)
        self.assertEqual(receipts[0]["invalidated_scopes"], ["linux-components"])
        self.assertNotIn("linux-components", receipts[0]["valid_scopes"])
        self.assertIn("linux-components", receipts[1]["valid_scopes"])

    def test_relevant_source_change_invalidates_reused_scope(self) -> None:
        with self.assertRaisesRegex(ValueError, "missing scopes: runner"):
            v.evaluate_receipts(
                B,
                ["11"],
                fetch_run=lambda _: run("11", A),
                fetch_jobs=lambda _: [job("verify-full")],
                is_ancestor=lambda ancestor, descendant: True,
                changed_paths=lambda ancestor, descendant: ["runner/src/runtime.rs"],
                schema_present=lambda sha: False,
            )

    def test_unknown_change_falls_back_to_complete_verification(self) -> None:
        self.assertEqual(
            v.scopes_invalidated_by_path("new-system/source.xyz"),
            v.REQUIRED_SCOPES,
        )

    def test_targeted_receipt_requires_evidence_schema(self) -> None:
        with self.assertRaisesRegex(ValueError, "no build-authorizing"):
            v.evaluate_receipts(
                B,
                ["12"],
                fetch_run=lambda _: run("12", B),
                fetch_jobs=lambda _: [job("verify-ingress-ui")],
                is_ancestor=lambda ancestor, descendant: True,
                changed_paths=lambda ancestor, descendant: [],
                schema_present=lambda sha: False,
            )

    def test_filtered_runner_receipt_never_covers_runner_property(self) -> None:
        self.assertEqual(
            v.scopes_from_jobs([job(v.FILTERED_RUNNER_JOB)], schema_present=True),
            set(),
        )

    def test_unfiltered_runner_receipt_covers_runner_property(self) -> None:
        self.assertEqual(
            v.scopes_from_jobs([job("verify-runner")], schema_present=True),
            {"runner"},
        )

    def test_delivery_authority_change_is_cross_cutting(self) -> None:
        self.assertEqual(
            v.scopes_invalidated_by_path(".github/workflows/developer-delivery.yml"),
            v.REQUIRED_SCOPES,
        )

    def test_xtask_delivery_gate_invalidates_delivery_evidence(self) -> None:
        self.assertEqual(
            v.scopes_invalidated_by_path("xtask/src/gates.rs"),
            {"delivery"},
        )


    def test_repository_wiring_exposes_evidence_contract(self) -> None:
        root = __import__("pathlib").Path(__file__).resolve().parents[2]
        workflow = (root / ".github/workflows/developer-delivery.yml").read_text(
            encoding="utf-8"
        )
        for needle in [
            "verification_evidence_run_ids:",
            'DEVELOPER_EVIDENCE_SCHEMA: "1"',
            "verify-runner-filtered",
            "Require complete verification evidence",
            "Verify immutable Linux components",
            "Verify delivery evidence policy",
        ]:
            self.assertIn(needle, workflow)

        skill = (
            root / "skills/efficient-continuous-delivery/SKILL.md"
        ).read_text(encoding="utf-8")
        self.assertIn("complete reusable verification evidence", skill)
        self.assertIn("machine-checkable", skill)
        self.assertIn("candidate lineage", skill)
        self.assertIn("Unknown or cross-cutting", skill)
        self.assertNotIn(
            "Targeted verification results can never satisfy the build prerequisite",
            skill,
        )

        xtask_gates = (root / "xtask/src/gates.rs").read_text(encoding="utf-8")
        self.assertIn("complete reusable verification evidence", xtask_gates)
        self.assertIn("verification_evidence_run_ids", xtask_gates)
        self.assertIn("complete trusted coverage", xtask_gates)
        self.assertNotIn(
            "finalize version -> freeze exact SHA -> one full hosted verify -> one build",
            xtask_gates,
        )

if __name__ == "__main__":
    unittest.main()
