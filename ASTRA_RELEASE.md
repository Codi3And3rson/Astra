# Astra development and preserved 0.2.2 preview

**The eight-capability MVP is incomplete.** The new [0.3.0 development candidate](ASTRA_0_3_CANDIDATE.md) implements all eight capability adapters and has additional software acceptance evidence. It has not replaced the installed preview. See [the current capability audit](ASTRA_CAPABILITY_AUDIT.md) for implementation scope, verification and remaining work. References below to earlier MVP checkpoints describe the historical notes-only scope.

Install `dist/Astra-0.2.2-x64.msi`, then open **Astra** from the Start menu. Windows 11 x64 is required. The MSI is a local preview build, not Authenticode-signed; it has no publisher certificate or established SmartScreen reputation.

## Included and stored separately

The per-user MSI installs under `%LOCALAPPDATA%\Programs\Astra` by default. It includes the desktop, broker, worker, pinned llama.cpp b12110 CPU runtime, Microsoft Visual C++ app-local runtime DLLs, licenses, and Microsoft's signed **offline** WebView2 installer. The WebView2 installer runs only when its registration is absent. Existing shared WebView2 installations are not removed by uninstall.

No GGUF weights are in the MSI. On first launch the app initializes its ledger and checks AppContainer isolation automatically. In Settings, use **Browse…** to choose the verified `Qwen3.5-9B-Q4_K_M.gguf`, then **Verify and use local model**. A wrong checksum is rejected. A separate validation runtime checks isolation and completes a bounded inference before the active configuration changes. There is no background model download or silent model substitution.

Download the supported file from the [pinned Unsloth release](https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/blob/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf). On this development workstation it is already downloaded and selected. Other GGUFs are deliberately rejected by this release's built-in enrollment UI.

Persistent tasks, approvals, receipts, outputs, and memory are in `%LOCALAPPDATA%\Astra\.runtime`. Appearance preferences remain in the existing `local.adaptive.desktop` WebView profile, retaining compatibility with the earlier desktop. Installer upgrades and repairs do not replace these stores. Uninstallation removes installed application files, shortcuts, and the runtime's AppContainer profiles/read grants; it preserves notes, configuration, logs, appearance preferences, and externally selected model files. Reinstall restores the restricted worker and re-verifies isolation.

The development workspace's `.runtime` remains a separate preserved ledger; installation does not silently migrate or delete it. The existing launcher still opens that development workspace. Qwen2.5 weights and `evidence/model-manifest.json` remain available for explicit rollback through `configure-model`.

## Compatibility and configuration

- Official model: [Qwen/Qwen3.5-9B](https://huggingface.co/Qwen/Qwen3.5-9B), Apache-2.0, revision `c202236235762e1c871ad0ccb60c8ee5ba337b9a`.
- Quantization: Unsloth Q4_K_M, revision `3885219b6810b007914f3a7950a8d1b469d598a5`, 5,680,522,464 bytes; SHA-256 `03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8`. Expected hash came from publisher LFS metadata over HTTPS and was checked before use.
- Backend: [llama.cpp b12110](https://github.com/ggml-org/llama.cpp/releases/tag/b12110). Its source includes Qwen3.5 architecture support. CPU and Vulkan archives were checked against GitHub release digests. Every runtime/model asset is hashed and held against replacement during inference.
- Text-only inference uses the GGUF's embedded vocabulary and Qwen's published ChatML/non-thinking prefix. No Python ML runtime or separate tokenizer download is needed at runtime. Image/video inference and a vision projector are not included.
- Default: CPU, 8 threads, 8,192 context tokens, maximum 256 output tokens, 300-second process deadline, 12 GiB process-commit limit. At least 10 GiB available physical RAM is required before loading. Initial planning estimate was 7–10 GiB; process working set sampling reached about 7.73 GiB.
- Requests and approved note content retain the existing 4,096 UTF-8 byte bound. An 8K context allocation does not remove that product input limit. Full-window 8K prompt quality/stress testing was not performed.
- Vulkan was tested with 12 offloaded layers. The driver exposed shared-memory capacity beyond the reported 4 GB adapter memory. CPU remains the shipped default because it was faster in these short tests; the Vulkan backend is not included in the installer.

## Cancellation and security

**Stop Generation** is available in the composer throughout inference. Partial text is displayed as unapproved content. The broker polls owner cancellation and the desktop's process lifetime, interrupts asset hashing, terminates the AppContainer job during execution, waits for exit, then discards partial output. The UI remains busy until that command finishes, preventing a new inference from overlapping the cancelled one. Closing the app requests cancellation and waits for cleanup. Unexpected parent termination also cancels inference; the sandbox job retains kill-on-close behavior.

Cancellation never approves or executes a note. A completion that wins a race with a very late stop can only be an unapproved proposal; there is no automatic effect. The separate exact-content owner approval, AppContainer token, explicit handle inheritance, network denial, child-process restriction, and restricted note executor remain in place. Cancellation cannot undo an already approved/completed note operation.

Loading status is indeterminate; output is polled every 250 ms after the backend flushes bytes. This is incremental output, not a persistent model server. Host RAM is live; per-process CPU/GPU utilization is measured in benchmark evidence rather than exposed as live desktop telemetry. Model setup itself is a bounded validation operation and does not currently have a cancel button.

## Measured results on this workstation

Ryzen 9 6900HX, 8 cores / 16 logical processors, nominal 32 GB RAM (about 27.75 GiB visible to Windows), AMD Radeon integrated graphics, driver `32.0.21045.16010`.

| Measurement | CPU, 8 threads | Vulkan, 12 layers |
|---|---:|---:|
| Initial acceptance generation speed | 7.89 tokens/s | 6.47 tokens/s |
| Initial acceptance model-process duration | 16.58 s | 18.03 s |
| Initial acceptance command duration, including hashing | 21.59 s | 22.99 s |
| Initial acceptance peak job process commit | 3.91 GiB | 6.81 GiB |
| Later sampled run command duration | 24.55 s | 35.48 s |
| First output observed in sampled run | 12.60 s | 17.15 s |
| Peak sampled process working set | 7.73 GiB | 3.71 GiB |
| Sampled process CPU, normalized across 16 logical CPUs | 46.0% | 28.1% |
| Peak observed single GPU engine | No engine samples | 73.3% |

These are short runs, not p50/p95 performance guarantees or a broad quality evaluation. The later instrumentation runs overlapped ordinary development/build activity. First-output timing has approximately one sample interval of uncertainty. Working set, process commit, and GPU/shared allocations are different measurements; GPU allocations are not a total-system RAM measurement. Raw samples and source metadata are in `evidence/qwen35/`.

## Verification scope

**VERIFIED on this workstation:** model identity/checksum; CPU and partial Vulkan inference under AppContainer; 8K allocation; incremental output; cancellation during validation/loading/generation, repeated cancellation, subsequent successful inference, and parent termination; runtime security/regression fixtures; explicit approval before note effects; persistent recall; installed first launch/local model selection; MSI install, repair, upgrade, uninstall and reinstall with retained records/preferences. Uninstall removed the installed app, shortcut, generated worker copies and isolation evidence; reinstall restored the worker and verified the retained model. The final MSI is approximately 229 MiB, including the offline WebView2 installer.

Cancellation fixture latencies: approximately 0.008 s during validation, 0.013 s during loading, 0.57–0.59 s during generation, and 1.07 s following parent termination. Native installed-app checks confirmed Stop Generation and window-close cancellation leave no additional task and no remaining inference process.

**PARTIALLY VERIFIED:** model quality/performance (short tasks only); model-loading/error UX (checksum and missing-file errors are handled, but not every driver/disk failure); MSI portability (one host); resource admission (threshold enforced, no intentional workstation-wide OOM); isolation (bounded negative fixtures, not independent certification).

**UNVERIFIED:** installation on a clean Windows VM without WebView2; first-time execution of the bundled WebView2 installer on such a VM; publisher signing/SmartScreen reputation; exhaustive upgrade rollback under power loss; Windows ARM64; full-context stress, long-running endurance, and GPU driver combinations other than this host.

## Build and reproduce

Use the pinned Rust toolchain and cached dependencies. `cargo build --release --locked --offline` builds the broker/worker. `cargo build --release --manifest-path desktop/Cargo.toml --locked --offline` builds the desktop. `python installer/build.py 0.2.2` builds the MSI with WiX 3.14.1 portable tools in `.bootstrap/wix`. WiX validation's ICE91 warnings describe the intentionally per-user-only package; no ICE errors are suppressed.

Focused checks: `node tests/desktop_ui.mjs`, root and desktop `cargo test --locked --offline`, `python tests/checkpoints.py`, `python tests/cancellation.py`, `python tests/qwen35_end_to_end.py`, and `tests/profile-inference.ps1 cpu|vulkan`. The profile script samples live process/GPU counters. Installer test scripts operate on this project's installed Astra package and synthetic data; close Astra before running them.

After a broker rebuild, run `runtime.ps1 init`, `runtime.ps1 check-isolation`, and `runtime.ps1 configure-model evidence/qwen35/manifest-cpu.json`. Reverification fails closed. Installed builds do this automatically on first startup after launch.
