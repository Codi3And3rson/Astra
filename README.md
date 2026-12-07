# Astra

A local-first Windows AI assistant that runs on your device and asks for approval before it acts.

## Project status

**Works today in the 0.2.2 preview:** Select a verified local model, draft notes without cloud inference, approve proposed file writes, and search saved notes after restarting.

**Still in development:** The [0.3.0 candidate](ASTRA_0_3_CANDIDATE.md) expands the toolset, including project work and scheduled routines. The full MVP and clean-machine installer acceptance are not complete. See the [capability audit](ASTRA_CAPABILITY_AUDIT.md) for what has actually been tested.

**Source license:** No project-wide license is published here yet. Public access to the source does not grant permission to redistribute it.

## Screenshots

![Astra Command Center showing the local workspace, note composer, and runtime panel](docs/screenshots/command-center.png)

*The Astra 0.3.0 Windows development build in a fresh demo profile, before model setup.*

## First-time setup on Windows

**A Git clone does not include the app installer or model weights.** The 0.2.2 preview is for Windows 11 x64. No installer is currently published in [GitHub Releases](https://github.com/Codi3And3rson/Astra/releases). If you are building from source, start with the [build and packaging notes](ASTRA_RELEASE.md#build-and-reproduce) and the [desktop build notes](DESKTOP.md#build-and-check). The older examples below assume an already configured development workstation.

### Set up the local model (Astra 0.2.2 preview)

1. Once the preview is installed, open **Astra** from the Windows Start menu.
2. Download [`Qwen3.5-9B-Q4_K_M.gguf`](https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/blob/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf) (about 5.7 GB). Save it in a permanent local folder outside the repository.
3. In Astra, open **Settings → Browse…**, choose the downloaded file, then select **Verify and use local model**. The preview checks the file and runs a short validation before activating it; it does not download models automatically.

The download is a one-time step. Inference runs locally; pulling repository updates does not replace the model file. See the [release guide](ASTRA_RELEASE.md) for preview behavior and verification details.

The notes below describe the original Qwen2.5 feasibility checkpoint and historical baseline; current behavior and limits are documented in the release guide.

# Adaptive Runtime — Windows local-model MVP

**All three bounded checkpoints pass on this workstation.** The CLI can run a pinned local model inside AppContainer, retain its output as an unapproved proposal, execute an explicitly approved note through a restricted worker, and recall the observed result after restart. This is a narrow MVP, not the complete architecture or a production security certification.

## Desktop interface

Run `.\launch-desktop.ps1` from this directory to open Adaptive. See [DESKTOP.md](DESKTOP.md) for launch/build instructions, the approval workflow, screenshots, and focused UI checks. The desktop retains the existing broker and AppContainer boundary.

The desktop supports model drafting, manual note composition, editing an existing note into a fresh proposal, explicit approval, and searching all saved note content. Each revised draft requires its own approval. This is a local notes MVP; installer distribution, active inference cancellation, and broader executable tools remain open.

## Use it

These historical examples assume the release binaries, model and runtime are already configured on the local workstation. From the project directory in PowerShell:

```powershell
.\runtime.ps1 infer my-checklist 'Write a short checklist for preparing a project backup.'
.\runtime.ps1 status my-checklist
# Review the proposal before approving its exact contents:
.\runtime.ps1 approve my-checklist 300
.\runtime.ps1 run my-checklist
.\runtime.ps1 recall backup
```

Use a new task ID for each request. `infer` does not approve or execute its output. `run` requires current approval and matching isolation evidence. `approve` is a trusted local-Windows-account action; this MVP does not protect against a compromised owner session or another unrestricted process under that account.

For deterministic input, use `propose ID CONTENT`. Other commands: `status [ID]`, `revoke ID`, `recover`, `events`, `import PATH`, `check-isolation`, `configure-model MANIFEST`. Import follows `protocols/proposal.schema.json`; unexpected approval or target fields are rejected. The only effect is `create_note`, using broker-generated filenames under `.runtime/outputs`. No arbitrary target paths, shell commands, remote deployment or startup service are exposed.

## What passed

See `CHECKPOINTS.md`, `evidence/checkpoint-1-2.json` and `evidence/checkpoint-3.json`.

- Eleven focused integration groups cover durable commits, schema/digest checks, explicit authorization, reparse-path rejection, OS-denied private-file/network/child-process access, timeout termination, real file effects, duplicate dispatch and actual crash recovery.
- A separate unit test confirms asset hashes reject tampering and open asset handles prevent replacement/modification during use.
- One final local-model acceptance task produced the requested three-part backup checklist, remained unapproved, was denied before approval, then executed and was recalled after a fresh CLI process.

The final measured model process took 1.392 seconds; the complete `infer` command took 1.757 seconds including asset validation. Windows job accounting reported peak process memory of 490,475,520 bytes (about 468 MiB). This is one small task, not a general model-quality or throughput benchmark; job memory accounting is not total system memory.

## Build and reverify after code changes

Rust 1.99.1 MSVC is pinned. The user-level toolchain is under `%USERPROFILE%/.cargo` and `.rustup`; machine PATH is unchanged.

```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build --locked
& "$env:USERPROFILE\.cargo\bin\cargo.exe" test --locked
python tests\checkpoints.py
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build --release --locked
.\runtime.ps1 init
.\runtime.ps1 check-isolation
.\runtime.ps1 configure-model evidence\model-manifest.json
# Optional: one model acceptance task after relevant model/adapter changes:
python tests\model_smoke.py
```

`init` preserves the database, refreshes the worker executable, and invalidates prior isolation evidence. Base evidence binds launcher/worker hashes; model evidence additionally binds its exact manifest. Reverify after relevant OS/security configuration changes. Failed rechecks invalidate their prior evidence. There is no unrestricted fallback.

## Local backend and scope

The model is Qwen2.5-0.5B-Instruct Q4_K_M (491,400,032-byte GGUF, Apache-2.0) from the publisher's immutable revision. The CPU-only llama.cpp b12110 archive is 24,708,445 bytes. Both downloads matched hashes supplied by their upstream metadata; extracted assets are pinned in `evidence/model-manifest.json`. The manifest contains this workstation's absolute paths. License copies are in `models/LICENSE-Qwen.txt`, `vendor/LICENSE-llama.txt`, and the backend's LLVM OpenMP notice.

Each inference has four CPU threads, 2,048 context tokens, at most 128 generated tokens, a 60-second deadline and a 2 GiB job process-memory limit. No GPU backend, Python ML stack or cloud inference is used. A single small model was selected to validate the path cheaply, not because it is the best general-purpose model.

The model has a distinct capability-free AppContainer identity. It receives read/execute access to pinned backend assets, read access to the model, and non-inheriting read/list access to the backend directory for DLL discovery. It receives no project-wide or general write access. Only output/log handles are inherited; environment variables are allowlisted. Model assets remain held against replacement while executing. Configuration is limited to one pinned model per runtime to avoid accumulating access grants when switching models.

## Security boundary and limits

The launch fix uses `DETACHED_PROCESS` instead of `CREATE_NO_WINDOW`: console initialization was failing before worker code ran. The AppContainer token, blocked child creation, explicit handle inheritance, job limits and fail-closed checks remain enabled. No desktop ACL, firewall exception or privilege elevation was needed. Temporary debugger instrumentation was removed.

The broker runs separately under the trusted owner account. Workers run in AppContainer. SQLite WAL with FULL synchronization stores task transitions, grants, receipts and sourced recall. Models cannot enter the broker or turn recalled text into approval. A file executor receives one pre-opened output handle, not a writable directory.

Finite fixtures do not prove universal injection resistance or full OS isolation. AppContainer has its normal platform-accessible resources and per-profile storage. Active owner cancellation, immediate revocation of an already dispatched effect, disk quotas, signing/update governance, broader race/fault coverage, independent owner authentication and general-purpose agent planning remain future work. Revocation blocks new dispatch; it cannot undo completed effects. Recall verifies stored output, not factual truth.

No service, recurring schedule or background agent remains running. Per-user AppContainer profiles and their explicit file-read ACLs persist. Rollback requires stopping the CLI, preserving desired data, and removing those exact profiles/ACLs plus project-generated files as appropriate; deleting folders alone does not remove OS profiles. Profile names and artifact hashes are recorded in the checkpoint evidence. Do not uninstall Rust if other projects use it.

## Offline specialist tools

See [OFFLINE_INTELLIGENCE.md](OFFLINE_INTELLIGENCE.md) for semantic memory, code,
document, data, graph and symbolic-math operations, preserved resources, setup
and acceptance limits. Specialists use the existing exact approval flow.
