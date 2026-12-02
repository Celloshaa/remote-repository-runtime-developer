# HANDOFF_CURRENT — Developer 2.5.8 candidate

Date: 2026-12-01
Branch: `codex/linux-server`
Current released source version before implementation: `2.5.7`
Target candidate: `2.5.8`
Status: IMPLEMENTED — source is being frozen and verified pre-build; build remains unauthorized until full exact-SHA verification is green

This is the only current root handoff. A repository-wide filename search found no older root handoff documents to retain or delete.

## Goal

Implement exactly two improvements with the smallest functional change and no new subsystem:

1. Bidirectional same-Turn Live Guidance.
2. First-party owner outputs + static Preview routing.

Preserve all current Live Guidance, Artifact, Preview, history, deletion, live-refresh, and no-argument `get_preview()` behavior.

The delivery target for the next Turn is **successful isolated server staging of the exact GitHub-built candidate**. Stop there. Do not replace or update the currently running Developer until the owner explicitly asks.

## Read first

1. `HANDOFF_CURRENT.md`
2. `docs/live-guidance-bidirectional-turn-interactions-plan.md`
3. `docs/live-guidance-turn-ui-contract.html`
4. `docs/high-level-publish-preview-plan.md`
5. `docs/online-publish-discoverability-postmortem-2026-12-01.md`

Shrimp is the task-state authority:

- `c650c263-0d4a-4d15-a727-d98b514593fe` — Implement and verify bidirectional Live Guidance in place.
- `c9577027-7d8a-40cd-b22b-f68d80ee0813` — Implement and verify first-party owner outputs + static Preview routing.

Do not create another plan/task store.

## Architecture decisions already proven

### Live Guidance

Keep the existing `turn_guidance` authority.

Add only:

- `direction` with default `owner_to_model`;
- `review.owner_input_requests[{prompt}]`;
- optional `reply_to` on the existing owner Guidance POST.

Keep one Live Guidance thread inside the Turn. No Guidance repository tab. No second interaction table/tool/endpoint/realtime channel. No polling, queue, secret/input-mode lifecycle, or generic interaction framework.

Hard no-regression rule after `direction` exists:

- current owner→model helpers must explicitly operate only on `direction='owner_to_model'`:
  - `deliver_guidance`
  - `claimed_guidance`
  - `validate_guidance_answers`
  - `answer_guidance`
  - owner-message `guidance_payload`
  - owner-message claim inside finalization
- `model_to_owner` rows must never become `review.guidance_answers` obligations.
- history/UI read, Clear Guidance, and Turn deletion remain whole-thread operations across both directions.
- existing owner→model batching, exact-result replay, close-after-response, finalization race barrier, Turn isolation, deletion semantics, and live refresh must remain unchanged.

### Owner outputs / Preview

Reuse current authorities:

- top-level `manage_artifacts` for Artifact registration + exact Turn attribution;
- existing repository Artifact history/UI;
- existing `get_preview()`;
- existing `host_job`;
- existing `preview::list` / preview proxy / `public_url`.

Never add `publish_preview`, a second Artifact/Preview registry/proxy, capability card, repository scanner, output table, external-hosting integration, or directory publishing.

Always-visible model behavior:

- a file created primarily for the owner to read/view/download/use is registered as the current Turn Artifact through top-level `manage_artifacts`;
- source/tests/config/migrations/cache/temp working files are not Artifacts;
- ordinary "show it / put it online / give me a link / share it" intent uses Developer Artifact/Preview first;
- external hosting is explored only if the owner explicitly asks for external hosting.

For owner-facing HTML:

`create HTML → manage_artifacts(register, exact Turn) → get_preview(path) → return Preview public_url`

Do this in the same Turn without waiting for a second owner request.

Do not create a persistent Artifact↔Preview relationship field/table.

### get_preview compatibility

Preserve current no-argument behavior exactly:

`get_preview() → current live managed-app/browser previews`

Add only optional file `path` mode.

Do not redesign `preview::list`; GitNexus marked it CRITICAL and it remains the existing authority. Path mode only creates/reuses one managed target that the same list discovers.

Invocation classification must be argument-sensitive:

- `get_preview()` → read-only, same current fast path;
- `get_preview(path)` → mutating, enters existing repository preflight/work-claim guard.

Because the public MCP annotation is static, it must not falsely claim every invocation is read-only once path mode exists. Keep runtime no-argument behavior read-only even if the static annotation must become conservative.

Artifact descriptor/history code is also an existing CRITICAL path and must not be redesigned.

## Structural audit already completed

GitNexus was refreshed to the planning HEAD and was current across 434 files.

Relevant pre-change impact evidence:

- `append_guidance`: LOW / exact
- `result_guidance`: HIGH / exact — central `call_tool` path
- `finalize_turn_transaction`: LOW / exact
- `owner_guidance_send_route`: HIGH / exact
- UI `repositoryGuidance`: LOW / exact
- `repository_artifact_value`: CRITICAL / exact — leave unchanged
- `preview::list`: CRITICAL / exact — leave unchanged
- `execute_native`: LOW / exact
- `host_job::start`: LOW but lower-bound because GitNexus could not type two call sites; source was cross-checked

Do not repeatedly rerun graph analysis while editing. Check readiness once at start if HEAD changed materially, then do one post-edit diff/impact pass for the completed batch.

## Fast implementation sequence

1. Open the repository and read the five files above.
2. Confirm both Shrimp tasks are still pending and no unrelated dirty work exists.
3. Implement both bounded tasks back-to-back before broad verification unless a concrete blocker requires an early hosted gate.
4. Keep current authorities in place; additions are branches/fields, not replacements.
5. Run only cheap local source/diff sanitation.
6. Run one post-edit GitNexus change/impact pass.
7. During iteration, use only the smallest invalidated GitHub-hosted verify scopes:
   - `generated` for CONTRACT/generated-source drift;
   - `runner` for Runner/history/runtime behavior;
   - `ingress-ui` for owner HTTP/UI behavior.
   Do not run full verify after every fix. Rerun only the failed scope/filter.
8. When both tasks are stable, finalize candidate version `2.5.8` and generated/version authorities.
9. Publish/freeze one exact SHA on `codex/linux-server`.
10. Run exactly one full `Developer delivery` verify for that SHA.
11. Only after full verify succeeds, run exactly one canonical `Developer delivery` build for the same SHA using the normal Actions artifact transport unless a real storage blocker requires the repository-supported fallback.
12. Record:
   - exact source SHA
   - full verify run ID
   - build run ID
   - artifact ID
   - artifact digest

## Isolated server staging — required stop point

Do not invoke `desktop/packaging/linux/update-release.py` before owner approval. Its normal path activates the candidate, stops/starts the service, and changes `/opt/developer/current`.

Instead, stage the exact GitHub-built artifact without replacing production:

1. Download the exact canonical build artifact identified above.
2. Verify its GitHub artifact digest and package provenance/source SHA.
3. Unpack it under a separate staging root, e.g. `/var/lib/developer/staging/<SHA>/`.
4. Use the candidate binary itself with a separate absolute config directory under that staging root.
5. Initialize only that staging config using a valid staging slug, an unused `127.0.0.1:<port>` listener, and a non-production HTTPS origin value.
6. Configure the candidate's bundled Linux components into that staging config using the hashes/provenance from the same package.
7. Start the candidate directly with `developer serve --config-dir <stage-config>` as an isolated managed process. Do not install/replace the systemd unit and do not touch `/opt/developer/current`.
8. Use a disposable staging repository/project; do not mutate the real Developer repository during acceptance.

Focused staging acceptance:

### Live Guidance
- existing owner→model send/batch/reply/close behavior still works;
- model→owner request appears in the same Turn thread;
- owner reply returns to the model exactly once;
- legacy `guidance_answers` does not consume model→owner rows;
- pending owner input blocks final completion and resumes through the existing notifier;
- Clear/delete/Turn isolation still work.

### Artifact / Preview
- owner-facing output registers as the exact Turn Artifact;
- owner-facing HTML registers and immediately receives `get_preview(path)`;
- `get_preview()` still returns the existing live preview set unchanged;
- `get_preview(path)` starts/reuses one managed viewer;
- HTML local preview renders, including same-folder relative assets;
- Artifact history/descriptors/remove/source-Turn behavior is unchanged;
- Preview UI still shows Browser tabs, Local hosts, and Artifacts with existing actions.

Run one concise staging health/acceptance pass only. Stop the isolated candidate after acceptance or leave it explicitly stopped with the staging receipt preserved.

## HARD STOP

When all of the following are true:

- both Shrimp tasks verified;
- exact SHA frozen;
- one full hosted verify green;
- one canonical GitHub build green;
- artifact ID/digest recorded;
- exact built artifact staged on the server;
- isolated staging acceptance green;

**STOP and report to the owner.**

Do not:

- run `update-release.py`;
- change `/opt/developer/current`;
- stop/restart the current Developer service;
- promote production Worker/UI;
- dispatch `mode=release`;
- advance `main`;
- publish/finalize a GitHub Release;
- delete the currently accepted release.

The owner will use the currently running Developer to authorize the final replacement/update separately.

## Final report required at staging stop

Return only concrete evidence:

- version
- source SHA
- changed architecture summary
- targeted hosted gates used during iteration
- full verify run ID
- build run ID
- artifact ID + digest
- isolated staging path/listener
- staging acceptance results for both features
- confirmation that current Developer was not replaced or restarted
- exact next action: owner-approved activation/update

## Start prompt

Use Developer on the `developer` repository. Read `HANDOFF_CURRENT.md` and the two canonical plan docs first, then execute the two pending Shrimp tasks exactly as written. Keep the implementation minimal and preserve all current behavior. Proceed through targeted GitHub verification, version `2.5.8`, one exact-SHA full verify, one canonical GitHub build, and isolated server staging acceptance of that exact artifact. Stop before `update-release.py`, production activation, release mode, or replacing the currently running Developer.
