# Standards and process basis

Edition/status checked against public authoritative references on 2026-10-02. These references support disciplined decisions and evidence; they do not prescribe a technical architecture or certify this product. Public abstracts/guidance were inspected, not full paid ISO texts.

| Reference | Relevant use and boundary |
| --- | --- |
| [ISO/IEC/IEEE 12207:2026](https://www.iso.org/standard/90219.html) | Controlled lifecycle processes; no prescribed development model or architecture. |
| [ISO/IEC/IEEE 29148:2018](https://www.iso.org/standard/72089.html) | Requirements quality and traceability; distinguish binding requirements from preferences. Current published edition; its revision remains a draft. |
| [ISO/IEC/IEEE 42010:2022](https://www.iso.org/standard/74393.html) | Concerns, viewpoints, decisions, rationale and architecture descriptions; does not choose the entity's architecture. |
| [ISO/IEC 25010:2023](https://www.iso.org/standard/78176.html) | Explicit relevant product qualities, including functional suitability, performance efficiency, compatibility, interaction capability, reliability, security, maintainability, flexibility and safety. Do not add irrelevant quality machinery. |
| [ISO/IEC 33002:2015](https://www.iso.org/standard/54176.html), [33020:2019](https://www.iso.org/standard/78526.html) | Repeatable objective assessment and process capability; both reconfirmed in 2026. No process-capability rating is implied by a passing local gate. |
| [SEI QAW](https://www.sei.cmu.edu/library/quality-attribute-workshops-qaws-third-edition/) | Clarify quality requirements before architecture commitment. |
| [NASA Systems Engineering Handbook §6.8 Decision Analysis](https://www.nasa.gov/reference/6-8-decision-analysis/) | Scale decision-analysis rigor to consequence, complexity and uncertainty; compare alternatives/sensitivity and reduce uncertainty only when its expected decision benefit justifies time/cost. Do not turn every local choice into a formal trade study. |
| [SEI ATAM](https://www.sei.cmu.edu/library/architecture-tradeoff-analysis-method-collection/) | Compare competing qualities; expose alternatives, risks, sensitivity and tradeoff points. Formal workshops are unnecessary for routine work. |
| [Google SRE Effective Troubleshooting](https://sre.google/sre-book/effective-troubleshooting/) | Troubleshooting discipline: triage by impact, preserve evidence, restore the useful path before deep root-cause work when safe, test likely hypotheses with small discriminating experiments, avoid irrelevant symptoms/exotic theories, and make investigation depth proportional to risk and recurrence. Adapt as engineering guidance, not an architecture mandate. |
| [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119), [RFC 8174](https://www.rfc-editor.org/info/rfc8174/) / BCP 14 | Uppercase MUST/MUST NOT/SHOULD/MAY have normative semantics; SHOULD departures require understood consequences and justification. |
| [NIST SSDF](https://csrc.nist.gov/projects/ssdf/publications) | Current final SP 800-218 v1.1 secure development where materially relevant; distinguish final standards from drafts. |
| [NIST PEP](https://csrc.nist.gov/glossary/term/policy_enforcement_point) / PDP | Separate policy decisions from mechanical enforcement at an actual boundary. Does not require a daemon or external policy engine. |
| [OWASP ACS](https://genai.owasp.org/resource/agent-control-standard-acs/) | Inspectable agent behavior and runtime enforcement for suitable controls; important controls cannot rest only on remembered prompts. |
| [OpenAI Harness Engineering](https://openai.com/index/harness-engineering/) | Small mandatory context, repository truth, progressive disclosure and mechanical checks for stable invariants; improve harness feedback instead of repeated reminders. |

Developer's provenance vocabulary, simplicity test, evidence record format and disconfirming-evidence requirement are explicit local product policy grounded in the current owner requirement. Do not falsely attribute them, an SDK mandate, an events mandate, arbitrary numbers, or a selected stack to ISO/NIST/SEI.
