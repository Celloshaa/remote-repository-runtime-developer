# Verification and proof completeness

Before significant-work completion, call `verify_engineering` with a `record`:

- decision: actual choice;
- requirements: entries with kind, statement, evidence; binding provenance only;
- provider_reconnaissance: current authoritative capabilities and relevant gaps, or why no provider is involved;
- alternatives: approach, tradeoff, evidence for one or more realistic alternatives to the selected approach (which is described in selection). A non-empty array does not require alternatives_not_applicable. If no meaningful alternative exists, provide an empty array and a non-empty alternatives_not_applicable explanation. Do not invent an option or contradictory explanation to satisfy the checker;
- quality_attributes: relevant qualities only;
- selection: simplest complete choice and reasons;
- disconfirming_evidence: strongest material objection and its resolution;
- constraints: subject, value, provenance, evidence, necessity (empty when none); why the exact value and what fails without it;
- claim: source, package, deployment, live, or production-ready;
- verification: observed source evidence, plus package/deployment/live evidence required for the claim.

Keep evidence in the current project's task/decision authority. This read-only tool stores nothing and checks declared completeness/provenance. It cannot determine whether a reference is true, a design is optimal, an omitted constraint exists, or a claim is accurate. Human/agent review and independently justified tests remain necessary. Do not represent passing as architectural or production certification.

For Developer itself, `cargo xtask engineering-review <json-file>` uses the same checker; final `cargo xtask check` validates engineering-evidence JSON blocks in existing EVIDENCE.md. EVIDENCE.md records observations, never a second plan.

Localize failures before redesign. Verify incrementally; run broader gates only at coherent milestones. Distinguish source, package/build, deployed configuration, and live behavior. Deployment/live claims require exact artifact/version plus observable authentication and tool behavior. Unresolved material evidence remains OPEN.
