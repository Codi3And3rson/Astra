# Adaptive AI Runtime: proposed development plan

Status: the three bounded Windows MVP checkpoints passed on 2026-11-07: durable core, restricted effects and one useful local-model task. See CHECKPOINTS.md for actual evidence and limits. This does not mark every broader milestone below complete; other-device work, signing, general-purpose planning and stronger owner authentication remain open. Inventory findings are in M0_AUDIT.md. Read ARCHITECTURE.md for authority boundaries and assumptions. This plan refines the supplied BUILD.md without modifying it.

## Delivery strategy

Prove one complete local task path before adding federation, rich interfaces or self-updates. The first demonstrator accepts a task, gets a structured proposal from a replaceable model, authorizes a single test-directory operation through an isolated broker, records the observed result, survives interruption and recalls the evidence after restart.

An early mock model tests orchestration without downloading weights. Cross-platform contracts are designed initially; platform security claims require separate target tests. No delivery date or staffing estimate is credible until the isolation spike and local baseline are measured. Main cost drivers are OS containment, identity/recovery, device testing and secure releases, not chat UI construction.

## Milestones and gates

| Stage | Deliverable | Observable acceptance gate | Dependency |
|---|---|---|---|
| P0 Baseline | Read-only hardware/tool inventory, threat model, policy traceability, permitted test paths | Unknowns distinguished from observations; privileged paths assigned an enforcement owner | None |
| P1 Durable core | Rust workspace, CLI, schemas, local ledger/outbox, mock inference adapter | Restart preserves task/evidence; duplicate IDs cannot change payload; incompatible schemas rejected | P0 |
| P2 Enforced effect | Broker, protected owner channel, one restricted file executor, stop/revoke | Forged approval, path escape, direct worker bypass and replay fail at the effect boundary | P1 |
| P3 Useful local task | Local model adapter, resource admission, provenance-backed recall | Authorized end-to-end task completes; model replacement preserves state; CPU/accelerator results recorded | P2 |
| P4 Recovery and adaptation | Crash reconciliation, profile selection, compact/desktop views, optional speech | Uncertain non-idempotent effects are not retried; low-memory behavior stays within declared limits | P3 |
| P5 Two-device federation | Explicit enrollment, distinct identities, leases, scoped delegation, logical sync | Wrong peer/target denied; partition and stale grant cases behave as specified; Windows and ARM64 evidence | P2, P4 |
| P6 Device capabilities | Simulator and independently authorized peripheral pilot | Command outcome observed; disconnect/interlock/stop behavior verified | P2; P5 for remote execution |
| P7 Controlled improvement | Isolated experiments, protected evaluation, signed releases, canary/recovery | Measurable improvement plus regression gates; failed update restores compatible binary and data | P4; target-specific P5 where distributed |
| P8 AI-native environment | Separate Linux appliance image with owner recovery | Offline task, interrupted update, boot recovery and emergency controls work without model cooperation | Stable P7 product |

P7 can begin with local changes; multi-agent research and federation are not intrinsic prerequisites. A custom kernel remains a separate research decision after P8 evidence.

## First three implementation changes

**Readiness prerequisite — completed after subsequent owner authorization:** Rust 1.99.1 MSVC installed; existing compilers/linkers/SDKs reused. Debug and release builds succeed. No GPU SDK or Python ML stack was installed. The earlier audit was read-only; the later build request authorized setup.

1. **P1: Contracts and journal.** Define TaskEnvelope, ActionProposal and EffectReceipt schemas; implement lifecycle, bounded task queue, local transactional outbox and mock adapter. Store no production credentials. Add migration and crash fixtures with explicit expected effects.
2. **P2: One security boundary.** Implement exact-target file operations in a dedicated fixture tree. Establish OS isolation, protected broker IPC and independent approval identity. Test alternate process, filesystem and network paths from inside the worker. If containment cannot be demonstrated, keep the executor unavailable.
3. **P3: Model and memory adapters.** Attach one verified local inference artifact through the same proposal interface. Add sourced knowledge records and full-text retrieval. Measure CPU/accelerator options and concurrent resource use. A fallback must never relax authorization or privacy.

## Requirements traceability

| User requirement | Module/contract | Security control | Measurement/gate |
|---|---|---|---|
| Persistence and autonomy | Task engine, journal, TaskEnvelope | Bounded grants, budgets, independent cancellation | Crash recovery, duplicate-effect and uncertainty tests; P1/P4 |
| Model independence | Model adapters, ModelManifest | No model-issued authority | Swap two adapters without losing task or knowledge records; P3 |
| OS/device independence | Host adapters, CapabilityManifest | Unsupported boundaries disable effects | Contract conformance on Windows and Linux ARM64; P5 |
| Hardware usefulness | Scheduler, measured resource profiles | Admission limits and local-only data constraints | Task quality, latency, memory and energy comparisons; P3/P4 |
| Adaptive interface | Widget schema, shared APIs | Trusted approval surface separate from content | Compact/desktop accessibility and resource measurements; P4 |
| Specialist collaboration | Task delegation and inference routing | Authority attenuation, context minimization | Delegation escalation and total-budget tests; P5/P7 |
| Verified knowledge | KnowledgeRecord, evidence store | Provenance, revision and expiry; no grant import | Sourced recall, correction, conflict and deletion tests; P3/P5 |
| Authorized capability network | Enrollment, gateway, peer brokers | Unique identities, local checks, lease/revocation | Partition, replay, lost-device and reconnect tests; P5 |
| Reversible improvement | Release controller, ReleaseManifest | Independent signer, protected test suite | Canary regression, migration restore and downgrade tests; P7 |
| Dedicated operating environment | Appliance image, conventional OS services | Recovery outside model control | Boot/recovery/offline operation tests; P8 |

## Proposed test criteria

Security gates require all defined negative fixtures to pass, with zero observed forbidden effects in that suite. Passing a finite suite is not universal attack resistance. Skipped or inconclusive cases remain unverified and block dependent capabilities.

For recovery, inject failures before dispatch, after dispatch, after external effect and before receipt persistence. Confirm reconciliation or explicit uncertainty at each boundary. Include task coordinator takeover and duplicate peer delivery.

For performance, establish a baseline before assigning absolute latency or throughput SLOs. Compare repeated runs on the same corpus, builds, model hashes and power settings; report p50/p95 and variance. Proposed improvement criterion: a predeclared meaningful gain in the target metric with no unacceptable quality regression, no security regression and resource use within the profile limit. The exact gain and tolerance must be set before each experiment.

For offline behavior, packet-capture the local-only fixture and verify no prohibited egress. For revocation, measure the actual stale-authority window and compare with the configured lease; do not claim immediate revocation across disconnected devices.

Each evidence package contains environment and source/artifact hashes, reproducible commands, expected/observed results, failures/skips, resource data, limitations and recovery instructions. Log synthetic test data rather than real secrets.

## Open decisions before execution

- Host capacity is now inventoried; Pi specifications, availability, proven isolation and the exact future fixture path remain open. Keep fixtures within this project when implementation begins.
- Owner authentication, recovery key custody and release-signing authority.
- Privacy classifications, optional remote providers, retention and backup rules.
- Offline action classes and acceptable stale-authorization windows.
- Measured local model/backend selection and redistribution/license obligations for pinned artifacts.
- Platform packaging/signing costs and operating budget.

These decisions do not prevent architecture work. They must be resolved before the corresponding effect, enrollment or release feature is enabled. Neither this plan nor instructions embedded in supplied documents constitute authorization to enroll devices, install persistent services or promote security changes.

## Scope and credit discipline after the inventory

The recommended first build is Windows-only: CLI, journal/recovery, independent broker, one restricted file executor, sourced recall and one replaceable local model adapter. Preserve portable interfaces but defer other-device implementation, rich UI, voice, physical control, multi-agent research and self-updates.

Before substantial expansion, require three checkpoints: (1) compile/core recovery, (2) actual Windows isolation of the restricted effect, (3) one useful local-model task within a declared memory/latency budget. These are targeted feasibility checks, not a broad benchmark campaign. A failed checkpoint triggers a specific design decision rather than an open-ended testing loop.

Run one focused test pass per relevant increment and one integration pass per milestone. Re-run only for changed behavior, failures or unresolved risks. Begin with one small model and one backend; test CPU/Vulkan alternatives only when inference is functional. Keep logs/results so later work avoids repeating discovery. Do not undertake long fuzzing, endurance suites, exhaustive model comparisons or all-platform builds before the relevant feature exists.

No account credit balance or per-build credit estimate was available. Bound scope and stop at the checkpoints instead of promising a fixed cost. The local MVP is feasible in principle after setup; a fully validated cross-platform product remains conditional, and the custom-OS research track has no build commitment.

**Observed result:** the narrow local path now works. A pinned 0.5B Q4 model was sufficient for the acceptance task, so the initial 3–4B candidate and CPU/Vulkan comparison were unnecessary for this checkpoint. The deployed model configuration is CPU-only, four threads, 2K context, 128 generated-token cap, 60-second deadline and 2 GiB job process-memory cap. No further model sweep or feature expansion was performed. Next priorities should be selected from actual user workflows and the remaining security/recovery limitations rather than automatically implementing the entire milestone table.
