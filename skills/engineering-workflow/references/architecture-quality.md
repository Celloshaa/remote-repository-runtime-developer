# Architecture Quality and Tradeoffs

For architecture-significant decisions, derive quality concerns from actual stakeholder/product goals rather than a fixed checklist.

Use realistic alternatives only. For each material option identify relevant quality consequences such as functional suitability, performance efficiency, compatibility/interoperability, reliability, security, maintainability, flexibility/adaptability, operability, cost, or delivery risk where applicable.

Apply an ATAM/QAW-inspired discipline proportionally:
1. identify business/product drivers and important quality scenarios;
2. identify architectural approaches that address them;
3. expose risks, sensitivity points, and tradeoff points;
4. compare alternatives against the same verified requirements;
5. seek disconfirming evidence before settling.

Disconfirming-review assignment for an existing reviewer/subagent:

> Review only for the strongest evidence that the proposal is unnecessary, over-engineered, slower, more restrictive, less provider-native, higher operational burden, or inferior to a materially simpler viable alternative. Do not redesign the whole solution.

Do not use this reviewer for typo fixes, mechanical renames, obvious local edits, or deterministic bug fixes without architecture implications.
