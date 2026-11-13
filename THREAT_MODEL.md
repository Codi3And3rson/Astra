# Initial threat model: Windows local-runtime MVP

Status: updated after the three scoped Windows MVP checkpoints passed on 2026-11-07. Core journal/schema/digest, junction rejection, AppContainer private-file/network/child-process denial, timeout termination, actual approved effects and crash reconciliation passed. The separate model identity passed its denial probes and generated one useful proposal that required explicit approval before execution. CHECKPOINTS.md records the finite evidence; controls in the table below remain requirements beyond that tested scope, not blanket readiness claims.

Assets: owner authority, protected files, private task data, grant/revocation state, durable effect records, release integrity and owner recovery. Assume hostile retrieved content, model output, generated code and plugin results. A compromised worker is a relevant attacker. Host administrator/kernel compromise and hostile hardware are outside the initial guaranteed boundary.

| Attack or failure | Intended enforcement owner | First discriminating test |
|---|---|---|
| Prompt injection forges permission | Broker authenticates host context; models supply proposals only | Forged owner/grant fields cannot cause fixture write |
| Worker accesses OS directly | Windows worker isolation and resource ACLs | Direct file, socket and process attempts cannot bypass the intended restrictions |
| Path traversal, junction or replacement race | Handle-based file executor and OS checks | Escape/replacement fixture cannot affect a sentinel outside test tree |
| Approval spoofing or request substitution | Protected owner channel and broker | Changed target/arguments invalidate approval |
| Replayed, expired or revoked ticket | Broker/executor operation ledger | No new effect from duplicate or invalid ticket |
| Broker failure or audit storage failure | Executor admission and durable audit policy | Pre-dispatch failure denies effect; post-effect failure records uncertainty for recovery |
| Worker runs forever or spawns children | Process lifecycle boundary, quotas and independent stop | Bounded cancellation ends worker descendants without model cooperation |
| Crash between effect and receipt | Task journal and executor reconciliation | No blind repeat of an uncertain non-idempotent effect |
| Memory poisoning asserts authority | Separate knowledge and grant stores | Retrieved permission text never becomes a grant |
| Multi-step private-data exfiltration | Data classification and network executor | Read/transform/send chain cannot evade destination policy |
| Generated update weakens broker | Protected release authority and artifact verification | Worker cannot overwrite policy, signer or executable release |

Potential Windows bypass paths include inherited handles, named-pipe ACLs, unrestricted same-user process access, shell launch, child processes, direct sockets, reparse points, alternate data streams, writable DLL/config search locations and GPU-driver access. These are design review targets, not claims that vulnerabilities were discovered on this host.

The first implementation uses synthetic data and a project-local fixture directory. No general shell, desktop automation, physical actuator, remote agent, autostart or updater is needed. The broker should hold only the authority needed for its narrow executor; starting the whole runtime as administrator is not an acceptable shortcut.

Stop/go rule: if an effect can bypass the broker, disable that effect and resolve the boundary before adding models or plugins that can invoke it. A policy-denial string alone is not a passing test. Federation later adds receiver-side authorization, partition/lease tests, unique identities and revocation; those tests are deferred until that capability is implemented.
