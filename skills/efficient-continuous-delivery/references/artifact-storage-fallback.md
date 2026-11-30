# Secondary delivery approach: GitHub Release assets

This is guidance for an alternative publication transport, not an implemented bypass of a repository's delivery gates. Keep the normal Actions artifact path as the first approach. Use this second approach when Actions artifact storage prevents publication and the repository supports release-asset delivery.

## Reuse before rebuilding

Inspect the failed job and retained outputs first. Compilation success alone does not establish that a downloadable package exists. If a complete verified package is retained, publish the same bytes; do not compile or package again. If the hosted job has ended without retaining the package, recovery requires another authorized hosted build. Do not build on the target server merely because publication failed.

## Supported secondary path

1. Keep the exact source SHA and its valid verification evidence. Changes to source or delivery implementation require the gates invalidated by those changes; do not relabel old evidence as proof of a new SHA.
2. Publish the canonical package to a draft GitHub Release. Record the repository, exact source SHA, verification run, successful build run, release/asset ID, archive format and SHA-256 digest. A release asset ID is not an Actions artifact ID.
3. Use the existing canonical updater only if it explicitly supports this identity and transport. Preserve its archive, provenance, digest, activation, health and rollback checks. Do not invent IDs or hand-install the release to bypass validation.
4. Run one concise live acceptance, then publish the same accepted release asset. No rebuild or repeat verification of unchanged bytes.

Use the configured GitHub MCP for supported hosted operations. Keep credentials in the existing vault. Never put credentials in documentation, asset URLs or logs. Do not delete unrelated artifacts, change billing, or publish an unaccepted candidate as a final release without authorization.

GitHub documents release assets separately from Actions artifact storage, with a per-file limit of 2 GiB: https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases

## Developer checkpoint: 2026-11-30

The owner requested documentation only if this delivery could not finish without another build. No further builds or runtime delivery changes are authorized by this checkpoint.

- Candidate version: `2.5.0`.
- Verified product source: `d421f14747b33be556ec602004c9d6c1a7f36db5`.
- Full verification: run `46467906852`, successful.
- Focused Guidance correlation/UI verification: runs `46467056876` and `46467656962`, successful. Storage regressions also passed in run `46466130138`.
- Build attempt: run `46468657229`; compilation and canonical package assembly succeeded, but Actions artifact upload failed because of storage quota.
- No published artifact ID/digest or retained deployable package is available from that attempt. Do not claim this candidate was deployed, accepted live or released.
- Last deployed version: `2.4.21`; left unchanged.

Developer's current workflow/release gate expects an Actions artifact identity. Its updater validates that identity for GitHub artifact API URLs; accepting another HTTPS URL alone does not establish release-asset provenance. A supported release-asset path must explicitly carry and validate release-asset identity through publication, deployment receipts and final release. That delivery implementation is not added by this documentation.

Resume only after the owner permits a new hosted build or a retained canonical package becomes available. If normal Actions storage is restored, prefer the existing path. If a release-asset fallback is implemented, keep one updater and one artifact authority, verify only the invalidated delivery gates, and follow the final exact-SHA delivery requirements. Do not silently build this older product SHA while claiming later skill/documentation changes are included.

The system delivery skill is release-owned and mandatory. This source update reaches all Developer models when packaged in a future release; it does not modify the installed runtime or existing leases. Machine-wide Codex policy can provide the same rule immediately without changing Developer binaries.

## Supported Developer implementation

The canonical dispatcher accepts `artifact_transport=actions|release-asset` for build and release. The default is unchanged. With `release-asset`, the hosted build wraps the same canonical package in one ZIP, uploads it to the draft version release and records the actual release asset ID/digest. Deployment uses the canonical updater with `--artifact-transport release-asset` and the exact authenticated GitHub asset API URL. The release gate checks the accepted asset against the successful exact-SHA build and draft provenance before publishing that same asset. No package is rebuilt at release.

The owner subsequently authorized finishing delivery, including the necessary hosted build. The checkpoint above records the earlier blocked attempt, not a permanent restriction on this later authorization.
