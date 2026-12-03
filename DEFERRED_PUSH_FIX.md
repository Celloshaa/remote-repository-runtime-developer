# Stable Baseline and Deferred Push Fix

## Current stable baseline

Use the currently deployed Developer release as the operational baseline until the deferred Push ingress issue is fixed.

- Source SHA: `df97c3187ef51b19986a1d23bd3f4627561df558`
- Focused ingress/UI/PWA/Push verification: GitHub Actions run `46966823171` — success
- Full verification: GitHub Actions run `46967132437` — success
- Build run: `46968471212` — success
- Retained Actions artifact: `15654792944`
- Artifact digest: `sha256:ed295f50e4636f6a3de31f6f8d7d392e34104c1432e8cddf3ea9975151ef803b`
- Active release path: `/opt/developer/releases/df97c3187ef51b19986a1d23bd3f4627561df558`
- Public origin: `https://developer.7x0.ir`

The updater receipt confirms the Runner and online Worker/UI were promoted from this exact SHA and both Developer services were active after deployment.

## Deferred issue: live Push ingress

Do not destabilize the current release to address this immediately. Resume this issue in a later development cycle.

The exact Cloudflare Access application exists for:

`developer.7x0.ir/r/developer/push/event`

Observed Access state:

- Application: `Repository Runtime Push developer`
- Type: `self_hosted`
- Policy: `Developer machine credential`
- Decision: `bypass`
- Include: everyone

However hosted live acceptance still fails:

- GitHub Actions run: `46971631965`
- Job: `verify-push-live`
- Failed step: `Verify live Push ingress boundary`
- Observed result: HTTP `403` with no expected Worker JSON error body.
- Exact failure: `Push ingress did not reach Worker transport-token validation (status=403, error=None)`

This proves the external request is still being rejected before the Worker transport-token validation path.

## Next work

When this issue is resumed:

1. Trace which Cloudflare Access/routing rule is producing the non-Worker 403 for the exact `/r/developer/push/event` path.
2. Fix the rule/application matching or precedence using the existing canonical Access authority; do not add a parallel auth path.
3. Rerun `verify_scope=push-live` until GitHub reaches Worker transport-token validation.
4. Then perform real Android closed-app notification acceptance for the important semantic events.
5. Keep the current stable release unchanged until the new candidate passes the same exact-SHA focused/full verification and post-deploy acceptance gates.

## Repository hygiene

This file is the single deferred-work/status document for this issue. Historical handoffs, audits, implementation prompts, evidence dumps and tooling follow-up notes should not be reintroduced into the repository.
