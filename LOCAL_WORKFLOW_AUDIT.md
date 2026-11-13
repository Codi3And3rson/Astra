# Pre-migration audit — 2026-11-12

## Existing layout

`C:\Users\Andersons\Documents\ChatGPT\1` contains an unborn `master`
Git repository: no commits, remotes or other worktrees. Source, tests and evidence
are untracked. No existing history will be rewritten.

| Location | Role / preservation |
| --- | --- |
| `src`, `desktop`, `protocols`, Cargo locks | Original Rust broker/worker and Tauri frontend; baseline in Git and external copy |
| `evidence`, acceptance/release Markdown | Historical acceptance, with partial/unverified limits; preserve bytes, do not overwrite with new test output |
| `.checkpoints/usability-v1`, `v2`, `v3` | Separate evolving UI source, binaries and ledgers; v3 adds encrypted drafts and native revocation fixes; preserve originals and version source separately |
| `target`, `desktop/target`, `.checkpoints/*build*` | Different compiled versions; never infer compatible pairing from filename or timestamp |
| `dist`, preview `package`, MSI extraction directories | Historical installers and staged payloads; retain, do not install |
| `.runtime` | Development ledger: six completed notes and one approved task at audit; retain original and SQLite backup |
| `%LOCALAPPDATA%\Programs\Astra` | Installed stable app; leave binaries, shortcuts and registration untouched |
| `%LOCALAPPDATA%\Astra\.runtime` | Installed ledger: one completed and one proposed task; leave untouched and back up separately |
| `models`, `vendor`, `.model-validation` | Model assets/backend libraries and private trial data; exclude from source Git |

No Astra/adaptive process was found during the initial process audit. Three
independent ledgers (development, installed, v3) were inspected read-only; they
must not be silently merged. Credentials are Windows-account-bound DPAPI data.

## Risks and controls

1. No committed source baseline: capture original files before edits, commit
   curated source only, and create separate development and verified worktrees.
2. Root source is older than v3 source. Preserve original baseline and preview
   sources; carry forward v3 functionality with its tests, not its release claims.
3. Test scripts write evidence and create fixtures relative to source. Execute
   them in disposable exported source snapshots outside working source and data.
4. Broker/worker evidence binds binary hashes. Package frontend, broker and worker
   from one commit; recheck isolation after switching, fail closed on failure.
5. Desktop previously discovers its root from executable/compile-time paths.
   Introduce explicit managed runtime selection and colocated broker resolution.
6. SQLite uses WAL. Use the SQLite backup API, not a raw live database copy.
   Preserve outputs, encrypted drafts, model configuration and credentials.
7. A moved ledger must not share its original AppContainer identity or stale
   project grants. New copies require a fresh identity and isolation checks.
8. Routine startup can dispatch preauthorized reads. Hold schedules and revoke
   pending approvals on transitions; never retry uncertain effects. Preserve
   receipts/history and require fresh owner decisions.
9. Rollback must retain current data, not restore an old ledger over new notes.
   Refuse incompatible schemas; retain snapshots for explicit recovery only.
10. No hosted remote identity is established. Prepare an owner-private local bare
    remote and offline push workflow; hosted publishing needs an explicit owner
    and private repository destination. Never push runtime data or raw evidence.

## Preservation gate

External preservation root: `C:\Users\Andersons\AstraLocal\preservation`.
The audit backup includes original source, historical evidence, staged v3
payload, installed binaries and consistent backups of the three ledgers.
`original-sha256.json` records copied source/evidence hashes. Existing originals,
models, build trees, installers and installed application remain in place.
Implementation may proceed only after this backup completes and verifies.

The new daily runtime will start from a copy of **development** data (six notes),
while installed daily-use data remains separately available in the installed app
and backup. No claim is made that distinct histories have been merged.
