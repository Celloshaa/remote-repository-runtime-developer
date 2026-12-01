# Incident: Online-document publication bypassed Developer Preview

Date: 2026-12-01  
Repository: `remote-repository-runtime-developer`  
Branch during analysis: `codex/linux-server`  
Developer Conversation: `812bf697-6454-4684-bdaa-2f7d81d88a17`  
Developer Turn: `5a9064ae-15e3-4c17-9d5d-650e974cf7e6`  
Status: design/postmortem only; no feature implementation in this incident analysis.

## 1. Executive summary

The owner asked, in Persian:

> سند رو انلاین کن ببینم لینکشو بده

Meaning: make the existing HTML design document viewable online and return the link.

The assistant correctly preserved the intent in the Developer Turn prompt:

> Publish the existing docs/live-guidance-turn-ui-contract.html online at a public URL so the owner can view it. Reuse the repository's existing public hosting/preview path if possible; do not create unnecessary parallel infrastructure. Return the public URL and verify it loads. Do not change the feature implementation.

Despite that, the first implementation action did **not** inspect Developer's Preview/Sharing capabilities. It immediately descended into repository hosting infrastructure: Git remotes, GitHub Pages, Cloudflare Worker config, Wrangler availability, credentials, and Cloudflare API metadata.

That was the wrong abstraction boundary.

The current Developer runtime already has the needed backend:

`managed localhost job → get_preview → canonical preview URL`

When this path was finally tested, it required only two runtime operations.

The incident therefore was **not caused by missing preview infrastructure**. It was caused by:

1. a model procedure failure: capability discovery was skipped before infrastructure probing;
2. a product discoverability failure: Preview/Sharing is absent from eager capability cards;
3. a tool-composition gap: `manage_execution` does not explain that managed localhost HTTP listeners automatically become `get_preview` targets;
4. an API affordance gap: `get_preview` can only list existing targets and cannot accept a file path, so the model must infer a two-tool composition;
5. an access-semantics gap: the returned field is named `public_url`, but the proof URL redirected the current Developer Browser to a Cloudflare login challenge.

## 2. What the correct path already is

### Runtime authority

`runner/src/preview.rs:1-2`:

- managed Linux app preview ownership is derived from live managed jobs and socket inodes;
- there is no port scan, arbitrary public upstream, registration database, or alternate backend.

`runner/src/preview.rs:417-438`:

- owned listeners are checked for HTTP readiness;
- a stable preview ID is assigned;
- the canonical public origin is generated;
- the result contains `kind=local_app`, `public_url`, `local_url`, `state`, `job`, and `title`.

### Tool contract

`CONTRACT.json:1931-2012` defines `get_preview`.

Its description explicitly states:

- each live managed localhost app/browser gets one canonical tracked preview;
- the same logical target reuses the same ID/link;
- use the returned `public_url`;
- **no URL construction, DNS setup, or alternate hosting is needed**.

This is the exact abstraction that should have been used before GitHub/Cloudflare investigation.

## 3. Exact incident timeline

### User intent

Chat prompt:

`سند رو انلاین کن ببینم لینکشو بده`

The assistant then opened the Developer repository with the equivalent persisted Turn prompt shown in section 1.

### Wrong path

| Turn ordinal | Event | What happened | Assessment |
|---:|---|---|---|
| 0 | `request:9e7dd622d1f0f77f287726c568a8b90b3ecccc11a8f3d618658d758613d319b1` | Shell inspected Git remotes, GitHub Pages workflows, and Cloudflare config. | **First wrong turn.** Capability discovery had not happened. |
| 2 | `request:e545e36190eb18b8e10d9886616cc735f5126fb5ed3e8398cc59b1b5d7a1c34c` | Discovered GitHub repository metadata tools. | Continued at infrastructure/provider layer. |
| 6 | `request:576094e9186f54bc7d24bbc022e9ad707234912bff2fea0569efde42620131f0` | Queried GitHub repository metadata and confirmed the repo is private/no Pages. | Useful fact, but unnecessary for the owner intent. |
| 8 | `request:c2a599bf1dbb9ad1470776677ab7b0e752bdb2f34815887e9d368dc9a0e8f9d4` | Inspected `edge/wrangler.jsonc`. | Continued provider-specific investigation. |
| 10 | `request:c07325f25075118dca2acaed04dbd78a86cd4eef0f4085f8b816f52c6cd04d1d` | Probed Wrangler/token availability. | Unnecessary infrastructure work. |
| 12 | `request:a824ad90b61d5986158fd54e7e1b5e78c1143e3cbdb571c0ae57606124e45a37` | Located Cloudflare owner credential by filename. | Escalated further below Developer abstraction. |
| 14 | `request:30f7832d10f478f45af8d8e581679bd730ec26beb12352a8e4d4428af6aa4355` | Inspected credential structure without exposing its value. | Still unnecessary for the requested task. |
| 16 | `request:599b0b44e6ea7c20aceb8ee3513bd7d9470801d9bf8fbc2e34963cb392519b5a` | Queried Cloudflare zone metadata using the existing owner credential. | Last step before the owner stopped the path. No hosting mutation occurred. |

No Cloudflare/GitHub hosting mutation was performed, but the task had already consumed multiple tool calls and crossed an unnecessary credential/provider boundary.

### The decisive counter-evidence

After the owner stopped the path, the assistant finally queried Developer capabilities using the actual intent:

| Turn ordinal | Event | Result |
|---:|---|---|
| 19 | `request:54d59054ad02c2ccd64e06c1987ee58065806fac0eb4d015c5529155c0905e06` | `discover_tools("publish file online public URL preview expose host artifact static document share online")` ranked **`get_preview` first**. |
| 21 | `request:70c65c835746a14e5d17ae494361eca3feef8e32f481ef772276258f219ff252` | Full Developer-native catalog showed only 10 native tools; `get_preview` is the canonical preview surface. |
| 23 | `request:98807406d05f1591eb0deda876698d1a28493e323de6977d8e03908d1648a0fd` | Exact `get_preview` descriptor stated that no URL construction, DNS setup, or alternate hosting is needed. |

This proves semantic discovery itself was capable of finding the correct product abstraction if it had been used at the beginning.

## 4. Positive-control proof of the correct path

The existing HTML was copied to a temporary runtime-only `index.html`; repository source was not changed.

| Turn ordinal | Event | Result |
|---:|---|---|
| 37 | `request:09e8476094e7b94050d2404eee73a4a3559833f3e3802e43bc2c6743d25df525` | `manage_execution` started one managed localhost static document job on port 8899. |
| 39 | `request:c270159f1802fd02ec6b5c4db7d265b879b8434d67b8a6ab31454a0a01251aed` | `get_preview` automatically discovered that managed listener and returned preview ID `6092369bb2eb40ddb8843c1d47d51641` and canonical viewer URL `https://p-6092369bb2eb40ddb8843c1d47d51641.developer.7x0.ir/`. |
| 41 | `request:d608dd5adaba508229be7bbd352189ca1999b77a4136b94dd66d5be5f7b88814` | Browser verification attempted the exact URL; the current Developer Browser was redirected to a Cloudflare login challenge. |

The important result is the difference in abstraction cost:

**Wrong path:** Git/GitHub/Cloudflare config/credential/API investigation.

**Correct runtime path:** one managed local viewer + one `get_preview` call.

## 5. Why Artifact online_url is not the same thing

Developer does have remote artifact content URLs.

`runner/src/native.rs:1187-1201` adds `local_url` and `online_url` for registered artifact files when content is available.

However HTML artifacts are intentionally not rendered inline:

- `runner/src/server.rs:3028-3037` classifies HTML as `text/html` but `inline_safe=false`;
- `runner/src/server.rs:3107-3114` adds `Content-Disposition: attachment` whenever content is not inline-safe;
- `runner/src/server.rs:4726-4735` explicitly tests that an HTML artifact returns `Content-Disposition: attachment`.

Therefore for an owner asking to **view an HTML design online**, managed Preview is the correct existing authority.

The model should not need to know these MIME/security details. A high-level publication tool should choose the correct internal route.

## 6. Root-cause analysis

### RC-1 — model procedure failure

The model did not follow the best abstraction-first sequence.

The correct first question was:

> What Developer-native capability maps to “online/share/give me a link/preview”?

Instead, the first repository action was infrastructure inspection.

A single `discover_tools` query with that intent later found `get_preview` immediately.

This is a model/procedure failure even with the current product.

### RC-2 — no eager Preview & Sharing capability

Current top-level Developer `capabilities()` returns cards for:

- Runner Memory
- Browser
- Execution
- Terminals
- Files
- Code Intelligence
- Shrimp
- Skills
- Projects & Workspaces
- Integrations & MCP
- Repository History & Artifacts
- Owner Operations

There is **no Preview / Sharing / Online Publication capability card**.

The same omission is visible in `CONTRACT.json:93-112`.

So the high-level product affordance is not present in the eager mental model supplied to the assistant.

### RC-3 — hidden cross-tool composition

The exact `manage_execution` descriptor says it owns durable Runner-local asynchronous work and managed jobs.

It does **not** say:

> If this managed job opens an HTTP localhost listener, it automatically becomes a canonical `get_preview` target.

That relationship exists in source but not in the tool contract.

The model therefore has to infer a non-obvious composition:

`manage_execution(run HTTP server) → get_preview`

This is avoidable product complexity.

### RC-4 — `get_preview` is retrieval-shaped, not task-shaped

`get_preview` is excellent once a live target already exists.

But the owner's task began with a **file path**, not a live app.

`get_preview` accepts no path and cannot create the target.

The model must know how to transform a document into a managed local app first.

A high-level tool should accept the source directly.

### RC-5 — tool name does not mirror owner language

Owner language:

- online this
- give me a link
- share this
- preview this HTML
- let me view it

Current tool name:

- `get_preview`

Semantic discovery can bridge that gap when called, but eager routing does not.

A task-shaped tool such as `publish_preview` makes the affordance explicit.

### RC-6 — ambiguous `public_url` semantics

The proof URL was returned as `public_url`, but opening it in the current Developer Browser redirected to a Cloudflare login challenge.

There are only two coherent product contracts:

1. previews are truly public/anonymous, in which case the edge behavior must be fixed and verified; or
2. previews are owner-authenticated, in which case the descriptor must say so explicitly and should not imply anonymous public access.

This was not the original cause of the infrastructure detour, but it is a contract-quality defect exposed by the proof.

## 7. What should have happened

For the original prompt, the ideal current-model path should have been:

1. open the repository;
2. inspect Developer capability routing or call:
   `discover_tools("online document share preview give me a link")`;
3. recognize Preview as the canonical authority;
4. because the source is an HTML file, create one managed local static viewer;
5. call `get_preview`;
6. verify the returned viewer access semantics;
7. return the link.

No GitHub Pages discovery.

No Cloudflare Worker inspection.

No credential lookup.

No DNS.

No provider API.

## 8. Experience / durable product lesson

### Abstraction-first rule

When the owner asks to:

- put a local output online;
- share it;
- give a link;
- preview/view HTML;
- open a local app externally;
- show a Browser target;

the model must first use Developer's **Preview & Sharing** product surface.

External hosting/provider infrastructure is considered only when the owner explicitly asks to configure hosting infrastructure or when Developer's canonical preview capability reports that it cannot satisfy the request.

### Why this must live in Developer, not only in model memory

Relying on “the model should remember” is insufficient.

This failure happened despite the backend already existing.

The fix must be encoded in:

- eager capability cards;
- tool naming/schema descriptions;
- semantic discovery;
- bootstrap/open_repository routing instructions;
- regression tests.

## 9. Source references

### Preview runtime

- `runner/src/preview.rs:1-2` — preview ownership from live managed jobs/socket inodes; no alternate backend.
- `runner/src/preview.rs:417-438` — HTTP-ready managed listeners become canonical previews with stable ID, `public_url`, `local_url`, job and state.

### Tool contract

- `CONTRACT.json:1931-2012` — `get_preview` schema and explicit “no URL construction, DNS setup or alternate hosting” semantics.
- Current exact `manage_execution` descriptor observed at `request:d70654d67639833f2920f24d6389f524dcbd99f0b7832bb611be539be375735a` — durable-job lifecycle is documented, but its preview relationship is not.

### Capability discoverability

- `CONTRACT.json:93-112` — eager capability cards; no Preview/Sharing card.
- Direct `capabilities()` result during this analysis confirmed the same omission.

### Artifact remote access

- `runner/src/native.rs:1187-1201` — registered artifact `local_url` / `online_url`.
- `runner/src/server.rs:3028-3037` — HTML content classified non-inline-safe.
- `runner/src/server.rs:3107-3114` — non-inline-safe content forced to attachment.
- `runner/src/server.rs:4726-4735` — HTML attachment behavior tested.

## 10. Corrective-plan authority

The implementation plan is recorded separately in:

`docs/high-level-publish-preview-plan.md`

Canonical Shrimp remediation tasks:

1. `c9577027-7d8a-40cd-b22b-f68d80ee0813` — Add high-level `publish_preview` orchestration.
2. `048339b5-408c-45a2-ad2e-84aa75feef86` — Make Preview and Sharing discoverable and truthful.
3. `2c82c7a5-bb23-4288-aa8b-ad4f7f4d2ad3` — Add online-publish regression and hosted verification.

These tasks are appended to, not substituted for, the existing Live Guidance implementation plan.
