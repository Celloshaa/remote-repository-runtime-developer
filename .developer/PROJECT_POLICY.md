# Developer Repository Policy

## History cleanup

Keep repository history bounded through Developer-native history operations only. When stale terminal Turn history materially accumulates, use the official live-safe Developer history cleanup path and preserve every live Turn, repository Handoff, registered artifact, Project registration, and Git repository state.

Do not install or retain host-level cleanup scripts, cron jobs, systemd timers, or other background deletion automation for repository history. Do not delete repository-history databases or files directly. Do not run automatic or routine SQLite VACUUM; physical compaction is explicit maintenance only when disk evidence requires it after logical cleanup.

Cleanup must never block normal repository work. If safe cleanup cannot be established, leave history intact and report the blocker instead of deleting state heuristically.
