# Filesystem broker routing audit

The failure was a missing capability, not an inaccurate executor receipt.
`terminal-propose` previously called `terminal::prepare`, which translated Desktop
folder prose into `New-Item` and kept action `terminal`. The native bridge then
approved and ran that immutable terminal proposal. `terminal::execute` correctly
used AppContainer, which had no Desktop write authority.

The replacement routes supported prose into action `create_directory` with a
single exact absolute `path`. It never promotes a terminal approval or executes
PowerShell on the owner side. Direct capability proposals receive the same checks.
The native owner dialog displays the operation, path, executor, task and digest.

`src/filesystem.rs` resolves the current owner Desktop independently at execution,
requires an exact direct child, rejects reserved/ambiguous names and existing
objects, checks FILE_ADD_SUBDIRECTORY access, and holds each ancestor without write
or delete sharing. Every handle rejects reparse points. The actual create uses
create_dir (never recursive); a separate open and metadata read verifies success.
The broker checks the immutable digest, expiry, revocation and cancellation under
an immediate ledger transaction immediately before creating. That transaction
serializes revocation with the short effect: a revocation committed before the
check wins; an effect already executing cannot be undone. Consumed requests fail
on replay. Crash/verification uncertainty is never automatically retried.

Success receipts name `scoped-filesystem-broker`, the operation, digest, actual
path and verified postcondition. Failures name the same actual executor and do not
claim success. Historical terminal receipts remain unchanged. AEGIS and the
binary-bound isolation gate still guard dispatch; terminal sandbox grants are
unchanged and read-only for enrolled project files.

`archive-tasks KEEP_ID` appends archive events and revokes pending archived
approvals, refusing any started effects. It never deletes proposals, receipts,
events or saved knowledge. The candidate hides archived tasks from active views
and exposes their receipts in an expandable archive. The unchanged daily release
may still render historical entries until separately promoted.

Build regressions: Rust temporary-directory creation, no authorization, existing
target, junction ancestor escape and ACL-denied parent; CLI isolated-ledger routing,
unauthorized paths, missing/expired/revoked approvals, replay and receipt-preserving
archival; existing terminal/isolation/recovery/security/UI suites. No test receives
a configurable production filesystem scope. Automated regressions never create a
folder in the real Desktop or use the daily runtime.

Native acceptance uses `tools/native_acceptance.py prepare-filesystem CANDIDATE`.
It starts an empty isolated ledger and WebView profile. Enter "Create a desktop
folder called new project." and inspect/approve the exact native request. Native
owner approval and receipt observation remain required before claiming acceptance.
No promotion or installation is authorized by this audit.

Validated candidate: `ec1bef3c4766-1794599631038591800` (source `ec1bef3c4766`).
All offline build gates passed, including filesystem, AppContainer, capability
security/recovery, frontend accessibility, packaged pair and maintenance checks.

Daily cleanup archived 11 historical tasks and retained
`filesystem-broker-development` as the only active task. A consistent SQLite
backup and verified unchanged receipts/knowledge are recorded in
`AstraLocal/snapshots/filesystem-task-archive-1794599765408837600`.

Native review observed the exact requested sentence produce `create_directory`
and display `C:\Users\Andersons\Desktop\new project` with executor
`scoped-filesystem-broker` in both the task page and native owner dialog.
Task: `terminal-1794617009164241400` (the legacy ID prefix is not the executor).
Digest: `75b6440c73049a99724cfbcf30d2fccbc284730df72b6d94a9ae407633095e3d`.
Owner chose Yes in the native dialog. The task completed with a verified
`scoped-filesystem-broker` receipt, and Astra displayed **Succeeded (verified)**.
An independent lstat confirmed the exact target is a directory without the
reparse-point attribute. Replay of this actual completed request was rejected,
with its receipt unchanged. Native filesystem acceptance: **PASS**. Evidence:
`AstraLocal/acceptance/ec1bef3c4766-1794599631038591800/filesystem-native-result.json`.
The candidate remains unpromoted and uninstalled. Three earlier exploratory
acceptance tasks were archived with their receipts preserved. Native observations
are under the candidate acceptance directory, separate from the daily ledger.
