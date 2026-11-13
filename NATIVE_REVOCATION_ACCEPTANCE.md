# Native pending-task revocation acceptance

VERIFIED on 2026-11-12. Definition of done met for task `native-revoke-1794540496376231000`.

Desktop SHA-256: `0edba3bd1d09438f32d327f31dfaf2fa11afe7fc12ad64d9eab064872675c77c`

Broker SHA-256: `23a8b3fb05dfd26e949bd472a355fad0b4bd401ea9102bda3298c1d8f3b38b96`

## Fix and test

The prior broker allowed revoked task IDs to be approved again. The staged approval transaction now requires revoked=0 and state proposed/approved, and does not clear revocation. The native status label now reads Revoked. Locked release builds, targeted broker regressions, existing frontend controller regressions and AppContainer isolation checks passed. No installation or model changes were made.

The owner revoked the unapproved harmless cmd echo proposal using Don't run this task / Withdraw permission. A second native window held the same proposal's stale pre-revocation view. The owner attempted Review and run / Yes there; the broker rejected it with:

> error: task cannot be approved in its current state; revoked tasks require a new proposal

No approval was granted. Ledger events remain exactly seq 8 proposed and seq 9 revoked. State is revoked, revoked=true, approval expiry=0, receipt=null. There is no owner_approved or started event. The sampled process observer saw no cmd.exe or adaptive-worker.exe descendant in either native test session; the decisive evidence is the rejected broker transaction and absent execution-start record, corroborated by the observer.

Both staged desktop processes exited, then the exact desktop executable was restarted. Native task details recovered the same task ID, Revoked status, revoked=true and receipt=null; no execution control was offered. Terminal tasks / Past tasks and results showed the exact task suffix 76231000 as Revoked, with no pending task. Supplemental direct broker approve and run probes after restart both returned exit 1, respectively rejecting current state and missing current approval. All task fields and event records remained unchanged. SQLite quick_check was ok.

The first test task `native-revoke-1794540286034826500` remains preserved with two revocation events and no execution. Its two views were both refreshed, so the replacement task above was required for the stale-view negative test. Neither task was unrevoked or deleted.

## Evidence

`evidence/native-revocation-verified.json` contains the complete result and SHA-256 evidence manifest. Native rejection, restored details and Tasks history are in `native-revocation-rejection-ui.txt`, `native-revocation-restored-details.txt`, and `native-revocation-history-ui.txt` under evidence. Ledger snapshots before/after rejection and restart, observer logs, and post-restart broker rejection outputs are linked by that manifest.

This closes only native pending-task revocation and its restart persistence. Earlier cancellation evidence retains its original build hashes; unrelated acceptance gates and MVP status are unchanged. Active installation preserved.
