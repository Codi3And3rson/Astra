# Astra local development

The original project and installed Astra are preserved. No installer is involved.
The managed application uses a copy of the development ledger, initially six
saved notes. The installed app retains its separate ledger and remains available
through its original Start menu shortcut. These independent histories are not
silently merged. Both have consistent backups under `preservation`.

## Daily use

Run `C:\Users\Andersons\AstraLocal\Astra.ps1` (no arguments). It opens the selected
verified release and holds a controller lock until the app closes. Use this one
launcher for future updates; do not run an executable from a build directory.

| Directory under `C:\Users\Andersons\AstraLocal` | Purpose |
| --- | --- |
| `dev` | Active Git worktree, branch `codex/local-workflow` |
| `verified` | Detached worktree at the selected verified release commit; do not edit |
| `data/.runtime` | Persistent notes, task history, DPAPI credentials and encrypted drafts |
| `data/assets` | Hash-pinned model and backend files; outside source and releases |
| `data/webview` | Persistent WebView preferences/session settings |
| `builds/<id>` | Exported committed source, build output, synthetic test data and logs |
| `releases/<id>` | Frontend/broker/worker pair, hashes and verification record |
| `snapshots/<id>` | Pre-transition ledger, outputs and settings; never automatically restored |
| `preservation` | Original source/evidence, installed binaries and separate original ledgers |
| `remotes/astra-private.git` | Owner-private bare Git remote for offline pushes |

The original Git directory remains in `Documents\ChatGPT\1\.git`. Do not delete
that directory: both worktrees share its object database. Original binaries,
source, checkpoints, installers, model assets and runtime remain in place.

## Make a change

```powershell
cd C:\Users\Andersons\AstraLocal\dev
# edit source, then review and commit it
git diff
git add <specific-files>
git commit -m "Describe the change"
.\Astra.ps1 build
# Build prints a verified candidate ID only after all gates pass.
# Close Astra Local normally, then:
.\Astra.ps1 promote <candidate-id>
C:\Users\Andersons\AstraLocal\Astra.ps1
```

Builds require a clean commit. They export that commit to an isolated build
directory, compile both Rust packages using pinned locks and `--offline`, run
unit and integration regressions plus frontend controller tests, then run real
AppContainer checks and a note/approval/no-replay smoke test with the packaged
release binaries. Tests never write historical evidence or use the daily ledger.
Synthetic loopback HTTP/TLS services are local fixtures, not internet dependencies.
Physical device, real model, and native UI evidence keeps its original scope;
these finite regressions are not a new certification of all hardware behavior.
The packaged desktop also runs a read-only bridge probe against the packaged
broker, and the release smoke test proves that the maintenance lease blocks both.
`tests/local_workflow_lifecycle.py OLD_ID NEW_ID` exercises real switches on a
synthetic ledger, including an isolation failure and notes created after update.

The first build needs the existing Rust, MSVC/.NET, Python, Node and cached Cargo
dependencies. No tool installation or package download occurs. To add a new
dependency, explicitly populate the cache separately before offline building.

## Promotion and rollback

```powershell
.\Astra.ps1 status
.\Astra.ps1 rollback
.\Astra.ps1 backup-git
```

Promotion is explicit and refuses an open managed desktop, active broker or
concurrent maintenance operation. Running the build pipeline never switches the
daily application. Frontend, broker and worker are inseparable hashed artifacts
from one source commit. The frontend's broker is resolved beside its executable;
runtime data is selected explicitly, not discovered through source directories.

Every transition snapshots data, holds old approvals, marks started effects
`outcome_unknown`, pauses routines, reinitializes the worker, reruns isolation and
revalidates the configured model. Pending proposals remain unapproved. Uncertain
effects are never retried. Revoked tasks require a new proposal, not reapproval of the old task.
Review uncertain outcomes manually; create a new
proposal only after resolving whether the original action happened. Resume a
routine explicitly after reviewing its schedule and scope.

Rollback selects the previous verified pair but keeps the **current** ledger and
all notes written since the update. Exact SQLite schema fingerprints must match.
Schema changes require a separately reviewed migration and are refused by this
workflow. Snapshots are recovery evidence, not an automatic data rewind.

An interrupted/failed switch leaves `transition.json` and blocks launch. Inspect
the transition log in its named snapshot, fix the cause, and repeat `promote` for
the journal's target. No old or new application launches automatically after a
failed switch. Release tampering, missing binaries, dirty verified source or
failed isolation likewise fail closed. If no prior managed version exists,
rollback refuses; the original installed Astra remains a separate fallback.

## Security and preservation

AEGIS, AppContainer, exact native owner approvals, bounded executors and DPAPI
are retained. Fresh managed data has a fresh AppContainer identity; copied
project/endpoint/device enrollments require fresh owner review. Credentials stay
encrypted under this Windows account. The external tree is restricted to the
owner, SYSTEM and Administrators; it is not protection from a compromised owner.

Raw historical acceptance evidence is retained byte-for-byte in the original
tree and `preservation/original/evidence`, with `original-sha256.json`. It is not
rewritten by tests or automatically pushed. Source Git excludes runtime data,
models, private validation output, raw evidence, SQLite files and private keys.
Do not force-add these files. Git source tags preserve the initial and v3 source
checkpoints. There was no earlier Git commit history to recover.

Snapshots intentionally share immutable `data/assets` rather than duplicate
multi-gigabyte models. Original model copies also remain preserved. There is no
automatic garbage collection of releases, builds, snapshots or evidence.

## Private GitHub remote

`origin` is `https://github.com/Codi3And3rson/Astra.git`, verified private.
The default branch is `codex/local-workflow`. Both source branches and all
preservation/verification tags were pushed without rewriting history.

After reviewing and committing source changes, publish when online:

```powershell
git push origin HEAD
git push origin --tags
```

Everyday development, tests, launches, promotion and rollback remain offline.
`local-backup` is the separate owner-private bare Git remote on this machine;
use `backup-git` after commits. A same-disk remote is not a disaster-recovery
backup; include it and the separately protected data in your normal backups.

Runtime data, credentials, model weights, build output and raw acceptance
evidence are excluded from source Git and were not uploaded. Review tracked
files before pushing; `.gitignore` does not remove already committed data.
GitHub authentication is stored through the GitHub CLI credential integration,
not in this repository. The earlier expired login was repaired before publishing.

Git commits currently use the explicitly local identity
`Astra local development <astra@localhost>`; set this repository's Git author
identity to your preference for future commits.

## Isolated native acceptance

See [NATIVE_ACCEPTANCE.md](NATIVE_ACCEPTANCE.md) for the candidate walkthrough.
`tools/native_acceptance.py prepare <candidate>` creates synthetic pending tasks
and a separate WebView profile; `launch <candidate>` verifies that exact release.
No promotion or daily-runtime access is required. Build gates now include the
finish regression and version-checked offline Playwright/axe accessibility suite.

## Image creation

Images uses a separate hash-pinned model enrollment and stores versions under
the selected runtime. Initial setup is available in the Images workspace;
generation remains offline. See `NATIVE_IMAGES.md` for asset and acceptance scope.
Promotion revalidates compatible image enrollments. Rollback to a release with
an older image format preserves files/configuration and disables that image
verification until a compatible release is selected. No daily promotion is
performed by image-development tests.
