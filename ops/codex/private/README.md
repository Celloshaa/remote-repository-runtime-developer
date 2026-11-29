# Private Codex PAT backup

This directory intentionally contains the two Codex personal access-token slot files requested by the repository owner.

The containing GitHub repository must remain private.

Expected mapping:

- slot 1 -> arshamdadvand@gmail.com / TheWale
- slot 2 -> croton.sha@gmail.com / Vitreum

Expected fingerprints:

- slot 1 SHA-256: 765acb631fd881ea28c2f396109d9eed57872514bff3ad8ad337fb0b3fd85ce5
- slot 2 SHA-256: 44c917a11805b1a9550ae7d9f5f8585f6d07b8be7479ea783e927e4615067d2a

Rules:

- Never print token contents in logs, chat, CI output, documentation, or screenshots.
- Restore with file mode 0600.
- Default active slot after a fresh install is slot 1.
- If this private repository is ever made public or otherwise disclosed, revoke/rotate both PATs immediately.
- Do not commit `auth.json`; reconstruct it from the selected slot using the canonical setup runbook.
