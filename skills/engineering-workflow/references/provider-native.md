# Provider-Native Engineering

Use for meaningful external provider/API/cloud/protocol/MCP integrations. Research only until decision-relevant uncertainty is resolved.

Where materially relevant, establish from authoritative current sources:
- authentication and authorization model;
- supported API/version lifecycle and production restrictions;
- official SDK and documented direct API/protocol/OpenAPI/schema;
- authoritative source of state;
- webhooks/events/change notifications;
- initial hydration and recovery/reconciliation semantics;
- idempotency, delivery, duplicate handling, retry and Retry-After semantics;
- error model and correlation/request IDs;
- pagination, bulk/async operations and documented provider limits/rate-limit signals;
- health/account status, observability/logging and sandbox/testing support.

Prefer provider/platform-native mechanisms when they satisfy the actual requirement. Do not rebuild them locally without a demonstrated gap.

Proof obligations:
- New polling: why are authoritative events/change mechanisms insufficient? Polling may be correct for missing/incomplete events or reconciliation.
- New retry/deduplication: why are provider/client/runtime semantics insufficient?
- Bespoke transport: what required documented capability is unavailable in the official SDK?
- New local state machine: why is provider-owned state insufficient for the product requirement?
- New wrapper/proxy/adapter: what concrete responsibility cannot be fulfilled directly?
