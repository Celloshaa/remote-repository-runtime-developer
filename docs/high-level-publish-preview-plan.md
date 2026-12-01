# First-party repository outputs & Preview — functional lower-bound plan

Status: DESIGN ONLY — no feature implementation in this Turn

Related incident: docs/online-publish-discoverability-postmortem-2026-12-01.md

## 1. Goal

Make the normal model behavior match the product:

1. when the model creates an owner-facing file, it becomes a Turn Artifact without the owner having to ask for registration;
2. when the owner says “show it”, “put it online”, “give me a link”, or equivalent, the model uses Developer's existing Artifact/Preview paths before considering external hosting;
3. static HTML can be rendered through Developer Preview without the model choosing a server, port, Cloudflare, GitHub Pages, DNS, or tunnel.

This plan does not create a new publishing product.

## 2. Incident-derived failures

The recent failure had two independent causes:

- the generated Markdown/HTML outputs were never registered as Turn Artifacts, so artifact_count stayed 0;
- the later online/share request first triggered GitHub/Cloudflare investigation even though Developer already had Artifact and Preview authorities.

The implementation must fix both. Fixing only get_preview discoverability is incomplete.

## 3. Existing authorities to reuse

Reuse exactly these existing systems:

- top-level manage_artifacts register for durable Artifact inventory + exact Turn attribution;
- repository-history Artifact references and Preview → Artifacts UI;
- existing Artifact local_url/online_url for directly viewable files;
- existing get_preview() for live managed apps and Browser tabs;
- existing host_job lifecycle;
- existing preview::list / preview proxy / public_url;
- existing open_repository bootstrap instructions.

Do not add:

- publish_preview;
- another artifact registry;
- another preview registry;
- another proxy;
- another capability card;
- Cloudflare/GitHub/DNS/tunnel publication logic;
- artifact auto-scanning of the repository;
- a new output table;
- a generic publishing abstraction.

## 4. Owner-facing files become Artifacts

No filesystem watcher or automatic repository scan.

Instead, make one always-visible model rule explicit in normal repository instructions:

> Any file created primarily for the owner to read, view, download, or use is a Turn Artifact. Register it with the existing top-level manage_artifacts action=register using the current lease/work_session/turn_id before finalizing the Turn. Source code, tests, configuration, migrations, caches, and temporary working files are not Artifacts.

This reuses the existing registration authority and makes the behavior automatic from the owner's point of view without a new runtime subsystem.

The instruction must explicitly say top-level manage_artifacts; do not tell the model to search for it inside leased discover_tools.

For owner-facing HTML specifically, registration is immediately followed by `get_preview(path)` in the same Turn. The owner must not need a second message asking for a preview/link. The model returns the resulting existing Preview `public_url` while the same file remains registered as the Turn Artifact.

Do not add an Artifact↔Preview relationship table/field merely to associate these two existing authorities.

## 5. Online/view/share routing

Add one short always-visible routing rule to the same normal repository instructions:

> For an owner-facing repository output, use Developer's Artifact/Preview paths first. Return the registered Artifact local_url/online_url when that file is already directly viewable. For HTML or another static file that must be rendered in a browser, use get_preview(path). Do not inspect or configure external hosting infrastructure unless the owner explicitly asks for external hosting.

This rule is required because the incident showed that get_preview's own descriptor is too late if the model chooses shell/provider exploration before discovery.

Do not add a separate capability card.

## 6. get_preview

Keep current no-argument behavior exactly unchanged:

    get_preview()
    → list canonical live managed-app/browser previews

Extend the existing tool with one optional field:

    get_preview({ path: 'docs/example.html' })

`path` mode exists only for a repository/workspace file that needs a browser-rendered Preview.

No new output type. Return the existing app_previews shape and existing public_url / primary_url.

Execution classification is argument-sensitive because path mode may create/reuse a managed host job:

- `get_preview()` with no arguments keeps the current read-only execution path;
- `get_preview({path})` is mutating and must enter the existing repository work/preflight guard.

The static MCP tool annotation must not falsely claim that every invocation is read-only once path mode exists. Use the smallest truthful contract representation while preserving the runtime no-argument read-only fast path.

## 7. Minimal path mode

Functional input contract:

- path is repository/workspace-relative;
- target is an existing file.

That is the public validation contract. Do not add a separate path-policy subsystem or a broad security test matrix.

Directories are not part of the first version.

## 8. Static viewer implementation

Path mode reuses the existing host_job authority.

Minimal flow:

    get_preview(path)
    → resolve the file inside the current repository/workspace
    → start/reuse one internal Developer static-view job
    → serve that file through loopback
    → preview::list discovers the managed listener
    → return the matching existing preview descriptor

Use the existing host_job idempotency mechanism with repository/workspace identity + file path so repeated requests reuse the same live viewer.

The model never chooses a port or launches python/node/http.server.

For an HTML file, the viewer root is the file's parent and the landing path is that file name so normal relative assets in the same output folder work.

The internal viewer only needs ordinary static-file serving and the same managed-job lifetime. It is an implementation detail, not a product layer.

## 9. Why not use Artifact online_url for HTML

Registered Artifacts already have local_url and online_url.

Use those directly for file types that the current Artifact route already presents correctly.

Current HTML Artifact content is intentionally returned as attachment on the owner origin. Changing it to executable inline HTML would collapse an existing origin boundary.

Therefore browser-rendered HTML uses the existing Preview-origin path rather than changing Artifact serving semantics.

No new security layer is added; the existing Preview isolation is simply reused.

## 10. Preview UI

No new Preview UI architecture is required.

Existing dedicated Preview tab remains the management surface:

- Browser tabs;
- Local hosts;
- Artifacts.

Owner-facing generated files appear under Artifacts because they were registered at creation time.

Static HTML opened with get_preview(path) also appears as an ordinary managed local-app preview while its viewer job is alive.

Do not create Published Files or another output manager.

## 11. Discoverability wording

Update the existing get_preview description to say, in plain owner language:

> List existing live previews, or pass a repository/workspace file path to render that static file through Developer Preview and return its link. Use this for requests such as “show this HTML”, “put this online”, “give me a link”, or “share this output”. External hosting infrastructure is not needed unless explicitly requested.

The always-visible repository routing sentence in section 5 remains necessary; descriptor-only discovery already failed in the incident.

## 12. Minimal verification

Prove only the required behavior:

1. a model-created owner-facing document is registered with manage_artifacts without an owner reminder and appears in the Turn/Preview Artifacts list;
2. an owner-facing HTML file is registered and immediately passed to get_preview(path) in the same Turn, yielding the normal Preview public_url without a second owner request;
3. source/test/config files are not registered merely because they were edited;
4. get_preview() no-argument output and live app/browser semantics are unchanged;
5. runtime invocation classification keeps get_preview() read-only and classifies get_preview(path) as mutating so it enters the existing repository work guard;
6. the public tool annotation no longer falsely describes all get_preview invocations as read-only;
7. get_preview(path) on an existing repository file starts/reuses one managed viewer and returns the normal preview public_url;
8. repeated same path reuses the live viewer;
9. an HTML file with a same-folder relative asset renders correctly;
10. owner intents equivalent to “آنلاینش کن / لینکش رو بده” route to Artifact/get_preview before Cloudflare/GitHub/provider investigation;
11. existing Artifact history/descriptors/local_url/online_url/remove/source-Turn behavior and existing Preview UI management remain unchanged;
12. no new public tool, registry, proxy, capability card, or external-hosting integration exists.

No broad traversal/security/provider test matrix is part of this feature.

## 13. Implementation task

One implementation task is enough:

**Implement and verify first-party owner outputs + static Preview routing**

It includes:
- the two concise model instructions;
- get_preview optional path mode;
- the internal static-view host job;
- focused regression/acceptance checks.

Artifact storage, Preview UI, live-preview registry, proxy, and external hosting are not redesigned.

## 14. Definition of Done

Complete when all are true:

- owner-facing generated files become existing Turn Artifacts without owner prompting;
- owner-facing HTML is immediately registered and previewed in the same Turn, and the model returns the Developer Preview link;
- normal Artifact local_url/online_url is used when sufficient;
- HTML/static browser rendering uses existing get_preview(path);
- get_preview() existing live app/browser behavior and read-only execution path are unchanged;
- get_preview(path) uses the normal mutating repository-work path;
- model does not choose ports or ad-hoc HTTP servers;
- ordinary online/share/link requests do not trigger Cloudflare/GitHub/DNS/tunnel exploration;
- existing Artifact storage/history and Preview UI actions are unchanged;
- no publish_preview tool;
- no new Artifact/Preview authority;
- no new capability card;
- no directory publishing in v1;
- no extra abstraction beyond the two existing authorities: Artifacts and Preview.

## 15. Combined-candidate delivery boundary

Deliver this together with Bidirectional Live Guidance as one candidate. Keep iteration short: implement the bounded scope, run cheap sanitation plus one post-edit GitNexus impact pass, and use only the smallest invalidated GitHub-hosted verification scopes until stable.

For the stable candidate:
1. finalize the next patch version (`2.5.8` while current `release.toml` is `2.5.7`);
2. publish/freeze the exact candidate SHA;
3. run one full `Developer delivery` verify for that SHA;
4. run one canonical `Developer delivery` build for that same verified SHA and record build run, artifact ID, and artifact digest;
5. download those exact bytes on the server, verify source/digest/provenance, unpack into a separate staging directory, and run the candidate with a separate Linux config directory and loopback listener;
6. run focused staging acceptance for both features against that isolated candidate;
7. stop with the current Developer still running unchanged.

Do not invoke the canonical `update-release.py` before owner approval: its normal path activates the candidate and changes `/opt/developer/current`. Also do not dispatch release mode, advance `main`, publish the GitHub Release, or promote production Worker/UI before the owner explicitly asks to replace the current Developer.
