# `get_preview(path)` — minimal online-viewing implementation plan

Status: DESIGN ONLY — no feature implementation in this Turn  
Repository: `remote-repository-runtime-developer`  
Related incident: `docs/online-publish-discoverability-postmortem-2026-12-01.md`

## 1. Goal

Make owner requests such as:

- “put this online”
- “give me a link”
- “share this HTML”
- “let me view this output”

resolve through the **existing Developer Preview tool** without external hosting investigation.

The shortest desired model path is:

```text
open_repository
→ get_preview({path:"docs/example.html"})
→ return primary_url
```

For already-running apps/browser tabs:

```text
get_preview({})
→ select existing preview
→ return public_url
```

No new public tool is required.

## 2. Simplicity verdict

The previous plan proposed a new native tool named `publish_preview`, a new Preview & Sharing capability card, new output aliases/access enums, and separate discoverability work.

That is more surface than necessary.

Current source already has:

- one native `get_preview` tool;
- one managed host-job lifecycle;
- one preview listener-discovery/proxy implementation;
- stable preview IDs/URLs;
- existing Preview UI;
- semantic `discover_tools`.

The missing capability is only:

> **starting/reusing a managed static viewer when `get_preview` is given a repository path.**

Therefore the minimum design is:

> **extend `get_preview` with one optional `path` argument and keep its no-argument behavior unchanged.**

Do not add `publish_preview`.

## 3. Current source path

Current `Runtime::execute_native` has a dedicated branch:

```text
tool == "get_preview"
→ rejects any arguments
→ preview::list(config, repository, cancellation)
```

Current `preview.rs` already:

- discovers listeners only from live managed jobs;
- validates HTTP readiness;
- assigns stable preview IDs;
- generates `public_url`;
- proxies through the existing isolated preview origin;
- removes dead targets naturally.

Current `host_job::start` already supports deterministic idempotency keys and returns existing jobs when the same request identity is reused.

These are sufficient.

## 4. Minimal public schema change

Change `get_preview` from:

```json
{}
```

to:

```json
{
  "path": "docs/live-guidance-turn-ui-contract.html"
}
```

`path` is optional.

### No arguments

Behavior remains exactly current:

- list canonical live managed-app/browser previews;
- preserve existing output shape;
- preserve stable IDs/links;
- no target creation.

### With `path`

Developer ensures one managed static viewer for that exact repository/workspace path, then returns only the matching canonical preview descriptor in the same existing output shape.

No new output type.

No new `viewer_url`.

No new access enum.

No `title` argument in the initial version.

## 5. Path validation

For `path` mode:

1. resolve relative to the exact leased repository/workspace root;
2. canonicalize;
3. reject escape outside the authorized root;
4. reject symlink escape;
5. accept a file or directory only;
6. reject URLs;
7. reject arbitrary ports/upstreams.

The model never supplies a port.

## 6. Managed static viewer

Path mode reuses the existing host-job authority.

Implementation:

1. derive deterministic idempotency key from repository/workspace identity + canonical source path;
2. call existing internal `host_job::start`;
3. run a tiny Developer-owned static-view command/subcommand bound to loopback;
4. wait only until that managed HTTP listener is ready through the existing preview discovery path;
5. call `preview::list`;
6. select the descriptor whose `job` matches the ensured job;
7. return the normal `app_previews` result containing only that descriptor, so `primary_url` is present.

Do not invoke the public `manage_execution` tool from `get_preview`.

Both features share the internal `host_job` primitive directly.

### Static-view implementation detail

Prefer a small internal Runner subcommand/helper over generated shell such as `python3 -m http.server`.

It should only:

- bind loopback;
- serve the authorized file/root;
- prevent traversal;
- avoid unrelated directory listing;
- use no-store caching;
- terminate with the managed job.

This is an internal implementation detail, not a new product layer.

## 7. Reuse behavior

Repeated:

```json
{"path":"docs/example.html"}
```

while the viewer is alive must reuse the same managed job and therefore the same logical preview/link.

Use the existing host-job idempotency mechanism.

Do not key reuse on file content hash; edits to the same source path should remain visible through the same live viewer.

If the job is dead, a later call may create a new preview.

## 8. Keep existing output contract

Return the current shape:

```json
{
  "kind": "app_previews",
  "previews": [
    {
      "id": "...",
      "kind": "local_app",
      "public_url": "https://p-....developer.example/",
      "local_url": "http://localhost:...",
      "state": "open",
      "job": "job:...",
      "title": "Local app :..."
    }
  ],
  "primary_url": "https://p-....developer.example/"
}
```

Do not add another published-preview schema.

Human-friendly static-preview titles can be a later cosmetic improvement if the existing fallback becomes materially confusing; they are not required to make the file viewable.

## 9. Read-only semantics

Current `get_preview` is read-only because it only lists.

After this change:

- no-arg `get_preview()` is still read-only;
- `get_preview({path})` may create a managed job.

Use the existing argument-sensitive `invocation_is_read_only` pattern:

```text
get_preview without path -> true
get_preview with path    -> false
```

No separate tool is needed merely to preserve a static annotation.

The catalog annotation may conservatively stop claiming globally read-only if required by the contract system.

## 10. Discoverability

Update only the existing `get_preview` description.

Normative wording should include owner-language intent:

> List Developer's canonical live previews, or pass a repository/workspace `path` to make that file/directory viewable through the same Preview infrastructure and return its link. Use this first for requests such as “put this online”, “give me a link”, “share this HTML”, or “preview this output”. No DNS, Cloudflare, GitHub Pages, tunnel, or alternate hosting is needed unless the owner explicitly asks to configure hosting infrastructure.

Also add one short routing sentence to normal repository instructions / existing execution guidance:

> For a request to view/share a repository output online, use `get_preview(path)`; omit `path` to list existing live app/browser previews. Do not inspect external hosting infrastructure unless explicitly requested.

Do **not** add a new Preview & Sharing capability card initially.

The tool description plus one bootstrap sentence is the smaller change.

Only add a separate card later if semantic-discovery tests prove these two changes are insufficient.

## 11. Artifact route remains unchanged

Registered Artifact `online_url` is not a replacement for viewable HTML.

Current artifact serving intentionally returns HTML with `Content-Disposition: attachment`.

Do not weaken that security boundary.

`get_preview(path)` is the viewable HTML path.

## 12. Existing Preview UI remains unchanged

The resulting viewer is an ordinary managed `local_app` preview.

Therefore existing Preview UI already owns:

- listing;
- link/open actions;
- close/reopen sharing state.

Do not add:

- Published Files;
- another preview manager;
- another registry;
- source publication state in repository history.

## 13. Public URL semantics

Do not add an `access` enum or `viewer_url` alias in this feature.

The minimum acceptance requirement is:

> the returned existing `public_url` must open successfully in the supported authenticated owner viewing context.

The prior proof redirected the Developer Browser to Cloudflare login. Treat that as an existing preview-access acceptance issue to verify/fix if it still reproduces.

Anonymous internet sharing is a different product requirement and should not be pulled into this task unless explicitly requested.

## 14. Rejected alternatives

### A. New `publish_preview` native tool

Rejected.

It adds:
- another catalog entry;
- another generated schema/type surface;
- another native dispatch branch;
- another concept the model must choose between;

while ultimately calling the same host-job + preview code.

### B. New Preview & Sharing capability card

Not required initially.

A corrected `get_preview` description and one repository routing sentence are smaller and directly searchable.

Add a card only if tests show discovery remains insufficient.

### C. Artifact `online_url`

Rejected for HTML viewing because HTML is intentionally attachment-only.

### D. Cloudflare/GitHub Pages/DNS/tunnel publication

Rejected for ordinary Developer preview requests.

Those are hosting infrastructure tasks, not preview tasks.

### E. Direct in-process static preview registry

Rejected.

It would create a second target lifecycle beside the existing managed-job/socket ownership model.

### F. Model-generated local HTTP server

Rejected as the product path.

The incident proved this composition works, but requiring the model to choose a server/port is precisely the abstraction leak being fixed.

## 15. Why this is the minimum source change

The requested behavior cannot be achieved with zero `get_preview` schema change because the existing tool accepts no source path.

The minimum public change is therefore one optional field:

- `path`.

The requested behavior cannot be achieved without some managed HTTP target because current Preview derives local-app previews from live managed listeners.

The minimum runtime change is therefore:

- start/reuse one existing host job;
- serve the authorized source;
- let current `preview::list` discover it.

No other public abstraction is necessary.

No materially smaller design found in this codebase satisfies all requirements.

## 16. Canonical Shrimp tasks

Only two tasks remain:

1. **Extend get_preview to publish a repository path**
   `c9577027-7d8a-40cd-b22b-f68d80ee0813`

2. **Verify get_preview path publishing and discovery**
   `2c82c7a5-bb23-4288-aa8b-ad4f7f4d2ad3`

The former separate Preview-discoverability task was removed because discoverability wording belongs in the same public-tool change.

## 17. Focused verification

Contract/runtime:

- `get_preview()` remains byte/shape compatible for existing callers;
- `get_preview({path})` validates scope;
- one managed viewer is created;
- repeated path call reuses it;
- result is the existing `app_previews` shape with `primary_url`;
- no new native tool exists;
- no provider credentials are read.

Security:

- traversal rejected;
- symlink escape rejected;
- URL/port input not accepted;
- unrelated filesystem paths not exposed.

Discovery:

Queries equivalent to:
- “make this HTML online and give me the link”;
- “share this document”;
- “آنلاینش کن”;
- “لینکش رو بده”;

must surface `get_preview` before GitHub/Cloudflare/provider tools.

Viewer acceptance:

- returned `public_url` opens in the supported owner-authenticated context;
- existing close/dead-target behavior remains unchanged.

## 18. Delivery discipline

Implementation iteration:
- one bounded change;
- local diff/text sanitation only;
- smallest invalidated hosted generated/Runner gate;
- ingress/UI only if actual viewer routing changes.

Stable candidate:
- freeze exact SHA;
- one full hosted verify;
- one build;
- deploy/promote same artifact;
- one live acceptance with the original Persian intent;
- release same accepted artifact.

## 19. Definition of Done

Complete only when:

- user can ask “online this / give me the link” without naming infrastructure;
- model calls the existing `get_preview`;
- no-arg behavior is unchanged;
- path mode needs only one optional `path`;
- existing `host_job` and `preview.rs` authorities are reused;
- no `publish_preview` tool exists;
- no new capability card is required unless tests prove discoverability still inadequate;
- no access enum/viewer-url alias is added;
- no new preview registry/proxy exists;
- HTML artifact security behavior remains unchanged;
- repeated path requests reuse the same live viewer;
- semantic discovery finds `get_preview` before external hosting tools;
- returned existing `public_url` works for the supported owner context;
- normal preview requests never require Cloudflare/GitHub/DNS credentials.
