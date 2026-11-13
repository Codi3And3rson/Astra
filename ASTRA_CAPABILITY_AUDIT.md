# Astra capability audit - active development

**The full MVP is not complete.** This document supersedes the earlier notes-only audit. Source implementations now exist for all eight capabilities. Existing installed binaries and the active user runtime have not been upgraded.

## Implemented and exercised

| Capability | Current implementation and evidence | Outstanding acceptance |
| --- | --- | --- |
| Restricted terminal | cmd built-ins and a headless Windows PowerShell host run inside capability-free AppContainer. Exact approvals, enrolled project folders, captured streams, exit codes, deadlines, cancellation, memory/process/output limits, immutable history. A real Qwen3.5-generated command was validated, separately approved, executed and verified. | Finish native UI regression and release coverage. Child processes remain denied; arbitrary external executables are outside the supported adapter scope. |
| Project intelligence | Approved folder enrollment/revocation; bounded text index, language extensions, dependency/reference lines, source reads/search; search refreshes the index; optimistic hash checks; small-file replacement through the restricted worker; backups and readback verification. PowerShell and cmd can read an enrolled project using temporary per-task ACLs which are removed afterward. | Actual Qwen diagnosis/edit/restricted verification and process-crash backup/approved repair passed. Broader language/dependency analysis and full native interaction coverage remain; edits are limited to small UTF-8 files. |
| Durable routines | Approved persistent definitions, one-time/recurring schedules, explicit named events, pause/resume/delete, missed-run coalescing, durable run/task history, bounded read retries, no automatic consequential effects. Desktop polls the scheduler every 30 seconds while open. | Restart/event/retry and interrupted-dispatch integration tests passed; full native recovery UI coverage remains. No OS service or execution while Astra is closed. |
| Research browser | Scoped public HTTP(S), DNS address validation and pinning, proxy exclusion, bounded responses, HTML extraction, source URLs/timestamps, multiple sources, configurable Wikipedia-compatible search, bounded GET retries. Remote text never becomes authority. | Live search-provider and sourced Qwen synthesis passed; full native workspace coverage remains. Failed requests, retries and cancellation are tested. Redirects require fresh URL approval. |
| Local services | Explicit IP endpoint registration, exact HTTP method/path permissions, health/read/write calls, bounded retries/timeouts, connection state and revocation. | Cancellation and loopback disconnection regressions passed; full native UI coverage remains. |
| Device network | Explicit local URL discovery (no subnet scan), HTTP device adapter, real Windows BLE enumeration/pairing/GATT read/write adapter, per-device characteristic scope, revocation, simulator. | Physical LAN remains unverified; authorized loopback tests are not physical LAN evidence. Physical BLE read succeeded; physical writes were not authorized and were not attempted. |
| External integrations | Modular scoped HTTP adapters, authenticated reads and explicitly approved writes, DPAPI user-bound credential storage, redaction, connection state and credential deletion on revoke. Live httpbin sandbox authentication/read/write/revocation passed. | Cancellation passed; full native UI coverage remains. Supported bearer-token providers do not require OAuth; OAuth-only providers are not implemented. |
| Local notes | Existing exact approval, create, persistence, recall, fresh-draft editing and recovery retained. Core integration regression passes. | Combined notes/security regression passed. In-place note edit/delete are not exposed. |
| Unified orchestration | Shared proposal validation and approval ledger, eight-entry availability registry, ordered workflows with prerequisite enforcement, per-step approvals, model-to-tool JSON proposals, persistent histories. | Actual model-driven project correction and sourced research passed; comprehensive native UI acceptance remains. |
| Release | Isolated optimized runtime and desktop builds created. Active installation preserved. | 0.3.0 candidate MSI and isolated extracted-payload checks passed. Full clean-machine/missing-WebView2/low-memory/upgrade/uninstall acceptance remains. Hyper-V access is denied for this account; Windows Sandbox is unavailable. |

## Physical device evidence

The user authorized a local-only temporary HTTP service and read-only investigation of two discovered Xbox controllers. The service bound only to 127.0.0.1, verified scoped discovery, DPAPI bearer-token authentication, explicit command approval, forbidden-operation denial and revocation, then shut down.

Controller 74:c4:12:b0:eb:e9 exposed real GATT services. Battery service 0x180F / characteristic 0x2A19 returned byte 22. Device-information and other service metadata were recorded. HID service enumeration returned access denied. Controller f4:6a:d7:82:b4:01 returned Unreachable for discovery and battery read. Neither controller received any write or pairing request. Both Astra registrations were revoked afterward.

See `evidence/authorized-devices.json` for actual requests, receipts, failures, capability UUIDs and classifications. `evidence/devices-acceptance.json` is explicitly simulator evidence plus Windows enumeration; it is not physical write verification.

## Evidence and tests

- `tests/checkpoints.py`: existing eleven core/notes/security integration groups.
- `tests/terminal.py`: exact approvals, cancellation, output bounds, private-file and child-process denials, uncertain-effect recovery.
- `tests/projects.py`: enrollment, indexing/search, stale-edit denial, restricted edit/backup/readback, both shells in project scope, revocation and ACL cleanup.
- `tests/routines.py`: persistence, missed schedules, no duplicate dispatch, fresh write approvals, controls and history.
- `tests/network.py`: local-service/LAN simulator protocol tests, SSRF/origin/redirect denials, two live research sources, DPAPI and live authenticated sandbox read/write/revoke.
- `tests/devices.py`: registered GATT simulator reads/writes/revocation and native enumeration.
- `tests/authorized_devices.py`: the specifically authorized loopback and real-controller read-only tests.
- `tests/workflows.py`: ordered independently approved terminal verification and persistent note record.
- `tests/capability_security.py`: bounded read retries, no write retries, no injected task creation, broker cancellation with honest uncertain-effect reporting.
- `tests/terminal_model_regression.py`: optimized Qwen3.5 cancellation, recovery and actual model-generated terminal proposal/execution.
- `tests/desktop_ui.mjs`: frontend controller and untrusted-content regressions. All operation forms and registry/schema parity pass. Native visual review confirmed the corrected project form layout and capability library.

Test results are stored under `evidence/`. Do not infer PASS merely from a test file existing; inspect its report and latest execution.

## Security and operational constraints

The isolated model never has network, credential or device authority. Those effects are narrow approved host-side broker operations. Credentials are DPAPI-encrypted and supplied over stdin, not command arguments. Plain HTTP bearer tokens are allowed only on explicitly enrolled loopback test endpoints; other authenticated endpoints require HTTPS.

PowerShell is hosted inside AppContainer without console initialization. The original Windows PowerShell executable silently skipped scripts when detached; enabling a hidden console failed initialization. Neither path is used. The bundled host verifies its AppContainer token and the broker verifies its embedded binary hash.

Project shells use a temporary per-task profile and read grants only to the bounded enrolled project snapshot. A project-rooted PowerShell drive avoids granting access to parent directories. Pending grants are recorded for cleanup after interruption. An abandoned traversal-grant probe in a disposable test runtime was removed and reconciled; the implementation does not grant parent-directory traversal permissions.

HTTP responses are limited to 1 MiB and retained text to 32K characters. Terminal capture retains 64 KiB per stream and terminates output floods. Cancellation first requests cooperative termination; after a short grace period the owner launcher terminates the broker and records outcome_unknown where a remote/file effect may already have occurred. No uncertain effect is automatically retried.

MVP status remains withheld until every required gate passes. Clean-machine release tests and missing physical coverage must never be reported as simulated or loopback passes.

## Latest candidate

See [Astra 0.3.0 candidate](ASTRA_0_3_CANDIDATE.md) for packaging, exact remaining equipment requirements and acceptance classifications. Additional reports cover actual model-driven project correction, live sourced synthesis, actual process-crash recovery and isolated MSI payload lifecycle. These do not replace physical LAN or clean-machine acceptance.

## Native and local regression follow-up — 2026-11-09

See `evidence/native-ui-regression.json` for actual native coverage across all seven navigation destinations and all eight capability workspaces, including manual draft creation, preview cancellation, revocation, model cancellation/recovery, persisted appearance, minimum-size layout and broker disconnection/reconnection. Full UI acceptance remains incomplete for final native owner permission confirmation and terminal execution; CLI enforcement tests pass. `tests/runtime_paths.py` verifies sandbox identity across slash and case aliases. `evidence/model-memory-recovery.json` records actual allocation failure under a 1 GiB process limit and successful normal-profile recovery; it is not physical low-RAM host acceptance. All six additional capability regression suites and final extracted MSI payload checks were rerun after the identity repair. Physical-device and clean-machine acceptance remain incomplete.
