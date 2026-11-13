# Astra 0.3.0 — physical Raspberry Pi LAN acceptance

Latest result: authorized physical HTTPS scope VERIFIED; see the final review section. Earlier blocked/pending sections below are historical. MVP remains incomplete.

2026-11-09. **PARTIAL — full physical LAN acceptance has not passed.**

Target explicitly authorized by owner: Raspberry Pi 5, `192.168.1.105:8765`, unauthenticated read-only `GET /health.json`. Candidate broker SHA-256: `324b396c0710bc3ba557c29f2513eda11e82569fe1fbb81a9a01554498921108`.

This run used `tests/physical_lan_acceptance.py` and a fresh `.checkpoints/physical-lan-*` ledger. The active installation, ledger, model and settings were not modified. The temporary endpoint registration was revoked at completion. No Pi service was deployed or changed and no remote write was authorized.

## Independently executed results

| Check | Result | Evidence |
|---|---|---|
| Candidate AppContainer isolation regression | VERIFIED | appcontainer=true; child/create/network/read/write denied; timeout terminated. Fixture evidence, not a universal isolation proof. |
| Narrow endpoint registration | VERIFIED | kind=lan_device; authenticated=false; only GET `/health.json`; exact private origin. |
| GET without task approval | VERIFIED | Remained proposed; broker denied execution. |
| Actual Astra network retrieval | VERIFIED | Approved task `physical-lan-3` completed, HTTP 200, application/json, source URL and retrieval timestamp recorded. |
| Exact method and path enforcement | VERIFIED | Separately approved negative test proposals for POST and DELETE `/health.json` and GET `/not-authorized` failed with `operation not permitted for this endpoint`. No write permission was granted. |
| Origin escape | VERIFIED | Attempted loopback-origin substitution was denied by broker with `endpoint origin escape denied`. |
| Response consistency / receipt binding | VERIFIED | Valid JSON; response SHA-256 and exact bytes match a separate Python urllib GET with proxies disabled. Receipt request_digest matches the proposal digest. |
| In-flight cancellation | NOT TESTED successfully | One attempt returned `no running task`; the health GET completed normally in approximately 84 ms. This is a race outcome, not proof that an active network request was cancelled. |
| Revocation | VERIFIED | Endpoint revoked; a fresh approved GET failed with `endpoint disabled or not registered`. |
| Durable receipts and audit | VERIFIED | Fresh CLI processes read the same task records; `recover` left them unchanged; SQLite quick_check=ok; complete tasks/events retained in JSON evidence. |
| Authenticated device API / write / readback | NOT TESTED | Outside this read-only endpoint's authorization and functionality. |
| Server-side proof of denied requests and disconnection recovery | NOT TESTED | Pi access logs and controlled service outage were not supplied or created. |

Actual response through Astra:

```json
{"device":"raspberry-pi-5","status":"ok","test":"physical-lan-read"}
```

Evidence: `evidence/physical-lan-acceptance.json` includes the actual root, binary hash, exact proposals, task states, receipts, errors, response hash, independent comparison, cancellation outcome and durable audit events. `evidence/physical-lan-acceptance-run.log` records the harness result. Negative-operation enforcement is evidenced by broker failures and the existing authorization implementation; without server logs this run does not independently prove absence of packets at the Pi.

The owner's earlier successful SSH/PowerShell GET is recorded only as **owner-reported context**, not counted as this harness's result. This run independently retrieved from the owner-identified physical LAN address through Astra and through a reference HTTP client. Device identity in JSON is self-reported; no SSH hardware attestation was performed. Plain HTTP and matching hashes demonstrate response consistency, not cryptographic server authentication or transport integrity.

The existing HTTP adapter is a narrow **host broker**, not an AppContainer process with unrestricted network access. The AppContainer worker's network denial remains intact. Requests remain explicit proposals with owner approval; results are untrusted evidence and do not initiate further actions.

## Minimum additional service to close the remaining checks

Use the same authorized Pi and a separate temporary service/port; preserve the working health server. No extra hardware is needed.

1. **Authentication:** HTTPS with a certificate already trusted by the broker and an IP SAN for `192.168.1.105`, plus a temporary bearer token enrolled through Astra's existing DPAPI credential path. The current broker deliberately rejects authenticated non-loopback plain HTTP. Do not send bearer tokens over this LAN HTTP endpoint, disable TLS validation, or weaken the worker sandbox. If appropriate trusted TLS cannot be supplied, authenticated physical-device acceptance remains blocked.
2. **Small reversible state:** GET `/state` returns `run_nonce`, `value` and `revision`; PUT `/state` accepts only `{"value":0}` or `{"value":1}`. Initial value 0; approved PUT to 1; independently approved GET must observe 1; fresh approved PUT to 0; final GET must observe 0. Keep state in memory and implement no filesystem, GPIO, shell or reboot commands. Use unique operation IDs; do not retry uncertain writes automatically.
3. **Cancellation fixture:** GET `/slow-health` logs request start, waits 10 seconds, then returns a bounded JSON health response with a run nonce. Enroll that exact GET separately. Observe the server start log, cancel the running Astra task, and require prompt process termination plus a durable cancelled/outcome_unknown receipt with automatic_retry=false. A server may still complete processing after client cancellation; report this honestly. Verify a subsequent ordinary read works and the cancelled request is not automatically redispatched.
4. **Permission/authentication tests:** missing credential must fail; wrong token must get 401/403; valid credential must permit only enrolled methods/paths. Unapproved writes, an unlisted method/path and revoked access must produce no matching server operation. Match client task IDs/timestamps/request digests with service logs and before/after state. Test credential removal on revocation.
5. **Failure/recovery:** stop only the temporary service, issue a fresh approved GET, and record bounded failure. Restart and verify recovery through a fresh authorized task. Never replay a failed/uncertain write implicitly. Revoke the test endpoint, stop the temporary service, and retain redacted logs.

Bind only the explicit private Pi address and restrict clients to this Windows host. Record SSH-confirmed Pi model, service build/hash, fresh run nonce, client/server times, TLS identity, HTTP statuses, state revisions, cancellation latency and ledger receipts. Never record bearer tokens. These additions require explicit scoped authorization for the new URLs, credential and reversible writes before execution. None was attempted in this read-only run.

**Decision:** physical read-only connectivity, broker enforcement, revocation and durable response evidence are verified. Active cancellation, authenticated reversible writes/readback, and controlled outage recovery remain open. Device Network and MVP acceptance remain incomplete.

## HTTPS preparation follow-up

See [Pi HTTPS runbook](PI_HTTPS_ACCEPTANCE_RUNBOOK.md) and `evidence/pi-https-preparation.json`. Current dependency inspection confirms that Windows certificate import alone does **not** provide trust to this candidate: it uses bundled WebPKI roots and exposes no custom CA option. Earlier references to a trusted certificate are requirements, not proof that the existing adapter accepts a private CA. The service source is prepared and local state tests pass; no remote service or Windows trust change occurred. Literal removal of a revoked endpoint is also unsupported; revocation disables access and deletes credentials while retaining its record. Physical HTTPS/write/cancellation acceptance remains open.

## TLS blocker resolved locally (subsequent development)

The separately staged candidate now supports approved endpoint-scoped CA fingerprints and owner-only DER enrollment for exactly `https://192.168.1.105:8766`. Actual local TLS handshake negatives, scope isolation, CA tampering/revocation, capability/security, UI and MSI payload regressions passed. See `evidence/tls-candidate-summary.json`. This supersedes the earlier trust-blocker assessment for the staged candidate only; it does not change the earlier physical evidence. No Pi configuration or Windows trust change was made. Physical HTTPS authentication/writes/cancellation/recovery remain NOT TESTED until separately authorized.

## Earlier authorized deployment attempt (superseded below)

The owner authorized temporary HTTPS deployment, physical writes/readback, cancellation, recovery and cleanup. The attempted SSH login for `codiejanderson@192.168.1.105` was rejected before any remote command executed. No SSH configuration, port 8765 service, Windows trust store or active Astra installation was modified. Port 8765 was already refusing connections during preflight and was left untouched. Physical HTTPS execution is BLOCKED on verified SSH access; tests remain NOT TESTED. See `evidence/physical-pi-https.json`. Authorization remains recorded; only access needs resolution.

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
