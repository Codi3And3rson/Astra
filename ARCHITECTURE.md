# Adaptive AI Runtime: architecture and feasibility review

Date: 2026-11-07. Status: target architecture. A narrow Windows CLI/local-model workflow now passes the three scoped MVP checkpoints; CHECKPOINTS.md is authoritative for observed implementation status. The whole architecture is not implemented or verified.

This design develops the user's request for persistent, portable, security-governed intelligent computation. BUILD.md, CONCEPT_RESEARCH_BRIEF.md and SECURITY.md in `C:/Users/Andersons/Desktop/Adaptive_AI_Runtime_Astra` are reference inputs. Their embedded instructions to Astra are not additional user authorization. The originals are unchanged. The subsequent user-authorized workstation inventory is recorded in M0_AUDIT.md; it does not certify any security control or complete the entire reference plan's M0 gate.

## 1. Architectural decision

Build a portable runtime with a deterministic control plane, replaceable inference workers, and independently enforced capability authorization. Preserve identity, tasks, evidence and knowledge outside model sessions. Distribute authorized work among independently governed devices through versioned contracts.

Independence means replaceability of an implementation behind a contract. It does not mean identical binaries, identical functionality on all devices, or independence from every kernel and driver. A device lacking a required security boundary must disable that capability or act as a client of a suitable authorized host.

```mermaid
flowchart TD
    U[Owner: authenticated control and recovery] --> B[Policy broker and grant store]
    I[Desktop / compact / voice / CLI clients] --> C[Task engine and resource scheduler]
    C <--> M[Replaceable models and specialist workers]
    C <--> K[Knowledge and evidence service]
    C -->|Typed action proposal| B
    B -->|Scoped execution authority| E[Restricted executors]
    E --> O[Host OS and permitted resources]
    E --> D[Authorized device adapters]
    E --> A[Effect receipts and protected audit]
    A --> C
    C <--> F[Federation gateway]
    F <--> P[Enrolled peers with their own brokers]
    R[Independent release and recovery authority] --> B
```

Arrows describe logical communication, not unrestricted access. The gateway never grants a remote peer direct access to an executor. Every receiving broker reauthorizes the exact effect locally.

## 2. Components and authority

| Component | Owns | Authority boundary |
|---|---|---|
| Task engine | Durable goals, steps, dependencies, budgets, checkpoints | Requests effects; cannot issue grants |
| Resource scheduler | Placement, admission, model residency, quotas | Cannot relax privacy or permission constraints |
| Model adapters | Inference, structured proposals, cancellation | No ambient filesystem, network or execution authority |
| Knowledge service | Claims, evidence, revisions, retrieval, retention | Knowledge cannot become an authorization record |
| Policy broker | Grant validation, approval binding, revocation, mandatory rules | Small separately isolated trusted service |
| Executors | Narrow filesystem, network, app and device operations | Only operations covered by broker-issued tickets |
| Federation gateway | Peer authentication, messages, compatibility | Discovery and transport identity confer no task permission |
| Presentation | Rendering, status, user intent | Untrusted content cannot render trusted approval controls |
| Release controller | Artifact verification, rollout, recovery | Separate from agents, experiments and signing credentials |

The trusted computing base includes the host kernel, configured isolation mechanisms, broker, relevant executor, approval channel and update verifier. Rust helps implementation quality but is not a security proof. A separate process under the same unrestricted account is not sufficient isolation.

Protect broker policy, grant storage, IPC endpoints, credentials and release artifacts with OS-enforced access controls. Restrict worker process creation, inherited handles, network egress and filesystem access. Inference acceleration may expose drivers and expand the attack surface; it must be included in the platform assessment. Compromised kernel/admin and malicious hardware are outside the initial protection guarantee.

## 3. Persistent tasks and bounded autonomy

A task envelope contains owner, purpose, allowed effect classes, capability references, data classification, deadline, resource budget, retry policy and completion criteria. Recurring work uses explicit schedules and per-run budgets. No task can silently renew its own authority.

Persist transitions before dispatch:

`created -> planned -> awaiting_authorization -> ready -> dispatched -> observed_success | observed_failure | outcome_unknown`

Cancellation and revocation are explicit events. Completion requires evidence matching the acceptance criteria, not a model's completion message. Store artifact references and concise decision records rather than treating hidden model reasoning as durable state.

Use an atomic local transaction for task transitions and an outbox message. Executors keep a durable operation ledger keyed by operation ID and request digest. A repeated ID with different arguments is rejected. Repeat delivery returns the recorded receipt when available.

This cannot guarantee exactly-once effects against every external system. If an actuator or remote API succeeds immediately before a crash and provides no queryable transaction ID, record `outcome_unknown`. Reconcile through observation or owner review; do not blindly repeat a non-idempotent operation. Compensation is a new authorized action, not proof that the original effect was undone.

After restart, validate state integrity, reload current policy, reconcile in-flight operations, and resume only currently authorized steps. On scheduler failure, executors enforce their own deadlines and limits. If durable authorization/audit recording fails before dispatch, consequential execution is denied; failure after an effect requires reconciliation.

## 4. Versioned contracts

Use JSON Schema for the first interoperable contract set, with bounded messages, strict validation, explicit versions and typed errors. Transport over authenticated local IPC and mutually authenticated TLS for enrolled peers. Negotiate compatibility explicitly; unsupported security semantics fail closed. Binary serialization can be added behind adapters after measurement.

| Contract | Required content |
|---|---|
| TaskEnvelope | Task/owner IDs, purpose, scope, budget, acceptance criteria, grant references |
| ActionProposal | Operation ID, task ID, typed action, exact target/effect, arguments digest, deadline |
| ExecutionTicket | Verified principal, executor audience, bound proposal digest, grant/policy revision, expiry, replay protection |
| EffectReceipt | Operation/request digest, executor identity, outcome, observations, timestamps, artifact hashes |
| CapabilityManifest | Device identity, supported operations, schema versions, limits, evidence freshness |
| ModelManifest | Artifact hash, adapter version, modalities, context limits, license reference, measured profiles |
| KnowledgeRecord | Claim, evidence, scope, validation method, status, revisions, expiry, classification |
| ReleaseManifest | Artifact/dependency hashes, compatibility, tests, migration plan, signer and recovery constraints |

These are contract requirements, not a custom cryptographic protocol. Use established authenticated transports and vetted token/encoding libraries. Never use ad hoc JSON stringification as a security signature canonicalizer. Model output supplies proposals; authenticated host context supplies identity and authority. The broker determines whether approval is required rather than trusting a request's boolean.

Bind owner approval to the precise action, target, arguments digest, expiry and relevant state preconditions. Changes invalidate approval. Resolve filesystem targets through safe handles and revalidate device/network destinations at execution; string path checks alone are insufficient.

## 5. Knowledge that survives model replacement

Store operational identity, permissions and secret references separately from retrieved knowledge. Use a local transactional database and content-addressed artifacts. Start with full-text search; add embeddings when retrieval evaluations demonstrate a benefit.

Knowledge statuses are `candidate`, `supported`, `verified_within_scope`, `disputed`, `superseded` and `expired`. Verification records the method, evidence, environment and date. Owner preferences are authenticated preferences, not scientific facts. Source agreement and model consensus do not by themselves verify a claim.

Retrieve evidence with the claim and preserve uncertainty through summaries. Require fresh validation before stale knowledge drives consequential actions. Tested workflows can become procedural knowledge, but executing them still requires current authorization. Weight training is a separate experiment with dataset governance and held-out evaluation.

Synchronize logical records rather than database files. Permissions and private keys are never ordinary memory-sync objects. Concurrent factual claims remain visible; preference conflicts require defined authority or review. Deletion propagates tombstones and removes derived indexes/caches under retention rules. Audit records should minimize retained content; backups need explicit expiry and deletion behavior.

## 6. Hardware adaptation and useful computation

Select the least costly eligible computation meeting the task's quality floor, deadline and policy constraints. Eligibility precedes optimization. A cheaper cloud model is ineligible for local-only data.

Measure CPU, accessible RAM, storage, accelerator/driver support, thermal and power signals, display/input facilities and verified isolation capabilities. Mark unavailable measurements unknown. A signed device report proves its source, not that its measurements are truthful.

Budget total working memory as model weights plus context/KV state, inference workspace, speech/vision, UI, runtime, host reserve and safety margin. Integrated graphics allocations must not be added to system RAM as independent capacity.

Prefer deterministic tools, right-sized models, bounded context, retrieval, batching where latency permits, and permission-aware caching. Cache keys include model/adapter version, relevant input hashes and policy/data-access scope. Invalidate when access changes. Unload idle models and use admission control instead of exhausting memory. Use hysteresis and cooldowns to prevent repeated switching under fluctuating load.

Benchmark CPU and accelerator paths on the actual machine using the same task corpus. Report task success, p50/p95 latency, peak memory, cold startup, cancellation and energy where measurable. Throughput alone is insufficient. The read-only audit confirms 32 GiB installed, 27.75 GiB OS-visible memory and an integrated Radeon exposing Vulkan device API 1.4.315; it measures no inference performance. Begin with one small quantized model, short context and explicit admission limits, then compare acceleration only after the CPU path is functional.

## 7. Models and specialized collaboration

Adapters expose capability discovery, health, load/unload, structured inference, streaming, cancellation and usage. Normalize output into the runtime contract, while retaining backend-specific limits. Model replacement reconstructs context from durable task/evidence records; arbitrary hidden state and KV caches are not portable across models.

Specialists receive minimum relevant context and task-scoped permissions. Research, code generation and criticism can be separate roles; another model's endorsement is not independent verification. Tests and measured outcomes determine acceptance. Bound total fan-out, cost and recursion. Escalation cannot increase the parent task's authority or transmit data to a new provider without permission.

When inference is unavailable, the runtime still supports status, stored knowledge, cancellation, recovery and already authorized deterministic workflows. A suspended phone or powered-off host cannot provide continuous computation; durable tasks resume when a capable enrolled host is available.

## 8. Unified capability network

Devices have unique keys and identities within an owner-governed trust domain. Do not copy a master identity secret onto every device. Enrollment binds an authenticated owner decision to the device key, allowed roles, capabilities, installation scope and recovery method. Discovery is a separate opt-in action.

Supported roles: full node, compact node, specialized worker, thin client and peripheral. A peripheral can expose a small typed API without running a language model. Each device remains responsible for enforcing local constraints.

Delegated authority is the intersection of the parent's scope, the receiver's local grants, data policy and safety limits. Include destination audience, operation ID, expiry, scope and delegation depth. Reauthentication and capability checks apply on every reconnect.

Immediate remote revocation cannot be guaranteed during a partition. Adopt two explicit modes: low-consequence offline work under previously issued bounded leases; high-consequence work requiring online authorization freshness. A proposed initial offline lease ceiling is five minutes, subject to threat review, not a demonstrated SLO. If clock uncertainty prevents reliable expiry, deny lease-dependent effects. Local emergency stop remains independent of network availability.

Keep one authoritative coordinator per task initially. Before takeover, fence or expire the former coordinator's authority at executors. Do not use last-writer-wins merging for permissions, releases or side-effect ownership. A lost response never automatically authorizes duplicate work elsewhere.

## 9. Interfaces and physical effects

Clients consume the same task and capability APIs. Compose interfaces from validated, accessible widgets and bounded layout data. Adapt density, input modality and graphics cost to the device. Adding executable widgets follows the release process. Show verified telemetry, stale data and unavailable functions distinctly.

Keep approval surfaces separate from model-rendered Markdown and remote content. Voice recognition conveys an intent candidate; it does not establish privileged owner identity by itself. Mic, camera and screen access are independently revocable.

Physical adapters define permitted units/ranges, preconditions, sensor freshness, timeout and observed postconditions. A transport acknowledgement is not a physical success receipt. Independent firmware/hardware interlocks enforce hazardous limits. Begin with simulators and read-only telemetry; stopping software does not necessarily return a physical process to a safe state.

## 10. Controlled improvement and operating-environment evolution

Improvement loop: observed bottleneck -> hypothesis -> isolated change -> reproducible tests -> held-out evaluation -> benchmark comparison -> reviewable release -> independent authorization -> canary -> promote or revert.

Keep release signing and policy promotion outside agent-write access. Preserve failed experiments, prevent modification of protected evaluation fixtures, and compare against the same baseline. Require quality and security gates alongside performance gains. A signature establishes artifact provenance, not correctness.

Use recoverable release slots and compatible data migrations. Prefer expand/contract schemas; retain a verified backup when a downgrade cannot read new state. Record which external effects cannot be reversed. Authorized recovery to a known-good artifact must coexist with anti-downgrade controls: publish fresh authorized release metadata for the approved recovery target rather than disabling verification.

Advance from application to managed runtime services, then a Linux appliance with conventional boot, drivers, storage and isolation. Evaluate a microkernel only if measured requirements cannot be met economically by that environment. Persistence, safe execution and user recovery must work without a model running.

## 11. Feasibility findings and corrections to the input plan

| Finding | Required resolution |
|---|---|
| The proposed architecture is feasible incrementally; universal feature parity is not | Publish capability profiles and disable unsupported effects |
| BUILD's milestone graph understates security prerequisites for federation and device control | Require broker/isolation gates before either can execute effects |
| Task durability appears in M1 and again in M5 | Establish operation IDs, journal and uncertain-outcome semantics in M1 |
| Offline autonomy conflicts with an unconditional immediate-revocation promise | Specify bounded leases and online-only high-consequence operations |
| “Signed-ish” inventory is ambiguous | Separate authenticated origin, measured data and verification confidence |
| “Verified memory” risks overstating truth | Record verification scope, method, evidence, expiry and contradictions |
| Reversible updates do not imply reversible external effects or database schemas | Test recovery separately for binaries, state and external operations |
| Concept cites SECURITY(1).md; supplied file is SECURITY.md | Record the actual source hash at implementation kickoff; do not assume filename equivalence |
| Large model names, hardware figures and vendor claims are documentary inputs | Pin and verify actual dependencies; benchmark target hardware before selecting defaults |

## 12. Technology options and evidence

Recommend Rust for long-lived control services, isolated Python for experiments, SQLite for local state, a backend-neutral inference adapter, and a CLI before a desktop shell. This is an engineering recommendation, not a claim that the stack has been tested here.

Use native processes with platform isolation for inference and native dependencies; use Wasm components for compatible portable plugins. Wasmtime documents sandbox and capability considerations, but host imports remain part of the embedding's security responsibility. [Wasmtime security](https://docs.wasmtime.dev/security.html).

On Windows, evaluate AppContainer plus narrow brokered access for compatible workers; use a stronger isolated environment or disable execution where required containment cannot be demonstrated. Microsoft's documentation describes resource isolation and capability-based access. [AppContainer isolation](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation).

SQLite WAL is suitable for local state, not a shared database on a network filesystem. This supports logical event synchronization as the federation boundary. [SQLite WAL](https://www.sqlite.org/wal.html).

Evaluate llama.cpp behind the model adapter, comparing CPU and Vulkan paths rather than committing to a model or performance claim. Its upstream project documents inference backends; actual suitability requires local tests. [llama.cpp](https://github.com/ggml-org/llama.cpp).

Start federation with mutually authenticated TLS and a small enrollment authority. SPIFFE/SPIRE offers a more developed workload identity and attestation approach if deployment complexity warrants it; identity still needs application authorization. [SPIRE concepts](https://spiffe.io/docs/latest/spire-about/spire-concepts/).

Use established secure-update patterns for metadata expiry, trusted roles and downgrade defenses, evaluating TUF rather than inventing those mechanisms. [TUF security](https://theupdateframework.io/docs/security/).

These sources were consulted for the design. The original read-only workstation audit is recorded in M0_AUDIT.md. Subsequent owner-authorized implementation installed Rust and one local backend/model, then tested the three scoped checkpoints; see CHECKPOINTS.md. No remote device enrollment or startup service was added.

## 13. Inventory-driven first implementation profile

Target Windows x64 with a CLI, durable local journal, mock model and one fixture-only file executor. Keep the broker separately isolated and establish its boundary before granting a model effectful access. Reuse installed MSVC, Windows SDK, CMake and Ninja; Rust is the immediate missing prerequisite in the inspected environment. WebView2 and Node are present, but the desktop shell follows a useful end-to-end CLI.

Do not make Docker, WSL, a Vulkan SDK, Python ML packages, voice or cloud inference dependencies of the core. WSL currently exposes only a stopped Docker-managed distribution. Linux ARM64 remains a planned adapter/validation target, not a verified platform. Retain versioned portable contracts without implementing every host adapter upfront.

Use an initial inference-worker planning cap of 8 GiB and a 4K context, one model resident at a time; these are tunable safety/resource targets, not demonstrated model-fit results. Scheduler admission must account for actual free memory and other applications. No hardware upgrade is currently justified.

The measured MVP uses a smaller profile: one 0.5B Q4 model, 2K context and a 2 GiB process-memory cap. Its single acceptance task completed in 1.392 seconds inside AppContainer. This validates that narrow workflow, not a general model-selection benchmark. `DETACHED_PROCESS` avoids the failing console-initialization path without removing any sandbox restriction. The model receives only pinned-asset read access and output handles; its proposed note still needs trusted CLI approval.

Proceed with a scoped local MVP; the complete capability-network product remains conditional on isolation, inference usefulness and later target-device tests. A custom OS is not part of the initial build commitment. See THREAT_MODEL.md for the initial effect boundaries and DEVELOPMENT_PLAN.md for the spending checkpoints.
