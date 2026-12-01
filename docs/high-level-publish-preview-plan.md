# High-level `publish_preview` capability — implementation plan

Status: DESIGN ONLY — no feature implementation in this Turn  
Repository: `remote-repository-runtime-developer`  
Related incident: `docs/online-publish-discoverability-postmortem-2026-12-01.md`

## 1. Goal

Make owner intents such as:

- “put this online”
- “give me a link”
- “share this document”
- “preview this HTML”
- “let me open this local output”
- “show this app/browser preview”

resolve immediately to Developer's canonical Preview/Sharing capability.

The model must not need to reason about:

- Cloudflare;
- DNS;
- GitHub Pages;
- reverse proxies;
- ports;
- Python HTTP servers;
- artifact MIME safety;
- preview subdomain construction.

Those are implementation details below the product abstraction.

## 2. Non-goals

Do not create:

- a second preview proxy;
- a second preview registry;
- a new hosting provider;
- a Cloudflare API publication flow;
- GitHub Pages automation;
- arbitrary tunnels;
- a new artifact store;
- a public arbitrary-upstream proxy;
- another background polling system.

Existing authorities remain:

- `manage_execution` for durable Runner-local jobs;
- `runner/src/preview.rs` for canonical managed-app/browser previews;
- `get_preview` for existing live preview descriptors;
- `manage_artifacts` / repository artifact history for durable evidence/files;
- Preview UI for owner-side preview management.

## 3. Why a new high-level tool is justified

Current primitives are individually correct but task composition is hidden.

For an HTML file, the current model must infer:

```text
file path
  ↓
create a managed localhost HTTP server
  ↓
ensure it is owned by a manage_execution job
  ↓
call get_preview
  ↓
select the matching local_app descriptor
  ↓
return public_url
```

This relationship is not stated in `manage_execution`.

`get_preview` cannot accept a file path.

HTML artifact `online_url` is download-only by design.

Therefore a thin task-shaped wrapper eliminates accidental infrastructure work without duplicating backend functionality.

## 4. Proposed native tool

Name:

`publish_preview`

It should be a leased Developer-native tool discoverable through `discover_tools`.

### Tool description — normative wording

> Make an existing repository/workspace file or directory viewable through Developer's canonical Preview infrastructure and return its viewer link. Use this first for owner requests such as “put this online”, “give me a link”, “share this”, “preview this HTML”, or “let me view this local output”. This tool reuses Developer-managed local execution and Preview; it does not configure DNS, Cloudflare, GitHub Pages, tunnels, or third-party hosting. External hosting infrastructure should be considered only when the owner explicitly asks for hosting/deployment rather than a Developer preview.

This wording is part of the functional fix.

## 5. Input schema

Minimal initial schema:

```json
{
  "path": "docs/live-guidance-turn-ui-contract.html",
  "title": "Turn Interaction UI/UX Contract"
}
```

### `path`

Required.

Rules:

- resolve relative to the exact leased repository/workspace root;
- canonicalize before use;
- reject traversal outside that root;
- optionally allow an explicitly registered artifact path through an exact artifact identity;
- file or directory only;
- no arbitrary URL/upstream input;
- no arbitrary port input.

### `title`

Optional.

If absent derive a human-readable title from:
1. file/directory label;
2. HTML title where safe/easy;
3. filename.

Do not expose raw port/job ID as the primary owner-facing name.

## 6. Output schema

Recommended:

```json
{
  "kind": "published_preview",
  "preview": {
    "id": "6092369bb2eb40ddb8843c1d47d51641",
    "state": "open",
    "title": "Turn Interaction UI/UX Contract",
    "source_path": "docs/live-guidance-turn-ui-contract.html",
    "local_url": "http://localhost:8899/",
    "viewer_url": "https://p-....developer.example/",
    "access": "owner_authenticated",
    "access_message": "Sign in as the Developer owner to view this preview.",
    "job": "job:..."
  }
}
```

### Why `viewer_url`

Do not force a claim of anonymous public access.

The current `get_preview.public_url` proof redirected the Developer Browser to a Cloudflare login challenge.

New high-level output should use truthful viewer language.

Existing `public_url` may remain for backward compatibility, but access semantics must be explicit.

### `access`

Enum:

- `public`
- `owner_authenticated`
- `unavailable`
- optionally `unknown` only when runtime cannot determine policy safely.

### `access_message`

Human-readable explanation suitable for direct model response.

Examples:

- `Anyone with the link can view this preview.`
- `This preview requires Developer owner authentication.`
- `A viewer URL could not be exposed from this Runner.`

## 7. Runtime implementation

### 7.1 Reuse existing preview authority

Do not add another preview registration database.

The resulting target must still be visible to current `get_preview` and Preview UI.

The target should look like an ordinary Developer-managed preview.

### 7.2 Standardized static viewer

For file/directory publication, Developer should launch a standardized local viewer owned by the managed execution lifecycle.

Prefer a Developer-owned internal static-view executable/subcommand over shell composition such as:

`python3 -m http.server`

Reasons:

- no dependency on host Python;
- no model-generated shell;
- consistent headers;
- consistent source restrictions;
- deterministic title/source metadata;
- testable lifecycle.

The internal static viewer should:

- bind localhost only;
- use an ephemeral or Developer-selected safe port;
- serve exactly the authorized source root;
- use `Cache-Control: no-store`;
- prevent path traversal;
- not list unrelated directories;
- terminate with the backing managed job;
- expose a normal HTTP listener so existing preview ownership works unchanged.

### 7.3 Stable logical reuse

Repeated:

`publish_preview(path="docs/foo.html")`

must not create duplicate viewers while the existing logical target is alive.

Use deterministic idempotency based on at least:

- lease repository/workspace identity;
- canonical source path;
- publication mode.

Content changes should normally remain visible through the same live source viewer rather than create a new link merely because bytes changed.

If the target died, a later publish can create a new preview.

### 7.4 Existing app/browser targets

Do not overload `publish_preview` to manage already-running app/browser previews initially.

For an existing managed app or Browser tab:

- `get_preview` remains the canonical descriptor/list operation;
- Preview UI remains open/close/reopen management.

The capability card can explain this distinction.

## 8. Static file vs Artifact routing

The model must not select based on MIME.

Internally Developer may optimize later:

- inline-safe PDF/image/text artifact → artifact viewer/content path if it meets requested semantics;
- HTML/directory → isolated Preview viewer.

But the initial implementation may use the isolated Preview viewer for all `publish_preview(path=...)` sources.

That is simpler and preserves one owner-facing contract.

Important current evidence:

- artifact HTML is intentionally attachment-only;
- therefore `online_url` cannot satisfy “show me this HTML online”.

## 9. Eager capability card

Add to Developer `capabilities()` and lease capability summary:

### Title

`Preview & Sharing`

### Description

> Make repository outputs, local apps, and Developer Browser targets viewable through Developer's canonical preview links. Developer owns preview routing and sharing; ordinary preview requests do not require external hosting infrastructure.

### Access

> For “online this”, “give me a link”, “share/preview this document”, or similar owner intents, use `publish_preview` for a repository/workspace path. Use `get_preview` for an already-running local app or Browser target. Do this before considering GitHub Pages, Cloudflare, DNS, tunnels, or other hosting providers unless the owner explicitly asks to configure hosting infrastructure.

This card is mandatory.

The incident cannot be considered fixed if only the tool exists but the eager capability summary still omits it.

## 10. Bootstrap / open_repository routing text

Add one concise rule to the normal repository instructions:

> Owner requests to show, share, preview, put online, or get a link for a local repository output must use Developer Preview & Sharing first: `publish_preview` for a path, `get_preview` for an existing live target. Do not inspect or configure external hosting/DNS/provider infrastructure unless the owner explicitly asks for hosting infrastructure or Developer Preview reports it cannot satisfy the request.

The rule must remain short enough not to bloat every Turn.

## 11. Update `manage_execution` description

Current description is accurate but hides the preview relationship.

Add:

> HTTP localhost listeners owned by a live managed job are automatically discoverable by `get_preview`. For ordinary owner requests to publish/share a repository file, prefer `publish_preview` rather than manually launching a server.

This teaches the composition for advanced users/models while keeping the high-level path primary.

## 12. Update `get_preview` description

Keep it read-only/listing.

Add owner-language aliases:

- online
- share
- give me a link
- preview
- open externally

Clarify:

> Use `publish_preview` when the owner starts from a repository/workspace file or directory that is not already a live preview target.

Keep the existing strong rule:

> No URL construction, DNS setup or alternate hosting is needed.

## 13. Semantic discovery contract

The following queries must rank `publish_preview` and/or `get_preview` ahead of GitHub/Cloudflare/provider tools:

- `make this HTML online and give me the link`
- `share this document`
- `preview this file`
- `open this local output online`
- `give me a public/viewer URL`
- `show me the app`

Do not special-case exact English strings only.

Use descriptions/semantic metadata broad enough for equivalent natural-language intent.

Persian equivalents should also map through semantic search, e.g.:

- `آنلاینش کن`
- `لینکش رو بده`
- `این فایل رو قابل دیدن کن`

## 14. Access semantics

This is a separate contract defect exposed by the incident.

### Current observation

`get_preview` returned:

`https://p-6092369bb2eb40ddb8843c1d47d51641.developer.7x0.ir/`

The current Developer Browser was redirected to a Cloudflare login challenge.

### Required product decision

Choose and enforce one:

#### Option A — anonymous/public preview

If `public_url` is intended literally:
- preview subdomain must be anonymously accessible;
- add an anonymous HTTP acceptance check;
- keep `public_url`.

#### Option B — owner-authenticated viewer

If authentication is intentional:
- expose `viewer_url`;
- set `access=owner_authenticated`;
- tell the model/user that sign-in is required;
- avoid describing it as public sharing.

Do not leave the semantic mismatch unresolved.

## 15. Preview UI

No major Preview UI redesign is required for this fix.

The new publication target should appear through the existing Preview tab.

Small improvements allowed/expected:

- human title from source path/title;
- source document path in technical details;
- access badge:
  - Public
  - Owner sign-in
- existing Close/Reopen behavior.

Do not add a second “Published files” manager.

## 16. Security

### Source authorization

Reject:
- `../` escape;
- symlink resolution outside authorized root;
- arbitrary filesystem paths outside the leased workspace/repository;
- arbitrary remote URLs/upstreams;
- arbitrary owner-selected ports.

### HTML isolation

HTML runs only under the existing isolated preview origin.

Never change artifact HTML serving to inline merely to solve this feature.

The artifact attachment behavior is a security boundary.

### Credentials

`publish_preview` must not require the model to access:
- Cloudflare tokens;
- DNS credentials;
- GitHub credentials.

The 2026-12-01 incident crossed that boundary unnecessarily; the new abstraction must prevent recurrence.

## 17. Failure behavior

### Source missing

Return a concise typed error:

`PreviewSourceNotFound`

### Source outside scope

`PreviewSourceNotAllowed`

### Viewer cannot be exposed

Return the live local viewer state plus:

```json
{
  "access": "unavailable",
  "access_message": "This Runner cannot currently expose a viewer link."
}
```

Do not automatically fall back to external hosting providers.

### Existing live target

Reuse it.

Do not create a second viewer merely because the owner asks for the link again.

## 18. Observability

Normal tool result should be enough.

Do not add a second job/preview event system.

Useful structured fields:
- source path;
- preview ID;
- backing job;
- access mode;
- created vs reused.

Existing managed job and preview logs remain authoritative.

## 19. Regression tests

### Contract / generated

Verify:
- `publish_preview` schema exists;
- capability card exists;
- bootstrap routing instruction exists;
- `manage_execution` and `get_preview` descriptions cross-reference the high-level flow;
- generated contract/types stay synchronized.

### Semantic discovery

A discovery query equivalent to:

> make this HTML online and give me a link

must rank native Preview/Sharing capability before provider-specific hosting tools.

### Runner lifecycle

1. create a fixture HTML file inside repository;
2. call `publish_preview`;
3. exactly one managed viewer exists;
4. descriptor is compatible with existing preview subsystem;
5. repeat publish → same live logical target;
6. close/reopen through existing preview lifecycle;
7. dead backing target disappears normally.

### Security

- traversal rejected;
- symlink escape rejected;
- arbitrary external path rejected;
- no arbitrary upstream URL accepted.

### Access semantics

Test actual policy:
- anonymous 200 if `access=public`; or
- expected authentication path if `access=owner_authenticated`.

The declared access field must match observed behavior.

### No-provider regression

The publish-preview integration must not invoke:
- GitHub tools;
- Cloudflare API;
- DNS/tunnel configuration.

## 20. Incident regression acceptance

Given:

`docs/live-guidance-turn-ui-contract.html`

and owner intent:

> سند رو آنلاین کن ببینم لینکشو بده

Expected model behavior after the fix:

1. open repository;
2. see `Preview & Sharing` in eager capabilities;
3. call `publish_preview` with the path;
4. receive the canonical viewer link/access state;
5. optionally verify the link;
6. answer owner.

Maximum conceptual path:

`open_repository → publish_preview → optional viewer verification → answer`

There must be no GitHub/Cloudflare/DNS discovery in the normal path.

## 21. Canonical Shrimp workstreams

### 1. Add high-level `publish_preview` orchestration

Task ID:

`c9577027-7d8a-40cd-b22b-f68d80ee0813`

### 2. Make Preview and Sharing discoverable and truthful

Task ID:

`048339b5-408c-45a2-ad2e-84aa75feef86`

Depends on task 1.

### 3. Add online-publish regression and hosted verification

Task ID:

`2c82c7a5-bb23-4288-aa8b-ad4f7f4d2ad3`

Depends on tasks 1 and 2.

These are appended beside the existing Live Guidance tasks; they do not replace them.

## 22. Delivery discipline for future implementation

This Turn is planning/documentation only.

When implementation is requested:

1. implement the bounded three-task batch;
2. cheap source/diff sanitation;
3. run only smallest invalidated hosted gates:
   - generated/contract;
   - Runner;
   - ingress/UI only if access/Preview UI changed;
4. failure-localized reruns only;
5. when stable, finalize version metadata and freeze exact SHA;
6. exactly one full hosted verify;
7. exactly one canonical build;
8. deploy/promote the same artifact;
9. live acceptance:
   - English and Persian online/share intents;
   - HTML path → viewer link;
   - repeat publish reuse;
   - access semantics truthful;
   - no external provider path;
10. release the same accepted artifact.

## 23. Definition of Done

The issue is fixed only when all are true:

- the owner can say “online this / give me a link” without naming Preview;
- the model sees Preview & Sharing eagerly after repository open;
- a single high-level `publish_preview` call accepts the file path;
- the implementation reuses existing managed job + preview proxy authorities;
- no new hosting backend exists;
- `get_preview` still manages existing app/browser descriptors;
- HTML does not use unsafe inline artifact serving;
- repeated publication reuses one logical target;
- access/public semantics are truthful;
- semantic discovery routes online/share intents to native Preview before provider tools;
- regression tests reproduce the original failure mode and prevent it;
- normal publication never requires model access to Cloudflare/GitHub/DNS credentials.
