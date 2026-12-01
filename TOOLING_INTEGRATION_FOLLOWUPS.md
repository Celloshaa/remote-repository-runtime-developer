# Tooling Integration Follow-ups

Status: recorded only. These are not active Shrimp tasks and are not implemented by this cleanup.

## GitHub capability guidance

Current model-facing GitHub guidance can be too restrictive: it may discourage normal official GitHub API or CLI fallback even when the GitHub MCP does not expose the operation and an owner-authorized Runner credential is already available.

Future correction:
- Prefer GitHub MCP when it exposes the required capability.
- Do not treat MCP preference as a prohibition on official GitHub API/CLI fallback when the required operation is absent.
- Surface the availability and names/handles of approved GitHub credential/environment inputs to the model without exposing secret values.
- Keep token values private while allowing the model to use owner-authorized credentials through supported Runner mechanisms.

## Cloudflare integration

Cloudflare accounts/tokens are not currently represented clearly enough in model-facing tooling/environment guidance.

Future correction:
- Add a first-class Cloudflare MCP provider.
- Feed it from the configured Cloudflare credentials rather than requiring the model to construct secrets manually.
- Support two or any number of Cloudflare tokens/accounts.
- Give accounts stable aliases/identities and let the model explicitly select or switch account/token context per operation.
- Expose safe credential availability/metadata to the model, never raw token values.
- Integrate onboarding/credential management so additional Cloudflare accounts can be added without redesigning the provider.

## Scope

This document only records the unresolved tooling integration issues above. It is not a handoff, implementation plan, or task backlog.
