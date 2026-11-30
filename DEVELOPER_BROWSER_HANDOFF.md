# Developer Browser — ordinary persistent desktop Chrome

Current implementation replaces the blocking Browser Guard with lightweight
browser-level CDP discovery. User authority explicitly rejects pre-script
configuration, target startup holds, Fetch document interception, Debugger
instrumentation, per-target emulation and navigation window calibration.
Do not restore those mechanisms.

One Xvfb 1440x900x24 display owns headful installed Google Chrome Stable, the
existing persistent Default profile, and one private nonzero loopback CDP
endpoint. Preserve the existing profile and Google sign-in. Timezone/locale are
launch environment settings; changes require a clean Chrome restart.

`linux_browser_targets::Observer` observes top-level Target creation/update/
destruction without attaching or suspending execution. Opener ancestry assigns
popup/callback/nested targets to their Work Session. Stable target ownership
survives observer replacement; reconnect queries existing pages in the same
Chrome. The packaged Chrome MCP adds only private target-ID page metadata;
Runner joins numeric tool handles to stable ownership and removes that metadata
before returning session-filtered results. Identical URLs never establish
ownership. A disconnected observer cannot stop or poison Chrome.

Graphics: Chrome detects Mesa llvmpipe on Xvfb. Chromium software-renderer
blocklist entry 3 disables WebGL despite the available real GL implementation.
`--ignore-gpu-blocklist=3` skips only that rule, retaining other driver rules.
Mesa DRI/EGL/GLX are encoded in Linux install/update and hosted prerequisites.
No unsafe SwiftShader, renderer rewriting, UA/platform/geometry patches or
stealth behavior is used.

Focused hosted verification: run 46401814422 on
8167458806b7065fda7f144f7e511ab6184719a8 passed all five linux_browser tests.
The real Chrome integration passed in 16.13 seconds: native geometry,
webdriver=false, WebGL/WebGL2, parent/tab/target-blank popup/redirect/callback/
nested popup ownership, observer reconnect retaining Chrome, and clean Chrome
restart retaining cookie/localStorage markers. The diagnostic fixture observes
normal load/first-render readiness, not the obsolete pre-script Guard invariant;
zero/tiny window measurements remain rejected.

Candidate version: 2.4.21 (package 9.0.23). Generate Contract bindings in hosted
`verify_scope=generated`, commit exact generator output, then freeze/publish the
final SHA. Run one full hosted verify, one canonical build from that same SHA,
activate that artifact with the canonical updater, and perform one concise
localhost acceptance. Release the same accepted artifact. Do not run source
compilation/tests/builds on the target. Do not contact Instagram.

The completed 2.4.20 delivery evidence remains outside the repository at
`/var/lib/developer/instance/browser-release-2.4.20.md`; it does not prove the
new 2.4.21 candidate. GitNexus/Shrimp availability is nonblocking; do not repair
or reconfigure those tools for this Browser task. Preserve unrelated work.

## Local acceptance correction

The 1b61b582751abe08da2d0b256b2ef3ccd765b41d candidate passed focused/full
hosted checks and was deployed but not released. Its localhost acceptance
identified text-only MCP results: the private target-ID metadata was correctly
packaged, but MCP structured results were not enabled. Runner now explicitly
passes the pinned MCP's `--experimental-structured-content` option and rejects
missing metadata rather than silently replacing ownership with an empty list.
The focused regression covers that launch option and missing-result error.
Keep 2.4.21 metadata; it has not been published as a release. Verify/build the
corrected exact SHA once, deploy that artifact, then resume bounded localhost
acceptance. Do not accept the previous artifact as final.
