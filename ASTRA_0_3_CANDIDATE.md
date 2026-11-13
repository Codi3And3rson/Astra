# Astra 0.3.0 development candidate

This is an eight-capability development candidate, **not an MVP release**. The existing installed application, active ledger, model selection and appearance profile have not been replaced. The candidate retains the production application identifier for eventual upgrade compatibility.

## Verified software scope

- Restricted cmd built-ins and headless PowerShell run in AppContainer. Commands have exact approvals, scoped working directories, bounded output and resources, deadlines, cancellation and receipts. Child executables are denied. Direct `.ps1` loading can fail Windows AuthorizationManager checks; the approved project verification reads the enrolled file into an in-process script block within the same sandbox. There is no host execution fallback.
- Project enrollment, bounded indexing/search, file reads, hash-bound restricted edits, durable backups and readback verification work. An actual Qwen inference identified a synthetic arithmetic defect, proposed its correction, and a separately approved PowerShell verification returned `3`; a separately approved note recorded the result. Actual process-crash tests retained the backup and required a fresh approved repair.
- Routines persist, coalesce missed schedules, support explicit named events and bounded read retries, and retain history. Interrupted dispatches are marked for review rather than replayed. Consequential steps require fresh approval. The desktop scheduler runs while Astra is open, not as an operating-system service.
- Live research retrieval, configured Wikipedia search and actual Qwen source comparison passed. Reports include source URLs and retrieval times, label model analysis, disclose bounded excerpts/generation and remain unapproved note proposals.
- Local HTTP APIs and external bearer-token APIs have exact method/path scopes, bounded requests, DPAPI credentials and revocation. Live authenticated sandbox read/write passed. Loopback tests verified missing credentials, permission denial, commands and disconnection. GET retries are bounded; writes are never retried automatically.
- BLE simulator read/write tests and native read-only controller evidence are separate. Revocation can also remove connection configuration while preserving the immutable operation history.
- Notes, ordered multi-capability workflows, independent approvals, model cancellation, untrusted-content handling and all capability operation forms pass their software regressions. Native regression covered every navigation destination, capability workspaces, proposal creation/revocation, memory recall, approval previews, persisted appearance, actual Qwen cancellation/recovery and broker disconnection/reconnection. See `evidence/native-ui-regression.json` for exact scope and remaining manual permission/terminal interaction checks.

## Candidate and reproducible checks

`dist/Astra-0.3.0-x64.msi` is unsigned. It includes the optimized broker/worker/desktop, pinned backend and Microsoft's signed offline WebView2 installer. Model weights remain external. The build does not install the candidate.

```powershell
& "$env:USERPROFILE/.cargo/bin/cargo.exe" build --release --locked --target-dir .checkpoints/build
& "$env:USERPROFILE/.cargo/bin/cargo.exe" build --release --locked --manifest-path desktop/Cargo.toml --target-dir .checkpoints/desktop-build
python installer/build.py 0.3.0 --runtime-dir .checkpoints/build/release --desktop-dir .checkpoints/desktop-build/release
```

Remove any test `TAURI_CONFIG` override before the production-identity desktop build. Administrative MSI extraction is followed by `tests/candidate_payload.py`; this verifies binary/backend hashes, isolation, packaged PowerShell execution and note preservation across profile cleanup/reinitialization. It does **not** test installation, upgrade or uninstall.

Key reports: `evidence/project-model.json`, `sourced-model.json`, `terminal-model-regression.json`, `capability-recovery.json`, `capability-security.json`, `authorized-devices.json`, `candidate-payload.json`. Other capability reports are indexed in `ASTRA_CAPABILITY_AUDIT.md`.

## Remaining acceptance gates and exact equipment

1. **Physical LAN:** an additional real device on the authorized private LAN exposing a documented HTTP(S) API. Supply its literal private IP/port, permitted discovery/health/read paths, authentication method and a safe command with observable readback if command coverage is desired. A second computer or development board hosting that documented API is sufficient. Same-machine loopback does not satisfy this gate.
2. **BLE:** the Xbox controller at `74:c4:12:b0:eb:e9` already supplied successful real GATT service discovery and battery read (`180F` / `2A19`, byte `22`). The other controller was unreachable. Neither pairing nor physical writes were attempted. No extra BLE hardware is needed for the demonstrated read-only acceptance. If physical write validation is required, use an authorized BLE peripheral with documented service/characteristic UUIDs, Read and Write properties, bounded payload format and reversible observable state (for example a development board running a documented test GATT service). The discovered Xbox vendor write characteristic is not an authorized test target.
3. **Clean Windows:** a disposable Windows 11 x64 machine or accessible VM, including a snapshot without WebView2 and one with the previous Astra version and fixture user data. Verify offline dependency installation, first launch, upgrade, uninstall/reinstall, user-data/settings preservation and recovery. Windows Sandbox is unavailable here and Hyper-V access is denied to this account.
4. **Low memory and UI:** actual Qwen failed allocation under a 1 GiB process job limit and recovered under its normal profile (`evidence/model-memory-recovery.json`). This does not establish physical low-memory-machine acceptance. Native UI checks passed within the documented scope; final owner permission confirmation and terminal execution through the UI still need manual coverage. Their broker/CLI permission, execution and cancellation tests pass.

Do not run the older installer lifecycle/uninstall scripts against the working installation merely to obtain a green report. Those scripts target the active per-user installation. No physical-device or clean-machine gate is converted into a simulator or payload-only pass.

Candidate MSI SHA-256: `0d32f60ed043fcd1f688e82de633057d9650a82172e384aac076988f08507e45`. Final extraction was verified in `.checkpoints/msi-extract-ui-final-0.3.0`. Reuse a fresh extraction directory when rebuilding the same MSI version; Windows Installer may retain older files in an existing administrative image.

Native regression fixes also preserve the ledger sandbox identity across Windows path aliases, show errors inside modal dialogs, scope endpoint history by adapter, refresh revoked/failed operations, order recent activity chronologically, select correct adapter defaults, and keep the composer visible at the minimum client size with 120% scale. The runtime retains its established profile name in ledger metadata; existing ledgers adopt the identity used on their first open with this build. Installed startup revalidates isolation and model grants after binary changes.

Current gate-by-gate status and exact equipment/actions/evidence: [Acceptance matrix](ASTRA_ACCEPTANCE_MATRIX.md). The 2026-11-09 preflight found the owner-confirmed Pi but SSH authentication is blocked; fresh BLE retries failed despite the earlier successful physical read. Clean Windows and human-native checks remain blocked on a disposable target/operator.

Physical LAN follow-up: actual authorized Pi GET `/health.json` now passed through the candidate broker, with method/path denials, revocation and durable matching response evidence. Cancellation raced a fast response and remains unverified; authenticated writes and outage recovery remain open. See [Physical LAN acceptance](PHYSICAL_LAN_ACCEPTANCE.md). The earlier SSH blocker is historical; the owner reports SSH now works.

A later endpoint-scoped TLS development candidate is staged separately in `.checkpoints/tls-candidate/dist` (original `dist` MSI preserved). Its hashes and passed local regressions are in `evidence/tls-candidate-summary.json`; deployment instructions are in `PI_HTTPS_ACCEPTANCE_RUNBOOK.md`. No physical HTTPS acceptance is claimed.
