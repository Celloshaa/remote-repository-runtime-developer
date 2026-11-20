# Standards and professional practice basis

This Skill is an operational synthesis. No cited standard or practice literally requires "exactly one test run" or "exactly one build." The binding idea is to preserve required assurance while avoiding redundant work, keeping changes bounded, using authoritative toolchains, reusing valid evidence and artifacts, and maintaining traceability.

## Formal standards and specifications

- **ISO/IEC/IEEE 12207:2026 — Systems and software engineering — Software life cycle processes**
  - https://www.iso.org/standard/90219.html
  - Provides a common framework for software life cycle processes across development, operation, maintenance, and related activities. It does not mandate one specific lifecycle model or testing cadence.
- **ISO/IEC 25010:2023 — Systems and software engineering — Systems and software Quality Requirements and Evaluation (SQuaRE) — Product quality model**
  - https://www.iso.org/standard/78176.html
  - Provides the product-quality model used to define and evaluate acceptance-relevant quality characteristics.
- **NIST SP 800-218 — Secure Software Development Framework (SSDF) Version 1.1**
  - https://csrc.nist.gov/pubs/sp/800/218/final
  - Defines high-level secure software-development practices that should be integrated into the chosen SDLC. This Skill therefore never removes required security gates merely to reduce repetition.
- **SLSA v1.2 — Build Track**
  - https://slsa.dev/spec/v1.2/tracks
  - Defines increasing guarantees around build provenance and artifact integrity. SLSA supports explicit artifact identity/provenance; the Skill's build-once/promote rule is an operational delivery practice, not a claim that SLSA itself mandates promotion.

## Continuous-delivery and engineering practice references

- **DORA — Continuous Delivery**
  - https://dora.dev/capabilities/continuous-delivery/
  - Supports keeping software deployable, fast feedback, automation, and reliable release practices.
- **DORA — Continuous Integration**
  - https://dora.dev/capabilities/continuous-integration/
  - Supports frequent integration, automated verification, and rapid correction of failures.
- **DORA — Working in Small Batches**
  - https://dora.dev/capabilities/working-in-small-batches/
  - Supports bounded changes that reduce feedback time and remediation cost.
- **Martin Fowler — Continuous Integration**
  - https://martinfowler.com/articles/continuousIntegration.html
  - Supports automated self-testing builds and disciplined integration.
- **Martin Fowler — Deployment Pipeline**
  - https://martinfowler.com/bliki/DeploymentPipeline.html
  - Supports staged confidence-building gates rather than repeatedly recreating the same assurance work.
- **Google Cloud — CI/CD best practices for GKE**
  - https://docs.cloud.google.com/kubernetes-engine/docs/concepts/best-practices-continuous-integration-delivery-kubernetes
  - Recommends building a container image once and promoting that tested image across environments.
- **Bazel — Remote caching**
  - https://bazel.build/remote/caching
  - Demonstrates reuse of deterministic build outputs rather than recomputation of unchanged actions.
- **Trunk Based Development — Continuous Integration**
  - https://trunkbaseddevelopment.com/continuous-integration/
  - Supports small changes, frequent integration, and gated automated verification.

## Structural-analysis tool reference

- **GitNexus — graph-powered code intelligence**
  - https://github.com/abhigyanpatwari/GitNexus/blob/main/gitnexus/README.md
  - GitNexus indexes symbols, calls, imports, dependencies, and execution flows into a queryable graph. Its `impact`, `context`, and `detect_changes` capabilities are appropriate for blast-radius and structural preflight.
  - Treat GitNexus as structural evidence only. Indexing/parsing success does not replace formatter checks, compiler/typechecker correctness, static analysis, tests, packaging, signing, or live acceptance.

## Interpretation used by this Skill

Translate the references above into this execution policy:

- bounded implementation batches;
- readiness-aware structural preflight for nontrivial work;
- one graph refresh only when stale/missing and graph decisions are relevant;
- pre-change impact/context for shared or public surfaces;
- cheap changed-scope sanitation before broad verification;
- repository-owned orchestrators and pinned environments over manually reconstructed pipelines;
- one post-edit structural diff-impact pass when relevant;
- one consolidated agent-initiated verification pass after implementation;
- failure-localized reruns instead of blind full-suite repetition;
- one canonical build per true target after green verification;
- promotion/reuse of exact tested artifacts;
- incremental/cache reuse;
- explicit artifact identity and provenance;
- one live acceptance pass;
- mandatory CI, security, compliance, signing, migration, and release gates remain intact.
