# Developer Current Handoff

## Canonical continuation point

Repository: `developer`
Development branch: `codex/linux-server`
Release branch: `main`
Canonical Shrimp task: `7352cae4-7525-4dc1-ae88-e4d692c61531`

This is the only text handoff. Do not create a parallel handoff or implementation plan.

## Objective

Finish Developer 2.4.19 with one simple, rollback-safe release path for the three production surfaces:

- Linux Runner/backend;
- shared Cloudflare Worker;
- hosted UI assets carried by that Worker version.

Do not generalize other repositories in this task. Generic skill/policy work for other repos is separate.

## Validated release architecture

The end-to-end boundary is now fixed:

1. Development changes publish to `codex/linux-server`; routine publication does not start executable CI.
2. During iteration, run only the smallest invalidated GitHub-hosted verify scope.
3. Freeze the final exact SHA.
4. Run exactly one `verify_scope=full`.
5. Build exactly one canonical artifact for that SHA. It contains the Linux release plus the exact Worker/UI online surface.
6. Target-side updater, supervised by a transient root systemd unit through the localhost-only root SSH bridge, downloads/verifies the exact artifact.
7. Stage the Linux release side-by-side under `/opt/developer/releases/<sha>`; current production stays unchanged.
8. Stage the hosted candidate with Cloudflare **Worker Version Upload**, not Script Upload. Uploading the version must not change production traffic. Capture both candidate version ID and currently deployed previous version ID.
9. Only after both candidates are ready:
   - atomically promote Runner; restart; run the existing health/model-access probe;
   - if Runner fails, restore previous Runner; Cloudflare production was never changed;
   - if Runner is healthy, create an explicit Cloudflare Deployment sending 100% traffic to the staged candidate Worker/UI version.
10. Run one production live-acceptance pass.
11. If hosted promotion/acceptance fails after the candidate became active, deploy the captured previous Worker version back to 100%, then restore the previous Runner. Do not intentionally leave split-version production.
12. Final GitHub Release/tag publication is a separate explicit owner action after production acceptance. The Linux deployment does not advance `main` or create a tag.
13. Retention:
   - Linux: active + previous;
   - Cloudflare: native version retention/rollback; no extra store;
   - GitHub canonical artifacts: current accepted + previous accepted production artifact; delete older/superseded canonical artifacts after acceptance.

No local blue/green Runner, no second updater, no SSH from GitHub Actions, no self-hosted Actions, no server build/test/package, no mandatory Cloudflare Preview, and no GitHub Release duplicate of the artifact bytes.

Cloudflare Version URLs are optional narrow diagnostics only; they are not a mandatory release gate.

## Why this is the chosen path

- GitHub Actions remains the compute authority for verification/build/package.
- The production host already has a localhost-only root control bridge independent of the Runner, so deployment survives the Runner restart without introducing public SSH, server credentials in GitHub, or a self-hosted Actions runner.
- Cloudflare natively separates Worker Version upload from Deployment. A Worker version carries code, static assets, bindings, and compatibility settings; production traffic does not move until an explicit Deployment.
- Cloudflare natively retains recent/deployed versions and supports rollback to a previous Worker version, so no custom hosted rollback store is needed.
- The single Runner architecture may have a short controlled restart. Zero-request-loss local blue/green would add disproportionate complexity and is intentionally out of scope.

## Current exact state

Current clean/published development HEAD:

`c093008eaf3b6bc0241a95caa56f0f47d3d9d3db`

`origin/codex/linux-server` matches that SHA. Worktree was clean when this handoff was prepared.

`v2.4.19` does **not** exist yet.

Existing successful evidence on `c093008...`:

- targeted Linux updater verify: run `46243124680`;
- targeted ingress/UI verify: run `46243131713`;
- targeted Runner verify: run `46243258140`;
- full verify: run `46243502512`;
- canonical build: run `46243744822`;
- artifact ID: `15303576928`;
- artifact digest: `sha256:1d2be3cd226d15eff75d12a5671ac0663fdbb0168f5325e39867812eb9fa3a1a`.

Important: that artifact becomes obsolete as soon as the remaining deployer/updater/workflow source is changed. Do not release it. Do not repeat its already-green tests before the new implementation invalidates them.

Current remaining defects are architectural, not product-feature defects:

1. `deploy-online-surface.py` still uses immediate Script Upload `PUT /workers/scripts/{service}`, so Worker/UI cannot be staged separately from production.
2. `update-release.py` currently activates the new Runner before hosted reconciliation and can leave Runner-new / Worker+UI-old if hosted promotion fails.
3. `.github/workflows/developer-delivery.yml` currently advances `main` and creates final tag/release metadata before production deployment/live acceptance.

## Next chat: implementation order

Do not re-plan. Implement this bounded batch in this order:

1. Refactor `desktop/packaging/linux/deploy-online-surface.py`:
   - add stage operation using `POST /accounts/{account}/workers/scripts/{service}/versions`;
   - preserve the existing binding/asset/compatibility/release-digest safeguards;
   - record candidate version ID and previous deployed version ID;
   - add explicit promote operation using Worker Deployments at 100% candidate;
   - add rollback operation using 100% previous version.
2. Update `desktop/packaging/linux/update-release.py`:
   - download/verify/stage exact artifact;
   - stage hosted Worker/UI candidate before any production switch;
   - promote Runner + health;
   - promote hosted candidate;
   - preserve previous local + hosted identities until final acceptance;
   - never intentionally finish in split-version state.
3. Update only the focused Python tests for those semantics.
4. Update `.github/workflows/developer-delivery.yml` so `mode=release` is final publication/cleanup only, invoked after deployed acceptance; it must not rebuild or deploy.
5. Cheap non-executable sanitation only.
6. Publish the source-changing Turn to `codex/linux-server`.
7. Hosted verification cadence:
   - one targeted `verify_scope=linux-updater`;
   - add another targeted scope only if its source was actually changed and the full verify would otherwise be speculative;
   - on failure rerun only the failed/invalidated scope;
   - then exactly one `verify_scope=full`;
   - exactly one canonical build.
8. Deploy that exact artifact through one transient root systemd unit. No rebuild/test on target.
9. Run one live acceptance pass on production: exact Runner/source identity, Worker/UI release identity, Browser same-session, Preview lifecycle, Turn UI, permanent GitHub MCP/model access.
10. If acceptance is green, invoke `mode=release` once to publish main/tag/GitHub Release and clean old canonical Actions artifacts.
11. Mark the Shrimp task complete only after final published/deployed identities are recorded.

## Verification discipline

Do not:

- run full verification after each fix;
- rebuild after release/deployment;
- rerun unrelated Runner/UI/updater suites;
- clean caches speculatively;
- add arbitrary workflow timeouts;
- repeatedly poll unchanged GitHub jobs instead of diagnosing abnormal progress;
- add temporary production infrastructure just to obtain another gate.

Use the cheapest hosted gate that can falsify the changed deployment logic, then one final full gate.

## Control-access invariant

The deployment controller runs as a transient root-owned systemd unit launched through the existing localhost-only root SSH bridge. The bridge and ingress are independent of `developer@instance.service`. Shared MCP negotiation and control stay at Edge. Repository tools remain Runner-owned and resume with a new lease for the same repository and conversation.

The Linux package builds the shared Server Worker entry point. The updater resolves the public Worker Route and keeps its D1 owner-selection database and legacy Windows service bindings. The legacy custom-domain Worker stays a separate service.

Read the active release from `/opt/developer/current/release.json`. Installation metadata identifies the instance. If a promotion, restart, or rollback times out, inspect the existing updater unit and journal, active release, and deployed Worker version before retrying. An unauthenticated Cloudflare Access challenge is expected. Verify application health with an authenticated probe.

The existing persistent Chrome runs in its own transient systemd unit. Restarting the Runner closes current transport connections, but the same Chrome targets and saved preview registrations remain available when it returns. Closing a viewer leaves Chrome running. Rollback restores the retained Cloudflare Worker version before switching the Runner, and uses the previous release metadata to configure its components. An older package may have no online-surface directory.
