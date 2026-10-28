# Constraint Provenance

Every material retained local constraint must be classified as one of:

- `PROVIDER_CONTRACT`
- `STANDARD_REQUIREMENT`
- `EXPLICIT_PRODUCT_REQUIREMENT`
- `SECURITY_OR_CORRECTNESS_INVARIANT`
- `MEASURED_CAPACITY`
- `CALLER_SELECTED_BOUNDARY`

Anything else is `ARBITRARY` and must not silently become production architecture.

Audit, when present: timeout, deadline, TTL, retry count/budget, polling interval, concurrency/semaphore limit, batch size, page/result maximum, queue size, cache lifetime, local rate limit/quota, payload cap, feature cap, compatibility fallback, and locally invented provider limits.

Questions:
- What authority or measurement requires the constraint?
- Why this value rather than another?
- Is it a product boundary or merely an implementation preference?
- Would removing it preserve correctness and required behavior?
- Does it reduce provider/product capability below a supported useful level?

Making an unsupported number configurable does not establish provenance.
