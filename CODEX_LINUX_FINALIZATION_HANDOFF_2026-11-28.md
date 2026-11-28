# Codex Linux Finalization Fast-Lane Handoff - 2026-11-28

## Authority

Shrimp is the only task-state / implementation-plan authority.

- Task: `29a30957-c3b3-4816-8ca6-133975fbe043`
- Current name: `Finish Linux now - one hosted gate, one deploy, three live checks`

Read that task first. Do not create another plan. This file is only the concise execution map.

## Goal

Finish Linux 2.4.15 in this turn as fast as safely possible. Linux only. Stop when Linux is final. **Do not do Windows work in this turn.**

## Verified starting state

- Linux branch: `codex/linux-server`
- Current remote head at handoff audit: `e33658aa86a6ed6d2166ea066fccda6f7404c598`
- Deployed baseline used for diff: `eab03435293b880a9a1ec5a65ad6f301c6e5a95b`
- Before Browser-preview work, only these files differ from deployed baseline:
  - `desktop/packaging/linux/install.sh`
  - `runner/src/native.rs`
  - `runner/src/projects.rs`
- Existing residual fixes in that diff:
  - artifact registration auto-generates a stable id when omitted;
  - Turn-document publication uses Developer Git credentials and internal author/committer identity without mutating repo config;
  - Linux installer provisions Google Chrome Stable when missing.
- IMPORTANT: `runner/src/native.rs` currently contains at least two mojibake/encoding corruptions in the changed diff, including the preview ellipsis and history separator. Fix **all** mojibake in changed scope before the single push. Do not fix one at a time through repeated CI failures.
- Live Linux proof: the persistent Developer Browser opens the real Google sign-in page, but the currently deployed `get_preview` is app-only. `get_preview {}` returns `kind: app_previews` with an empty `previews` array while the Google tab is open. Browser-as-preview is not implemented yet.

## One source batch only

Complete one bounded batch and nothing else:

1. Fix all mojibake/encoding corruption in changed scope.
2. Preserve/finalize the three residual fixes above.
3. Put this rule near the top of the shared `efficient-continuous-delivery` guidance:

   > If a repository has a valid hosted/CI path for verification or build, any command that performs tests, compilation, build, packaging, or toolchain compilation must run there. Local execution is limited to cheap non-compiling sanitation. If a local check unexpectedly requires a compiler/toolchain or begins compiling, stop it and move that gate to the hosted workflow. Exception only when no valid hosted path exists or the user explicitly requires local execution.

4. Extend the EXISTING preview abstraction so it supports two target kinds under the same product capability:
   - managed localhost app/listener;
   - exact existing persistent Browser tab/target.
5. Add only the minimal schema/model wording needed so agents automatically use preview when the owner asks to show/open/put online something or needs to interact with the current Browser.

### Browser-preview invariants

Browser preview must reuse the existing preview/public URL system:

- same preview capability;
- same routing / Cloudflare Access boundary;
- same URL family, preferably `p-<id>.developer.7x0.ir`;
- same lifecycle / revocation / expiry model;
- same running Chrome process;
- same persistent profile/session;
- exact same tab/target.

Do NOT create a second browser-live subsystem, second tunnel/routing stack, second Access policy, second URL family, second browser/profile, raw public CDP/debugger endpoint, screenshot-only product behavior, or Google-specific one-off helper.


## Start here - known implementation touchpoints

Do not spend time rediscovering the preview architecture. Start with these files:

- `runner/src/preview.rs` - current `get_preview` result construction; currently emits `app_previews` / `local_app` only.
- `runner/src/runtime.rs` - `get_preview` dispatch and argument behavior.
- `runner/src/contract.rs` - canonical preview/Browser schema and model-facing descriptions.
- `edge/src/preview.ts` - existing public preview routing and Cloudflare Access boundary; extend/reuse, do not duplicate.
- `runner/src/linux_browser.rs` - persistent Linux Browser/profile/session/target ownership.

Existing residual files to preserve/finalize:

- `runner/src/native.rs`
- `runner/src/projects.rs`
- `desktop/packaging/linux/install.sh`
- `skills/efficient-continuous-delivery/SKILL.md`

Use repository-owned contract generation if `CONTRACT.json` or generated types need refresh. Do not hand-edit generated catalogs as a second source of truth.

## Verification discipline

Local checks: cheap non-compiling sanitation only.

Allowed examples:
- `git diff --check`;
- textual mojibake scan over changed scope;
- non-compiling syntax/generated consistency checks.

Forbidden locally when hosted CI exists:
- `cargo test`;
- `cargo check`;
- `cargo build`;
- local package/build;
- activating a compiler/toolchain merely for verification.

Then:

1. Push the complete source batch **once**.
2. Run/observe **one** GitHub Linux native verification for that exact SHA.
3. If it fails, read the exact hosted failure, patch only that cause, and rerun only that failed hosted gate.
4. When green, run only the exact-SHA component preparation/package steps actually required for the Linux package.
5. Deploy/promote that exact verified artifact **once**. Do not rebuild on the host.

## Final live acceptance - exactly three checks

Do not run broad suites. Run only A/B/C:

### A. Existing app preview regression

One tiny managed localhost app -> existing preview mechanism -> real public owner URL works.

Purpose: prove the Browser extension did not break normal app preview.

### B. Residual backend fixes in one fresh Turn

On one fresh Linux test repository, in one scenario:

- register one Turn-linked artifact **without supplying `id`**;
- finalize/close the Turn;
- publication/push succeeds.

Purpose: prove artifact auto-id + Turn Git publication auth/identity together.

### C. Persistent Browser preview + Google authentication

Using the existing persistent Linux Developer Browser:

1. Open the real Google sign-in page.
2. Use the SAME preview capability to obtain an owner URL for that exact Browser tab/target.
3. Owner opens that URL from another PC and interacts with the same tab/profile to complete sign-in without sending credentials through model chat.
4. Model resumes on the same tab/profile.
5. `myaccount.google.com` is authenticated.
6. Perform one authenticated Google operation.
7. Restart/reopen the managed Browser once and prove authentication persists.
8. Confirm the owner preview URL is revocable/expiring and raw CDP is not exposed.

## Explicitly skip in this turn

Unless A/B/C exposes a real regression, do NOT run:

- `open_ephemeral_workspace` retest;
- Handoff suite;
- log/file CRUD suite;
- owner UI history rendering checks;
- separate Runner reconnect/affinity tests;
- GitNexus reindex for confidence;
- broad Browser suite;
- fresh VM/fresh-host acceptance;
- Windows regression/build/update;
- release/version workflow modes;
- any second migration/live-view project;
- any confidence-only rerun.

Prior PASS evidence for untouched capabilities remains authoritative.

## Done

If A/B/C pass:

- record final Linux source SHA;
- hosted native/component/package run IDs actually used;
- final artifact ID + digest;
- deployed Linux binary/source identity;
- one-line PASS evidence for A, B and C;
- mark Shrimp task complete;
- declare Linux final;
- STOP.

Do not stop at source-complete, CI-green, or package-created. Finish deployment and A/B/C in the same effort.
