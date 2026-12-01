# Deferred tooling follow-up

This is the only retained follow-up note from the cleanup. It is intentionally not an active plan and is not represented in Shrimp.

## GitHub capability and guidance gap

Developer's current GitHub guidance can incorrectly turn a preference for GitHub MCP into a blocker when the MCP does not expose an operation that the authenticated GitHub account can otherwise perform. During repository cleanup, GitHub MCP exposed release and Actions reads but not deletion of releases, release assets, Actions artifacts, or workflow runs even though an owner-authorized GitHub credential was available.

Future work should:
- Prefer GitHub MCP when it exposes the required capability, but allow normal GitHub API/CLI fallback when the connector is missing that capability and the owner has authorized use of an existing credential.
- Make available GitHub credential/environment identities discoverable to the model without exposing secret values. Surface safe metadata such as credential label, account/installation identity, supported capabilities/scopes, and the names of relevant environment variables or credential sources.
- Avoid guidance that turns MCP preference into an absolute prohibition on legitimate GitHub operations.
- Let the model choose the appropriate authenticated path instead of forcing manual UI work when a usable owner-authorized credential already exists.

## Cloudflare MCP and multi-account credentials

Cloudflare should be added as a first-class MCP provider and should use the same safe credential-discovery model.

Future work should:
- Feed Cloudflare MCP from the credential registry/environment instead of assuming one fixed token.
- Support any number of Cloudflare accounts/tokens; do not hard-code a dual-token design.
- Expose safe identity metadata such as account labels, account IDs/names, and available capabilities, never secret token values.
- Allow explicit per-operation selection and switching between accounts/tokens.
- Make available Cloudflare credential/environment identities discoverable to the model, including the names/labels of configured sources, without leaking their values.

No implementation is scheduled in this document.
