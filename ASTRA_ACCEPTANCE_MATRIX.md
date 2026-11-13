# Astra 0.3.0 acceptance matrix

Latest result: defined physical LAN and final BLE read-only scope VERIFIED; manual native steps pending. See the final review sections. Earlier blocked/pending sections below are historical. MVP remains incomplete.

Updated 2026-11-09. **MVP INCOMPLETE.** Candidate SHA-256: `0d32f60ed043fcd1f688e82de633057d9650a82172e384aac076988f08507e45` (rechecked).

VERIFIED means the stated scope has actual passing evidence. PARTIAL means some requirements passed and some remain. BLOCKED means a specific prerequisite prevents the next test. NOT TESTED means no execution evidence exists. Prior results below were reviewed, not all rerun today. No simulator or loopback result counts as physical-device evidence.

## Current gate status

| Gate / defined scope | Status | Evidence and next requirement |
|---|---|---|
| Restricted terminal broker execution, permissions, limits and cancellation | VERIFIED | `evidence/terminal-acceptance.json`; prior native preview/receipt checks. Final human native execution is separate below. |
| Project analysis, approved edit, backup/recovery and verification | VERIFIED | `evidence/project-model.json`, `evidence/capability-recovery.json`; bounded UTF-8 edits, not unrestricted repository rewriting. |
| Durable routines, restart, retries and ordered independent approvals | VERIFIED | `evidence/routines-acceptance.json`, `evidence/workflows-acceptance.json`; scheduler requires Astra open. |
| Live research and sourced local-model synthesis | VERIFIED | `evidence/sourced-model.json`; sourced output remains a proposal. |
| Local services / loopback commands and permissions | VERIFIED | `evidence/authorized-devices.json` loopback section; does not satisfy physical LAN. |
| Physical LAN on authorized Raspberry Pi 5 (defined HTTP/HTTPS acceptance scope) | VERIFIED | Earlier physical HTTP read plus completed physical HTTPS authentication, reversible writes/readback, exact permissions, cancellation, outage recovery, revocation and cleanup. See latest review below and `evidence/physical-pi-https-review.json`. Port 8765 current availability remains unresolved separately. |
| Final physical BLE read-only acceptance | VERIFIED | Authorized controller 74:c4:12:b0:eb:e9: uncached discovery, battery [100], approval denial, revocation and post-revocation denial. Second controller remains PARTIAL; see `evidence/ble-readonly-review.json`. |
| Device Network overall (one LAN + one BLE target) | VERIFIED | Defined physical LAN scope and one authorized physical BLE read-only target passed. Optional second controller failures retained. |
| External authenticated read/write and credential revocation | VERIFIED | Prior live supported sandbox API tests; see `ASTRA_0_3_CANDIDATE.md` and network evidence. OAuth-only providers outside implemented scope. |
| Notes persistence, recall, proposal-only model output | VERIFIED | Core checkpoints and `evidence/native-model-task.json`; no implicit approval. |
| Eight UI workspaces and observed native regression | PARTIAL | `evidence/native-ui-regression.json`; navigation, forms, histories, cancellation/recovery, minimum-size 120% layout passed. Final human approval/execution steps outstanding. |
| Final manual native approval / terminal verification | PARTIAL | Note and guided terminal execution verified; native No path corroborated by screenshot, owner report and unchanged ledger. Cancellation, fresh revocation and restart/recall remain incomplete. See `evidence/manual-native-review.json`. |
| AppContainer / AEGIS / recovery software regressions | VERIFIED | Existing isolation, terminal, capability security/recovery reports; new BLE fixture also rechecked isolation. |
| MSI extracted payload, hashes and isolated payload lifecycle | VERIFIED | `evidence/candidate-payload.json`; explicitly not an installation or upgrade. |
| Clean Windows 11 install and missing-WebView2 dependency installation | BLOCKED | No disposable target available. Hyper-V WMI responds but `Get-VM` denies permission. WindowsSandbox executable absent; no ISO found in Downloads. |
| Upgrade, uninstall/reinstall and data/settings/model preservation | BLOCKED | Requires disposable target plus prior 0.2.2 installer (available locally) and fixture data. Never run active-installation lifecycle scripts on this PC. |
| Process-limited model allocation failure and recovery | VERIFIED | `evidence/model-memory-recovery.json`: real Qwen fails allocation at 1 GiB process limit, then succeeds normally. |
| Controlled low-memory Windows host | NOT TESTED | Current host has approximately 27.7 GiB RAM; process limit is not host memory pressure. Disposable VM/PC required. |
| Physical BLE writes / pairing | NOT TESTED | Not authorized and not required for the requested read-only BLE scope. Do not use Xbox vendor writes. A permitted LAN counter command can demonstrate physical-device command support. |

## Physical LAN: initial preflight plan (superseded for health read)

The later authorized health read has now been independently tested through Astra. Use `PHYSICAL_LAN_ACCEPTANCE.md` for current evidence and minimum remaining service requirements. SSH failure below describes the earlier preflight, not the owner-reported current SSH state.

### Original equipment and proposed counter-service plan

Equipment already identified: authorized wired Raspberry Pi 5 at `192.168.1.105`, this Windows host at `192.168.1.68`, same private subnet, existing SSH client and known host key. Still required: a working owner-managed SSH login, Python 3 on the Pi, and a permitted unused port (proposed 8765). No new hardware is presently required.

1. Owner can test `ssh codiejanderson@raspberrypi.local` in their own terminal and enter any password locally. Establish a usable key login or perform the deployment locally; do not paste credentials into chat. Do not bypass a changed host-key warning.
2. Once access works, read `/proc/device-tree/model`, hostname and interface address over SSH to confirm the target. Copy `tests/pi_acceptance_service.py` into a new temporary test directory owned by this SSH user. No system package/service changes, sudo, router forwarding or internet exposure.
3. Run `python3 pi_acceptance_service.py --bind 192.168.1.105 --client 192.168.1.68 --port 8765` on the Pi. Save stdout as the server evidence log. The script refuses non-Pi-5 hardware and public/wildcard/loopback bindings; checks the client source IP; supports only `GET /capabilities`, `GET /status`, and `POST /command` with `{"command":"increment"}`. State is an in-memory counter; no shell, GPIO or persistent file commands. Refresh addresses before deployment if DHCP changes them. The prepared service has only syntax validation so far, not a physical test result.
4. Use a new `.checkpoints` runtime with the candidate broker, init and isolation check. Propose/approve discovery of exactly `http://192.168.1.105:8765/capabilities`; register a `lan_device` connection permitting GET `/status` and POST `/command`. Confirm model and per-run nonce match SSH/server evidence.
5. Read counter 0. Attempt the command without approval: expect denial and no server request or counter change. Separately approve the exact increment body, execute once, then read counter 1. Re-running the same completed task must not increment again. Request an unlisted path: expect broker denial and no server request. Use no broad scan or arbitrary commands.
6. Stop the temporary Pi service and attempt a fresh approved GET: expect bounded failure, failed receipt and no write retry. Restart if needed, revoke the endpoint, and verify a fresh call is denied without reaching the Pi. Preserve the ledger, request digests, server timestamps, nonce and before/after counter readbacks. Stop the service at completion; remove only its explicitly identified temporary files if cleanup is requested.

This service is source-IP-restricted HTTP, **not bearer-authenticated HTTPS**. Do not send tokens over LAN HTTP. Astra rejects authenticated non-loopback HTTP. If Pi bearer-authentication acceptance is desired, supply a documented HTTPS API with a certificate trusted by the existing broker and an IP subject alternative name matching the literal private endpoint; use secure local credential enrollment, missing/wrong-token failures, success and revocation tests. Do not disable certificate validation or change trust/security settings merely to make a test pass. Existing authenticated loopback and external API tests stay separately classified.

## BLE: exact equipment, actions and evidence

Equipment: existing working Intel Bluetooth adapter and the authorized Xbox controller `74:c4:12:b0:eb:e9` (second authorized address `f4:6a:d7:82:b4:01` is optional). No additional hardware is needed if the existing controller becomes accessible. Owner says it is powered on; present-device enumeration still lists only the adapter, while controller entries are non-present/Unknown.

Owner must make the controller available to this PC's Bluetooth radio in its existing approved configuration (check battery, proximity, and competing console/host connection). No automated pairing, driver/security setting changes or GATT writes. Then rerun `python tests/ble_readonly_acceptance.py`.

Expected: at least one physical device registers with simulator=false and allow_write=false; unapproved query is denied; uncached service discovery reports readable Battery Service `0000180f-0000-1000-8000-00805f9b34fb` and Battery Level `00002a19-0000-1000-8000-00805f9b34fb`; approved read returns actual bytes; revoke succeeds; subsequent approved query fails before device access. Keep native GATT status codes, address, timestamps, digests, receipts and failures. If unavailable again, remain PARTIAL rather than recycling an old read as a new pass.

Current raw failure: `The operation completed successfully. (0x00000000)` with process exit 1 and task state failed. This is a misleading Windows error description, not a successful read and not evidence of a specific radio cause. No bytes were returned. Both runs preserved in `evidence/ble-readonly-before-power-confirmation.json` and `evidence/ble-readonly-acceptance.json`.

## Clean Windows / upgrade: exact equipment, actions and evidence

Required: disposable Windows 11 x64 PC or VM with a licensed installation image, local installation permissions, snapshots or a reimage path, adequate space for Windows + roughly 6 GB model + test assets (allow 64 GB disk), and sufficient RAM for the configured model (16 GB test baseline; use a separate constrained snapshot for low-memory testing). Need two starting snapshots: clean/no Astra/no WebView2, and Astra 0.2.2 with **synthetic** ledger, notes, output files, appearance settings and model selection. Owner currently has neither a target nor a manual operator. Hyper-V permission must be arranged by the owner/admin, not elevated or changed here.

Copy the pinned candidate MSI, prior `dist/Astra-0.2.2-x64.msi`, manifests, verified model/backend assets and test fixtures to the disposable target. Do not copy the active user's real ledger or secrets. Record OS build, architecture, RAM, available disk, WebView2 presence and installer hashes before starting.

Clean snapshot: install 0.3.0 offline with verbose MSI logging; expect success, included WebView2 dependency installation, first launch, isolation evidence matched, explicit model enrollment and a working unapproved inference. Exercise approved synthetic note and restricted terminal tasks with a human operator. Reboot and verify persisted data.

Upgrade snapshot: seed and hash fixture notes/output/model; record tasks/history, model selection and appearance; upgrade 0.2.2 to 0.3.0 with MSI logs. Expect correct version, preserved fixture records/content/settings/selection, model hash unchanged, revalidated isolation, no automatic replay of uncertain work, and all eight capability smoke tests passing. On this disposable target only, uninstall/reinstall and check the documented retention behavior; model and user data must remain intact. Test interrupted task/model recovery and log outcomes. Preserve screenshots, MSI exit codes/logs, before/after hashes and sanitized ledger snapshots. The old lifecycle scripts hard-code the active per-user installation; do not run them on the working machine.

Low memory: use a disposable constrained Windows VM/PC with recorded RAM/pagefile configuration, then restore the baseline allocation. Expect bounded load failure, responsive cancellation, no approved/executed output from failed inference, and successful later recovery. Do not exhaust this working host's RAM.

## Manual native UI: exact actions and evidence

Required: a human operator using only `.checkpoints/native-ui/desktop/target/release/astra-native-regression.exe` with its separate profile/runtime, or the disposable installed candidate. Confirm the test title/root before acting; do not use the installed working Astra.

1. Create a synthetic note. Review exact content/destination/digest. Cancel owner confirmation: expect no execution or note. Review again and accept manually: expect one completed receipt and one persisted note. Restart and recall it.
2. Restricted terminal: preview `Write-Output 'ASTRA-MANUAL-OK'`, PowerShell, `C:\Windows`, 10 seconds. Cancel approval first (no execution), then explicitly accept a fresh review; expect stdout marker, exit 0, elapsed time and immutable receipt. Check a supported harmless timeout/cancellation fixture and confirm cancellation terminates it with no automatic retry. No arbitrary host command or elevation.
3. Revoke a pending proposal, verify it cannot execute; inspect history and error status. Confirm a failed operation and recovery refresh the same workspace. Exercise both native Cancel and Yes paths; do not infer them from preview screenshots or CLI tests.
4. Capture test build hash, task IDs, before/after states, cancellation result, screenshots of exact approvals and receipts, restart/recall result and operator/date in a report. A scripted CLI approval does not count as a human-native pass.

Computer Use's mandatory rules prohibit terminal commands through UI automation and acting on security permission requests. These final actions therefore require a human; automated previews, controller tests and CLI enforcement evidence remain useful but separate.

## Preservation / decision

This follow-up changed only test harnesses and evidence/documentation. Fresh BLE tests used isolated ledgers, read-only hardware calls and registration revocation. No application implementation, installed binary, active ledger, model, appearance profile, SSH trust entry, VM or security setting was changed. No Pi service was deployed or modified. The later owner-hosted health endpoint was tested through Astra; initial SSH authentication failure remains historical evidence. No installer lifecycle command was run against the active installation. **Do not declare MVP complete until the open required gates pass.**

## HTTPS preparation findings

The prepared `tests/pi_https_acceptance_service.py` and `PI_HTTPS_ACCEPTANCE_RUNBOOK.md` do not constitute deployment. Three local state tests passed. Current-candidate private-CA trust is BLOCKED (WebPKI roots, no Windows/custom CA support); literal connection-row removal is BLOCKED (revoke-only protocol). Real Pi TLS, authentication, revision-guarded writes/readback, active cancellation and outage recovery remain NOT TESTED. No active installation, SSH configuration, port 8765 service or Windows trust store was changed.

## Endpoint-scoped TLS implementation — current follow-up

The previous TLS blocker is resolved locally in `.checkpoints/tls-candidate/dist/Astra-0.3.0-x64.msi`, without dependency changes or Windows trust import. The original `dist` MSI is preserved. See `evidence/tls-candidate-summary.json` for exact artifact hashes and evidence: VERIFIED local TLS/enrollment/isolation, eleven capability/security suites, live public HTTPS, UI controller checks, changed native form inspection and extracted installer payload. Physical Pi HTTPS was subsequently attempted with owner authorization; see the evidence review below. Full physical LAN remains PARTIAL. Clean install/upgrade and final human-native approval remain BLOCKED. Endpoint record deletion is deliberately separate; revocation deletes access credentials/CA and retains immutable history.

## Earlier timing-blocked physical HTTPS evidence review — 2026-11-09

**PARTIAL; MVP remains incomplete.** The owner-run physical attempt reached the real Raspberry Pi 5 and started the temporary HTTPS service. This supersedes the earlier SSH-access blocker. Raw evidence remains unchanged in `evidence/physical-pi-https.json`; independent review, source hash, read-only ledger checks and fresh TCP probes are in `evidence/physical-pi-https-review.json`.

| Check | Status | Evidence / limit |
|---|---|---|
| Real Pi service startup and public CA fingerprint | VERIFIED | SSH helper reports Pi 5 Model B Rev 1.1; DER SHA-256 matches `8bac4b5d4db8f69896515bad2edc2acf2b544caf38a8bbbf4b14a7f300625d8a`. Not a successful broker HTTPS retrieval. |
| TLS validity enforcement | VERIFIED | Broker refused a leaf 14 seconds before its NotBefore; no HTTP request_start appears in Pi logs. |
| Endpoint CA enrollment | BLOCKED | CA valid from 2026-11-09 23:15:22 UTC to Nov 11 23:15:22 UTC; Windows ledger at enrollment failure was approximately 23:15:10 UTC. Relative clock skew prevented enrollment. Which host has authoritative time is not established. |
| Independent unknown-CA rejection | NOT TESTED | Harness label says untrusted CA rejected, but actual TLS error is not-yet-valid; do not count this as an isolated unknown-issuer test. Local CA regression evidence remains separate. |
| Missing bearer / missing enrolled CA denial | VERIFIED | Local broker failures, durable receipts and no Pi HTTP request; not server authentication success. |
| Authenticated GET, wrong-token 401, reversible PUT/readback and revisions | NOT TESTED | Execution stopped before CA enrollment succeeded. |
| Exact permission denials with Pi HTTP logs; active cancellation; outage recovery; fresh post-revocation denial | NOT TESTED | Not reached in this HTTPS run. Earlier HTTP and local tests retain only their original scope. |
| Temporary-service cleanup and access revocation | VERIFIED | Pi shutdown_reset and service_stopped show value 0/revision 0; SSH helper reports `/tmp/astra-https-yeqzeoxj` removed. Fresh TCP 8766 refuses connection. Both isolated endpoint rows inactive/revoked; zero credentials and enrolled CAs. Removal is evidenced by the authenticated helper, not a new SSH directory inspection. |
| Durable history retained | VERIFIED | Read-only SQLite quick_check ok; 7 task receipts match report, 30 events retained. Revocation does not delete endpoint/history records. |
| Existing HTTP service on 8765 available | BLOCKED | Refused connections before, after and during review; no repair or service changes performed. Do not claim a running service was preserved. |

No authenticated HTTP request or state write occurred. Cleanup restored/retained zero safely; write rollback is not demonstrated. The review changed only documentation and a separate evidence summary, not the raw run, active installation, Windows trust, Pi configuration or clocks. AppContainer fixture checks passed in this run; these are not universal isolation proof.

Next: compare Windows and Pi UTC with authoritative time, then rerun with certificates valid on both hosts. Do not bypass chain, IP SAN or validity checks. Clock correction needs owner authorization; the temporary-service test authorization already exists. A later successful rerun must still evidence authentication failures/success, exact approvals, guarded writes and readback, active cancellation without automatic retry, service recovery, revocation denial and cleanup. Final BLE, disposable Windows installation/upgrade and human native UI gates retain their existing incomplete statuses.

## Certificate timing remediation before successful rerun (2026-11-09)

VERIFIED local timing-helper checks: seven cases in `evidence/pi-certificate-timing-tests.json`, including parsing the saved Pi CA. The runner parses actual CA DER and leaf PEM validity, waits at most 120 seconds until both are valid on Windows with a two-second boundary margin, and requires at least 60 seconds remaining overlap. Expired certificates, excessive skew and insufficient overlap fail closed. Neither clocks, certificate dates, TLS policy nor broker binaries change. Unknown-CA rejection now requires an actual UnknownIssuer error. Previous raw reports are archived by SHA-256 before replacement.

Physical validation of this remediation is NOT TESTED pending an owner-interactive SSH rerun and evidence review. Physical HTTPS remains PARTIAL; authenticated writes/readback, cancellation and recovery are not promoted. Password-only SSH requires local password entry. Run in PowerShell:

```powershell
python "C:\Users\Andersons\Documents\ChatGPT\1\tests\pi_https_physical_acceptance.py"
```

The authorized runner uses a separate staging root, performs the physical checks and cleanup, and records Pi logs and receipts. Review those results before changing physical acceptance statuses. No active installation or Windows trust-store change is required.

## Latest physical HTTPS acceptance review (2026-11-09)

**VERIFIED for the authorized physical Pi HTTP/HTTPS acceptance scope; MVP remains incomplete.** This successful run supersedes the earlier timing-blocked attempt and pending-rerun assessments. Evidence: `evidence/physical-pi-https.json`, immutable source archive `evidence/physical-pi-https-b0594fe92a5966326397245e2657d849f250012a694e25abc50dd32d4b09f67f.json`, and independently checked `evidence/physical-pi-https-review.json`. This is actual physical Pi testing through the separately staged broker, not simulated/loopback evidence or merely owner-reported PowerShell retrieval.

| Check | Status | Evidence |
|---|---|---|
| Certificate timing and scoped TLS | VERIFIED | Waited 16.582 seconds for actual CA and leaf validity on Windows; authenticated retrieval then succeeded. Default trust failed with UnknownIssuer, independently of timing. No clock or TLS policy change. |
| Bearer authentication | VERIFIED | Missing credential denied locally; missing enrolled CA denied locally; wrong bearer produced Pi HTTP 401; valid DPAPI-enrolled bearer enabled HTTP 200. |
| Explicit approvals and exact operation limits | VERIFIED | Unapproved PUT stayed proposed; DELETE, unlisted path and origin escape denied. Pi logs contain no matching forbidden HTTP operation. |
| Reversible writes/readback and integrity | VERIFIED | Actual state/revision 0/0 -> 1/1 -> 0/2; approved readbacks and Pi logs agree. Three PUT body hashes match proposals, including stale revision rejected with 409. Completed-task replay made no extra PUT. |
| Authorized source restriction | VERIFIED | Windows source accepted; Pi-local source refused before TLS. This is the exercised source test, not every possible network source. |
| Active cancellation | VERIFIED | Server observed slow GET; broker stopped in 0.802 seconds with durable cancelled/outcome_unknown and automatic_retry=false. Exactly one slow HTTP request. Pi handler completed later with response_written=false; remote computation cancellation is not claimed. Subsequent read succeeded. |
| Outage and recovery | VERIFIED | Stopping only the temporary service caused bounded request failure. Restart returned a fresh nonce at zero/revision zero; prior writes were not replayed. |
| Revocation and durable receipts | VERIFIED | Both fresh post-revocation calls denied; no corresponding Pi HTTP operation. Read-only ledger quick_check ok; all report receipts match; 25 tasks and 101 events retained. Both endpoints inactive/revoked, zero credentials and enrolled CAs. |
| Cleanup | VERIFIED | Zero restored before outage; final session also stopped at zero. Authenticated helper confirms `/tmp/astra-https-mk_njyfp` removed. Fresh TCP 8766 refuses connections. Directory removal is helper evidence, not a new SSH filesystem inspection. Audit rows deliberately retained. |
| Existing port 8765 availability | BLOCKED | Refused before/after this run and review. No repair or modification attempted; earlier successful HTTP evidence remains historical. |
| Additional physical adversarial TLS cases | NOT TESTED | Wrong SAN, expired certificates, redirects and CA-scope isolation retain their local regression evidence; not newly exercised on Pi in this run. |

The extra TLS handshake failure during the slow request coincides with the reviewer's TCP-only liveness probe; no extra HTTP request was logged. Current staged broker hash matches the pinned candidate. Review changed only evidence/documentation; no active installation, Windows trust, SSH configuration or Pi settings were modified by the review. All required checks of this authorized physical HTTPS test passed, including cleanup. Permanent endpoint-row deletion remains unsupported and separate from effective revocation.

Final physical BLE remains PARTIAL. Clean Windows install/upgrade and final human native UI verification remain BLOCKED; constrained Windows-host testing remains NOT TESTED. These gates prevent an MVP declaration.

## Final BLE read-only rerun (2026-11-09)

VERIFIED for the defined scope of at least one authorized physical BLE target. Using the pinned staged TLS broker and a fresh isolated ledger, controller `74:c4:12:b0:eb:e9` completed uncached service discovery and Battery Service 180F / characteristic 2A19 read, returning `[100]` with simulator=false. Unapproved read was denied; revocation succeeded; a fresh approved post-revocation read failed. Both registrations are inactive. Read-only ledger quick_check passed, all receipts matched, and 12 tasks / 42 events remain. Evidence: `evidence/ble-readonly-acceptance.json` and immutable source referenced by `evidence/ble-readonly-review.json`.

Second controller `f4:6a:d7:82:b4:01` remains PARTIAL: discovery/read failed with GattCommunicationStatus(1); its permission/revocation checks passed. First controller HID service returned GattCommunicationStatus(3); the required battery service/read succeeded. These failures are retained, not converted to full-service passes. No pairing, simulated read, or characteristic write was performed. Discovered vendor write support is not write authorization.

The defined Device Network physical gate (one LAN plus one read-only BLE target) is now VERIFIED. Overall MVP remains INCOMPLETE. Owner confirms a manual operator is now available, but no disposable Windows target. Manual native verification changes from BLOCKED to NOT TESTED pending actual operator steps and receipt review; see `MANUAL_NATIVE_ACCEPTANCE.md` and `evidence/manual-native-pending.json`. Current Get-VM still returns permission denied; WindowsSandbox.exe absent. Clean installation/upgrade remains BLOCKED and constrained Windows-host testing NOT TESTED. No active installation, models or settings were modified.

## Manual native ledger review (2026-11-09)

**PARTIAL.** Owner reported completing the checklist; independent evidence in `evidence/manual-native-review.json` does not establish all steps. The review reads only the isolated ledger and outputs; no test task was approved, executed or revoked by the reviewer.

| Check | Status | Evidence |
|---|---|---|
| Approved synthetic note and durable output | VERIFIED | `manual-final-1794268132-note` has one owner_approved/start/completed sequence, matching request digest and output SHA-256, and matching knowledge content. SQLite quick_check ok. Native dialog appearance is not proven by the ledger alone. |
| Native No-dialog path before approval | NOT TESTED | No per-step owner confirmation or observation; final completed receipt cannot prove earlier dialog cancellation. |
| Terminal execution/stdout | NOT TESTED | `manual-final-1794268132-terminal` remains proposed with no approval/start/receipt. The additional UI-created terminal proposal also remains proposed. |
| Active terminal cancellation | NOT TESTED | `manual-final-1794268132-cancel` remains proposed, with no execution or cancellation evidence. |
| Pending-note revocation / no execution | PARTIAL | Expected outcome not achieved: `manual-final-1794268132-revoke` was owner-approved and completed, revoked=false, with saved output and knowledge entry. This does not establish an authorization bypass; the observed execution had an approval event. Do not reuse this completed task as proof of pending-task revocation. |
| Restart, visual history and UI recall | NOT TESTED | Saved knowledge exists, but individual restart/recall observations were not supplied. Owner requested app reopening for follow-up. |

The manual gate remains incomplete. Physical LAN/BLE scoped verification is unchanged. Clean Windows installation/upgrade remains BLOCKED without a disposable target; constrained-host testing remains NOT TESTED. Existing ledger history and synthetic outputs are preserved.

## Guided terminal execution verified (2026-11-09 Toronto)

`manual-final-1794268132-terminal` completed through windows-appcontainer with exit 0, stdout `ASTRA-MANUAL-OK`, empty stderr, 263 ms, cancelled=false, timed_out=false and automatic_retry=false. Receipt request digest matches the proposal; owner_approved/start/completed events retained. See `evidence/manual-guided-terminal.json`. Earlier claims of no terminal execution describe the prior review. Native No path for `tool-1794268842895041800` is corroborated by the owner screenshot/report and proposed-only ledger in `evidence/manual-guided-no-dialog.json`. The final manual gate remains PARTIAL: active cancellation, fresh revocation and restart/recall still require evidence.

## Owner stopped manual walkthrough for usability (2026-11-09 Toronto)

The owner stopped manual testing because the interface made tasks and locations unclear. Manual acceptance remains PARTIAL; active cancellation, fresh revocation and restart/recall are not promoted. Previously verified note, terminal execution, No-dialog denial and physical-device scope retain their evidence. `ASTRA_USABILITY_REVAMP_PLAN.md` describes the proposed staged redesign; it is a plan, not implemented or accepted behavior. Clean installation/upgrade remain BLOCKED and constrained-host testing NOT TESTED.

## Staged usability implementation, first slice (2026-11-10)

PARTIAL: dedicated task flow and terminal implemented in an isolated build; see `ASTRA_USABILITY_V1.md` and `evidence/usability-v1-summary.json`. VERIFIED: release build, scripted controller/capability regressions, real unchanged-broker terminal/security regressions, and observed native landing/task-review rendering. NOT TESTED: complete human acceptance on the new UI, full accessibility/scale matrix and redesigned MSI lifecycle. Original frontend hashes and pinned broker hash unchanged; active installation untouched. Old human/UI evidence is not transferred to this new build. Existing unfinished cancellation/revocation/restart gates remain incomplete. No MVP declaration.

## Staged usability across capabilities (2026-11-10)

PARTIAL: preview 2 extends exact-task flow and guided forms to notes, projects, routines, research, devices and local/online services. VERIFIED: release build, controller/form tests, six staged broker suites and observed task-chooser/routine-page rendering. The routines snapshot-shape defect found during native inspection was fixed and retested. Crash-recovery harness execution did not pass because it requires debug-only failure injection; no new recovery pass is claimed. Human end-to-end native acceptance, full accessibility/scaling, redesigned installer and clean-machine gates remain incomplete. No new physical acceptance inferred from fixtures. See `ASTRA_USABILITY_V2.md` and `evidence/usability-v2-summary.json`. Active installation untouched; MVP remains incomplete.


## Staged usability preview 3 verification (2026-11-10)

Overall PARTIAL; MVP remains incomplete. See `ASTRA_USABILITY_V3.md` and `evidence/usability-v3-summary.json` for artifact hashes and exact evidence scope.

| Check | Status | Evidence / limitation |
|---|---|---|
| Locked staged desktop release build | VERIFIED | usability-v3-build.log |
| Controller/form regressions, safe read-only defaults and serialized draft clearing | VERIFIED | usability-v3-ui-tests.log and usability-v3-guided-tests.log; IPC is mocked |
| File comparison, workflow builder, escaped output and credential-field filtering | VERIFIED | usability-v3-finish-tests.log; scripted checks |
| DPAPI draft storage and corruption rejection | VERIFIED | usability-v3-desktop-unit.log, 3 tests passed |
| Debug crash recovery and no automatic uncertain-write retry | VERIFIED | usability-v3-recovery.log; separate debug process, not production failpoints |
| Native scheduling draft after orderly app restart | VERIFIED | usability-v3-native-restart.json; no task submitted; not task-history recall |
| Complete human native approval/cancellation/revocation/recall | PARTIAL | New preview still needs operator acceptance; earlier evidence is not transferred |
| Full keyboard, screen-reader and scaling coverage | NOT TESTED | Native spot checks do not establish accessibility acceptance |
| Redesigned installer and payload validation | NOT TESTED | No installer lifecycle run or active installation changes |
| Clean Windows installation/upgrade | BLOCKED | Disposable Windows target unavailable |
| Constrained Windows host | NOT TESTED | Required environment not exercised |

Original frontend and pinned release-broker hashes remain unchanged. Active installation, models and settings were not modified. Prior scoped physical LAN/BLE results remain unchanged; no physical test was rerun here. The v2 release-harness recovery failure is retained; the new debug result does not erase it. Draft persistence waits 250 ms and abrupt shutdown before saving is not verified.


## Preview 3 accessibility and installer payload (2026-11-12)

Overall PARTIAL. Latest artifact and exact hashes: `evidence/usability-v3-accessibility-payload-summary.json`. Detailed scope: `ASTRA_USABILITY_V3_ACCESSIBILITY_PAYLOAD.md`.

| Check | Status | Verified scope / remaining work |
|---|---|---|
| Automated accessibility, browser keyboard and responsive layout | VERIFIED | 55 checks; all registered operation forms, advanced sections, dialogs, themes, 200% text, OS reduced motion and 720/360 px reflow. Mocked IPC, no runtime effects. |
| Complete native accessibility | PARTIAL | Screen-reader traversal/announcements NOT TESTED; axe manual contrast review items unresolved. Automated results are not WCAG certification. |
| Rebuilt staged desktop and regressions | VERIFIED | Locked release build; four Rust unit tests; controller, guided and finish suites pass. |
| Separate preview package identity and data path | VERIFIED | Staged-only namespace/paths and Rust data-root test; production builder unchanged. |
| MSI payload extraction / file integrity | VERIFIED | 49 extracted files match staging, pinned backend hashes, WebView2 included, no models/ledger. Administrative extraction only. ICE91 per-user warnings retained. |
| Extracted broker AppContainer and persistence | VERIFIED | Real isolated terminal execution, eight capabilities, note/receipt preserved across cleanup/reinit, final isolated profiles cleaned. |
| Native packaged desktop launch | NOT TESTED | No installed-app launch performed. |
| MSI install/upgrade/repair/uninstall, missing WebView2, clean Windows | BLOCKED | Disposable target required; active installation not used for lifecycle testing. |
| Active installed payload and original frontend preservation | VERIFIED | 56 before/after file hashes unchanged; no commands targeted active ledger/models/settings. |

Old native UI/physical results are not transferred to new behavior. Human approval/cancellation/revocation/recall, manual accessibility, constrained-host and clean-machine gates remain incomplete. MVP is not complete.


## Native accessibility follow-up in progress (2026-11-12)

Overall PARTIAL. Exact staged executable identity and observations are recorded in `evidence/usability-v3-native-accessibility.json`. No binary changes or installer actions in this follow-up.

| Check | Status | Evidence / limitation |
|---|---|---|
| Native workspace/skip-link/main-region semantics | VERIFIED | Observed native UI Automation tree on accessibility preview; this does not prove spoken output. |
| Named native Help dialog and Escape dismissal | VERIFIED | `usability-v3-native-help-tree.txt`; dialog disappeared after Escape. |
| Focus return after Escape | NOT TESTED conclusively | UI Automation reported containing pane, not trigger. Keep pending keyboard/Narrator verification. |
| Sampled text color contrast | VERIFIED, computed scope | 114 flagged samples; minimum conservative ratio 5.367:1. `usability-v3-contrast-calculation.json` records composite gradient/background assumptions and placeholder colors. |
| Visibility of partially obscured content and subjective readability | PARTIAL | Computed colors do not prove unobstructed layout or operator readability. |
| Narrator announcements and reading order | NOT TESTED | Owner selected Windows Narrator; first spoken-feedback step is pending. |

No new approval, cancellation, revocation, screen-reader or full manual accessibility pass is inferred. Active installation remains untouched; clean-machine and installer lifecycle gates remain blocked as previously recorded.


## Owner UI reports and backend continuation (2026-11-12)

Owner reports correct Narrator output and visible focus on forward Tab, next Tab and backward Shift+Tab, and correct Help dialog/button announcement. Owner describes Escape/focus return as "seems fine". Record these as owner-reported observations for those controls, not a full accessibility or native approval-flow pass. The owner requested moving on from interface work. `evidence/usability-v3-native-accessibility.json` preserves the distinction; remaining full accessibility/native checks remain PARTIAL.

Backend continuation: `evidence/usability-v3-backend-summary.json` pins the tested binaries and logs.

| Check | Status | Evidence scope |
|---|---|---|
| Release terminal/project/routine/workflow regressions | VERIFIED | Fresh isolated synthetic runtime tests; real AppContainer execution and project edit/backup/readback. |
| HTTP retry, cancellation and disconnected endpoint handling | VERIFIED | Loopback service; bounded GET retries, no POST retry, no injected task creation, honest uncertain outcome, revocation. Not physical evidence. |
| Equivalent runtime path identity | VERIFIED | Separator/case aliases share sandbox identity and ledger. |
| Core crash/notes/security checkpoints | VERIFIED, debug scope | Initial release-harness attempt failed because debug-only crash injection was absent. Corrected staged harness uses debug broker and passes; failed log retained. |
| TLS identity, lifetime, enrollment integrity and endpoint scope | VERIFIED, local scope | Generated local TLS socket fixtures and actual isolated enrollment CLI; scoped trust does not leak, redirects not followed, revocation removes credential/CA while retaining history. |
| Test-profile cleanup | VERIFIED | Seven isolated runtimes cleaned; task, event and knowledge record counts unchanged. |

No backend product defect was found in these runs; no backend implementation or production security control was changed. Active installation preserved. No new physical pass or MVP completion claim. Clean-machine/upgrade and constrained-host gates remain incomplete.


## Native task cancellation verified (2026-11-12)

VERIFIED: `native-cancel-1794539018554826700` was approved, started and stopped by the owner through the staged native usability-v3 interface. Real AppContainer cmd process termination was observed about 60 ms after the observed cancellation marker. Receipt is cancelled=true, timed_out=false, automatic_retry=false; exit 1223; total runtime 2585 ms. Native app shows Stopped, and the same task/receipt are recovered after closing and restarting the exact executable. Ledger task and events are unchanged across restart; exactly one started event, no duplicate execution.

Desktop SHA-256: `8974748b2060772c1ab39e077ddf780fa2988d41ee28a6a6f09e006ff28f4ead`. See `NATIVE_CANCELLATION_ACCEPTANCE.md` and `evidence/native-cancellation-verified.json`. This closes only the native restricted-terminal cancellation and its restart-recovery acceptance check. Fresh revocation and unrelated manual/clean-machine gates are not promoted. Active installation preserved; MVP remains incomplete.


## Native pending-task revocation verified (2026-11-12)

VERIFIED: `native-revoke-1794540496376231000` was revoked by the owner through the staged native interface before approval. A native approval attempt from its stale view was rejected by the broker. Only proposed and revoked events exist; no approval, start or execution receipt. After both desktop processes exited and the exact build restarted, native details and Terminal tasks history retained Revoked with no execution control. Supplemental post-restart broker approve/run attempts were denied without ledger changes.

The staged broker was fixed to prohibit reapproval of revoked IDs. Desktop `0edba3bd1d09438f32d327f31dfaf2fa11afe7fc12ad64d9eab064872675c77c`; broker `23a8b3fb05dfd26e949bd472a355fad0b4bd401ea9102bda3298c1d8f3b38b96`. Full evidence: `NATIVE_REVOCATION_ACCEPTANCE.md`, `evidence/native-revocation-verified.json`. Earlier first-task history is retained. Active installation untouched. No other gate or prior build-specific result is promoted; MVP remains incomplete.
