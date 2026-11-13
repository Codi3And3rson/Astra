# Pi HTTPS acceptance â€” prepared, not deployed

2026-11-09. Owner approval is required before executing remote setup, trust-store changes or new physical writes. This document contains proposed commands, not an execution log. Existing SSH configuration and HTTP port 8765 are preserved. New service: `192.168.1.105:8766`; allowed Windows source: `192.168.1.68` (recheck before use).

## TLS trust blocker resolved in the separately staged candidate

Use `.checkpoints/tls-candidate/runtime/adaptive-runtime.exe` (or its matching extracted package), not the older `dist` MSI or active installation. No dependency versions or Windows trust settings changed.

Registration now accepts optional `ca_sha256`: the lowercase SHA-256 of a single DER-encoded CA certificate. It is accepted **only** for `kind=lan_device` and origin `https://192.168.1.105:8766` with no base subpath or query. Registration and its exact fingerprint require normal owner approval. The separate owner-only CLI command `endpoint-ca-enroll ID CA.der` imports public certificate bytes into that isolated ledger, after checking the approved fingerprint, CA constraints, validity and signing usage. The model tool registry cannot invoke this enrollment command.

Each request rechecks scope, fingerprint and CA validity. The custom client trusts only that enrolled CA; it never augments global or Windows trust. Rustls still verifies the server chain, validity and IP SAN. No insecure fallback exists. Endpoints with no CA fingerprint retain their existing bundled public roots. Redirects remain prohibited. Revocation deletes both bearer credentials and enrolled CA bytes, while retaining audit records.

Permanent endpoint-record deletion is evaluated separately and is **not implemented** in this change. `endpoint_revoke` disables access and deletes credentials/CA, but retains the endpoint row. Do not delete SQLite records or treat deletion as revocation. A future removal operation must require an already revoked endpoint and preserve all immutable task/event/receipt history. This is a retention/cleanup follow-up, not the TLS blocker.

## Existing mechanisms verified by source inspection

- Literal private IP required for local/LAN endpoints; origin escape denied. Exact method and normalized URL path checked against immutable operations; query strings are not part of that comparison. This fixture rejects any query or alternate path itself. No redirect following or proxy inheritance.
- Authenticated non-loopback endpoints require HTTPS. Only bearer tokens are supported here. `credential-set ID` reads exact bytes on stdin (a trailing newline is invalid); Windows current-user DPAPI stores ciphertext and logs only enrollment. No token in proposals, URLs, command arguments or logs.
- GET retries: at most three attempts for transport errors, 429 or 5xx, with 250/500 ms backoff. PUT never automatically retries. A receipt's `automatic_retry:false` is not evidence that GET had one network attempt; use Pi logs. Each attempt has 5-second connect / 15-second total timeout, so a failing GET may take approximately 46 seconds overall.
- Outer `run` process observes `cancel-TASK`, waits 750 ms, kills the broker if still running and records `outcome_unknown`, cancelled=true, automatic_retry=false. `cancel-task` requires state=started. Client cancellation does not guarantee server processing stopped. Use a 10-second delayed GET and a server start event, not a timing guess.
- Shared proposal digest, explicit approval, immutable tasks/events and response receipts remain in the isolated ledger. Worker AppContainer network access remains denied; the narrow host HTTP broker performs approved requests.

## Exact Pi setup commands (DO NOT RUN UNTIL AUTHORIZED)

Use the existing SSH account `codiejanderson` and existing trusted host key. Do not change SSH settings, add keys, use sudo, open firewall rules or stop the health service. If prerequisites or the new port are unavailable, stop and report that blocker.

In an owner-operated SSH session on the Pi:

```sh
python3 --version
openssl version
cat /proc/device-tree/model
hostname -I
ss -ltn '( sport = :8765 or sport = :8766 )'
# Port 8766 must be unused. Record existing 8765 state; do not touch it.
umask 077
ASTRA_TEST_DIR="$HOME/astra-https-acceptance-20261109"
mkdir -m 700 "$ASTRA_TEST_DIR"  # Fails safely if the directory already exists.
cd "$ASTRA_TEST_DIR"
```

After that directory exists, copy only the prepared service from Windows (separate PowerShell session):

```powershell
scp -o StrictHostKeyChecking=yes 'C:\Users\Andersons\Documents\ChatGPT\1\tests\pi_https_acceptance_service.py' 'codiejanderson@raspberrypi.local:astra-https-acceptance-20261109/service.py'
```

Back on the Pi, in that exact test directory:

```sh
cat > ca.cnf <<'EOF'
[req]
prompt = no
distinguished_name = dn
x509_extensions = ca_ext
[dn]
CN = Astra temporary Pi acceptance CA 20261109
[ca_ext]
basicConstraints = critical,CA:TRUE,pathlen:0
keyUsage = critical,keyCertSign,cRLSign
subjectKeyIdentifier = hash
EOF
cat > server.cnf <<'EOF'
[req]
prompt = no
distinguished_name = dn
req_extensions = server_ext
[dn]
CN = Astra temporary Pi acceptance
[server_ext]
basicConstraints = critical,CA:FALSE
keyUsage = critical,digitalSignature,keyEncipherment
extendedKeyUsage = serverAuth
subjectAltName = IP:192.168.1.105
EOF
openssl req -x509 -newkey rsa:3072 -nodes -sha256 -days 2 -config ca.cnf -keyout ca.key -out ca.pem
openssl req -new -newkey rsa:3072 -nodes -sha256 -config server.cnf -keyout server.key -out server.csr
openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -days 1 -sha256 -extfile server.cnf -extensions server_ext -out server.pem
openssl verify -CAfile ca.pem -purpose sslserver -verify_ip 192.168.1.105 server.pem
openssl x509 -in ca.pem -outform DER -out ca.cer
openssl x509 -in ca.pem -noout -fingerprint -sha256
openssl x509 -in server.pem -noout -dates -ext subjectAltName
openssl rand -hex 32 > token.txt
chmod 600 ca.key server.key token.txt
sha256sum service.py ca.cer server.pem
python3 -u service.py --bind 192.168.1.105 --client 192.168.1.68 --port 8766 --cert server.pem --key server.key --token-file token.txt > service-session-1.jsonl 2>&1 &
ASTRA_TEST_PID=$!
printf '%s\n' "$ASTRA_TEST_PID" > service.pid
kill -0 "$ASTRA_TEST_PID"
head -n 1 service-session-1.jsonl
```

Keys and token are owner-only files in the isolated test directory; test **state** stays entirely in RAM. The CA key never leaves the Pi. New connections from any other source IP are closed before TLS wrapping. No OS firewall changes are required by this design. This is source-IP filtering plus bearer authentication, not device-bound client certificate authentication.

The server implements only authenticated GET `/state`, PUT `/state` and GET `/slow-health`. Unsupported routes/methods cannot mutate state. PUT JSON must contain exactly `run_nonce`, `expected_revision`, and integer `value` 0 or 1. Wrong nonce/revision returns 409 without mutation. A successful PUT increments revision. Each start creates a new nonce and resets RAM to zero. Every request logs a generated request ID, timestamp, method/path, auth result and state revision; writes also log body SHA-256. No bearer token is logged. `response_written` means the server wrote to its socket, not proof the client consumed it.

## Windows certificate identity verification — no OS trust import

After explicit deployment authorization and Pi certificate creation, use existing SSH trust to copy only the public DER CA. Compare its SHA-256 with the Pi-side `sha256sum ca.cer` through the trusted SSH session. Never copy ca.key or server.key.

```powershell
$certDir = 'C:\Users\Andersons\Documents\ChatGPT\1\.checkpoints\pi-https-cert'
New-Item -ItemType Directory -Path $certDir -ErrorAction Stop
scp -o StrictHostKeyChecking=yes 'codiejanderson@raspberrypi.local:astra-https-acceptance-20261109/ca.cer' "$certDir\ca.cer"
$actual = (Get-FileHash "$certDir\ca.cer" -Algorithm SHA256).Hash.ToLowerInvariant()
$expected = Read-Host 'Paste the independently checked Pi sha256sum ca.cer value'
if ($actual -ne $expected.Trim().ToLowerInvariant()) { throw 'CA identity mismatch' }
$actual  # Public certificate identity, not a credential.
```

Do **not** run Import-Certificate, modify Cert:\CurrentUser\Root, change LocalMachine trust, or disable certificate/hostname verification. The staged broker enrolls the DER public CA only into the explicitly authorized test endpoint. The old candidate still cannot use this private CA; use the verified staged binary.

## Broker setup / exact credential and proposal procedure

Use a new `.checkpoints/pi-https-RUN` ledger with the staged candidate and retain its exact binary hash. Run `init` and `check-isolation`. The following preparation snippet runs on Windows **only after owner authorization for the physical HTTPS test**, using a fresh ledger and the independently checked DER fingerprint:

```python
import hashlib, json, pathlib, subprocess, uuid
project = pathlib.Path(r'C:\Users\Andersons\Documents\ChatGPT\1')
broker = str(project / '.checkpoints/tls-candidate/runtime/adaptive-runtime.exe')
root = str(project / '.checkpoints' / ('pi-https-' + uuid.uuid4().hex))
ca = project / '.checkpoints/pi-https-cert/ca.cer'
fingerprint = hashlib.sha256(ca.read_bytes()).hexdigest()
expected = input('Independently checked Pi DER SHA256: ').strip().lower()
assert fingerprint == expected

def cli(*args):
    result = subprocess.run([broker, '--root', root, *args], capture_output=True, text=True, check=True)
    return json.loads(result.stdout)

cli('init'); cli('check-isolation')
definition = {'id':'pi-https-test','kind':'lan_device',
 'base_url':'https://192.168.1.105:8766','authenticated':True,
 'ca_sha256':fingerprint,'operations':[{'method':'GET','path':'/state'},
 {'method':'PUT','path':'/state'},{'method':'GET','path':'/slow-health'}]}
cli('tool-propose','pi-register','endpoint_register',json.dumps(definition))
print(json.dumps(cli('status','pi-register'),indent=2))
assert input('Approve exactly this test endpoint? Type APPROVE: ') == 'APPROVE'
cli('approve','pi-register'); cli('run','pi-register')
cli('endpoint-ca-enroll','pi-https-test',str(ca))
print('TEST_ROOT:',root)
# Preserve this TEST_ROOT for all later commands; do not use the active ledger.
```

No PEM bundle or private key is accepted. `ca.cer` is the single DER CA generated above. Enrollment is immutable/idempotent; a different CA requires revocation plus a new endpoint ID and fresh approval. Removing/changing the original CA file after enrollment cannot silently change trust. Modified stored bytes fail the approved fingerprint check. The same fingerprint appears in successful scoped HTTPS response receipts as `tls_ca_sha256`.

For each operation: `tool-propose TASK ACTION JSON`, inspect exact task/digest, `approve TASK`, then `run TASK`, all with the same `--root TEST_ROOT`. Collect `status TASK`, `events`, and Pi logs. Use a unique task ID for every new operation; approval is never inferred from a previous GET. Use Python subprocess argument arrays or the native UI to avoid PowerShell JSON escaping errors.

Enroll the token with exact stdin bytes, no command-line token, newline or Windows plaintext token file. This Python example is to be run only after authorization, with the selected test binary/root paths set explicitly:

```python
import subprocess
broker = r'C:\Users\Andersons\Documents\ChatGPT\1\.checkpoints\tls-candidate\runtime\adaptive-runtime.exe'
root = r'C:\Users\Andersons\Documents\ChatGPT\1\.checkpoints\pi-https-RUN'
secret = subprocess.check_output(['ssh','-o','BatchMode=yes','-o','StrictHostKeyChecking=yes',
 'codiejanderson@raspberrypi.local','cat astra-https-acceptance-20261109/token.txt']).strip()
try:
    subprocess.run([broker,'--root',root,'credential-set','pi-https-test'],input=secret,check=True)
finally:
    del secret  # Limits lifetime; Python does not promise memory zeroization.
```

## Required ordered verification and evidence

1. **TLS negative and positive:** first register a separate authenticated endpoint with the same origin/GET but no ca_sha256, enroll the token, and verify the actual broker GET fails certificate validation with no authenticated request_start at the Pi; then revoke that negative-test endpoint. A pinned endpoint without CA enrollment must instead fail locally with endpoint CA not enrolled. With the exact enrolled CA and IP SAN, the main endpoint must succeed. Validate wrong CA/wrong IP-SAN fixture rejection separately without changing the permitted target or disabling validation. Capture broker error, certificate fingerprints/validity and Pi TLS events. Local TLS sockets already verify these TLS negative cases; real Pi TLS evidence is still required.
2. **No/wrong token:** before credential enrollment, approved `/state` fails `credential missing` locally. Store a dummy invalid token via stdin, issue fresh approved GET: expect 401 and authenticated=false in Pi log, no state change. Enroll correct token; GET returns model, nonce, value=0, revision=0. 401 is not retried. Never put token text in evidence.
3. **Authority negatives:** propose but do not approve PUT `/state`; run must deny locally with no Pi request. Approve GET `/forbidden`, DELETE `/state`, or an origin-escape proposal: must fail locally before transmission. Check each isolated time window against the Pi log. The service independently rejects extra query strings and unsupported routes.
4. **One reversible write:** approve PUT `/state` body `{"run_nonce":"NONCE_FROM_GET","expected_revision":0,"value":1}`. Expect 200, value=1, revision=1, exactly one corresponding Pi body hash. Fresh approved GET confirms it. Re-run the completed task: must not emit another PUT or change revision. Do not automatically rerun a failed/uncertain PUT.
5. **Safe automatic restoration:** only after an approved fresh GET proves the same nonce and expected revision from the successful test write, issue a **fresh, explicitly approved** PUT with value=0 and that revision. Expect revision increment and GET value=0. The owner can preauthorize this narrowly scoped cleanup step when authorizing the whole test. If the write was uncertain, first reconcile via GET + Pi logs; if nonce/revision is unexpected or the read fails, do not guess or retry a write. Stop the temporary service to discard its RAM state and record cleanup as partial. SIGINT/SIGTERM joins active handlers then logs shutdown_reset to zero. Forced kill cannot produce a reset receipt; loss of process memory must not be called a broker-verified reset.
6. **Active cancellation:** start a fresh approved GET `/slow-health` using a child `run` process. Observe that task=started and a matching authenticated request_start in Pi logs. Then `cancel-task TASK`; require return within 3 seconds (target approximately 750 ms plus overhead), task=outcome_unknown and receipt cancelled=true/automatic_retry=false. Wait beyond 10 seconds and inspect Pi finish/disconnect; no automatic redispatch may occur. A server finish after client termination is allowed and must be reported. Subsequent `/state` must work and show unchanged value/revision.
7. **Disconnection recovery:** stop only the temporary test PID via SIGTERM; verify port 8765 still returns its original health JSON. Fresh approved GET to 8766 must fail within the broker's total retry bounds. Restart the same temporary service with a new log `service-session-2.jsonl` and same token/cert; expect a **new nonce**, value=0, revision=0. Use fresh approved GET for recovery; never replay old writes across sessions. The read-only health service remains untouched.
8. **Credential revocation:** approve and run `endpoint_revoke` with `{"endpoint":"pi-https-test"}`. `endpoints` must show active=false, credential_stored=false. Fresh approved GET must fail locally and produce no Pi request. Preserve tasks/events/receipts. Literal row removal is unsupported until the separately reviewed endpoint removal operation exists; leave a revoked audit record rather than deleting SQLite rows.
9. **Durability:** reload in a fresh broker process, run recover, compare task states/receipts and events, check database integrity. Archive redacted Pi JSONL, broker JSON, hashes, TLS identity and the correlation table. Verify zero state before revocation where safe; do not resurrect revoked credentials for cleanup.

## Stop / cleanup commands after the authorized run

In the original Pi session, verify the PID still belongs to this exact service before signalling it:

```sh
cd "$HOME/astra-https-acceptance-20261109"
ASTRA_TEST_PID=$(cat service.pid)
ps -p "$ASTRA_TEST_PID" -o pid=,args=
# Confirm args identify this directory's service.py and test port 8766.
kill -TERM "$ASTRA_TEST_PID"
wait "$ASTRA_TEST_PID"  # In the shell that started it.
tail -n 3 service-session-1.jsonl
```

Archive only service source/config/public certificates and redacted logs over existing SSH. Never archive token.txt, ca.key or server.key. After confirming shutdown and evidence export, remove exactly those three temporary secret files (`rm -- token.txt ca.key server.key`) from the verified test directory; do not recursively delete a computed directory or remove unrelated files. Stop/restart sessions use their own PID/log records. Do not touch SSH files, the existing 8765 service or OS configuration. The service has no administrative, filesystem or remote-shell HTTP endpoint.

## Status at delivery

| Requirement | Status | Basis |
|---|---|---|
| Endpoint-scoped CA implementation / TLS negative tests | VERIFIED (local) | `evidence/endpoint-tls.json`, actual local TLS handshakes, CLI enrollment and tamper tests. |
| Capability/security/public HTTPS regressions | VERIFIED | Eleven suites rerun; `evidence/tls-*-run.log`. |
| UI controller regressions and changed native form | VERIFIED (observed scope) | `evidence/tls-desktop-ui.log`, `tls-native-ui-accessibility.txt`; no final native permission confirmation automated. |
| Staged installer payload | VERIFIED (payload only) | `evidence/tls-candidate-payload.json`; no active installation replaced. |
| Deployment preparation | PARTIAL | Service and exact instructions prepared, not deployed. |
| Permanent endpoint deletion | NOT TESTED / separately deferred | Revocation and credential/CA deletion work; retained row/history deliberately preserved. |
| Real Pi HTTPS/auth/write/cancellation/recovery | NOT TESTED | Requires owner authorization for remote setup and the explicit physical operations. |
| Clean install/upgrade and final manual UI | BLOCKED | Disposable Windows target/operator still required. |
| Full physical LAN / MVP | PARTIAL / INCOMPLETE | Existing read-only physical HTTP evidence is not a substitute for the pending HTTPS tests. |

## Certificate timing remediation (2026-11-09)

VERIFIED local timing-helper checks: seven cases in `evidence/pi-certificate-timing-tests.json`, including parsing the saved Pi CA. The runner parses actual CA DER and leaf PEM validity, waits at most 120 seconds until both are valid on Windows with a two-second boundary margin, and requires at least 60 seconds remaining overlap. Expired certificates, excessive skew and insufficient overlap fail closed. Neither clocks, certificate dates, TLS policy nor broker binaries change. Unknown-CA rejection now requires an actual UnknownIssuer error. Previous raw reports are archived by SHA-256 before replacement.

Physical validation of this remediation is NOT TESTED pending an owner-interactive SSH rerun and evidence review. Physical HTTPS remains PARTIAL; authenticated writes/readback, cancellation and recovery are not promoted. Password-only SSH requires local password entry. Run in PowerShell:

```powershell
python "C:\Users\Andersons\Documents\ChatGPT\1\tests\pi_https_physical_acceptance.py"
```

The authorized runner uses a separate staging root, performs the physical checks and cleanup, and records Pi logs and receipts. Review those results before changing physical acceptance statuses. No active installation or Windows trust-store change is required.

## Completed physical execution

The bounded timing wait and authorized physical scope passed on 2026-11-09. See `evidence/physical-pi-https-review.json` and the latest `PHYSICAL_LAN_ACCEPTANCE.md` review. Cleanup confirmed; no service or enrolled credential remains active. Earlier pending statements describe preparation, not current acceptance. Other MVP gates remain incomplete.
