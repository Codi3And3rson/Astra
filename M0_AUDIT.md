# Read-only inventory and feasibility audit

Date: 2026-11-07. Scope: this Windows workstation and the three supplied reference documents. System inspection was read-only; only project documentation was created or refined. No installation, benchmark, build, model download, device scan, service start, enrollment or security change was performed.

## Decision before further spending

**GO for a bounded Windows local-runtime MVP after installing the missing Rust toolchain. CONDITIONAL GO for the larger Windows/Linux capability-network product. No evidence supports promising a fully verified universal system, or a dedicated custom OS, as a single build.**

The machine is a credible development host with adequate storage and memory for the control plane and small-model experiments. This is a capacity-based engineering judgment, not a measured inference or compile result. The first major uncertainty is enforceable Windows worker isolation; the second is useful model quality/latency within a shared-memory budget. Resolve these with small targeted experiments before investing in a full UI, multi-device deployment or autonomous updating.

“Full build” has three different meanings:

| Meaning | Finding |
|---|---|
| Compile a local Rust runtime and later a Windows UI | Feasible in principle; Rust is missing from checked locations, and no project source/build exists yet |
| Deliver the scoped Windows MVP with persistence, brokered effects and one local model | Reasonable to proceed incrementally; containment and model performance remain gates |
| Deliver every envisioned device, OS, modality, self-improvement feature and production guarantee | Cannot validate from this machine; requires target devices, packaging/signing decisions and substantial staged integration |

No hardware purchase is justified by this audit. No specific credit total, completion date or token budget can be inferred from hardware. Account credit usage was not queried or available in this audit.

## Observed workstation inventory

Values below are live query results, not the reference documents' historical figures. Volatile values are a snapshot.

| Item | Observed result | Interpretation |
|---|---|---|
| OS | Windows 11 Pro, 64-bit, version 10.0.26300, build 26300 | Record exact build for later compatibility tests |
| CPU | Ryzen 9 6900HX; 8 cores / 16 logical processors | Suitable development capacity; no throughput measurement |
| Physical memory modules | Two 16 GiB modules; reported speed 4800 | 32 GiB physically installed |
| OS-visible memory | 27.75 GiB | Use this for admission budgets; system memory summary does not equal installed module capacity |
| Available memory | 18.69 GiB at inspection | Volatile; do not reserve this entire amount for inference |
| GPU | AMD Radeon(TM) Graphics; integrated device confirmed by Vulkan | Shared-memory architecture, not a discrete 4 GiB GPU |
| GPU WMI allocation | 4,293,918,720 bytes | Driver-reported allocation; not additional independent memory |
| Windows display driver | 32.0.21045.16010 | Pin in subsequent benchmark records |
| Vulkan | Loader/instance 1.4.309; device API 1.4.315; driver info 26.10.1 | Runtime enumeration works; SDK/toolchain and inference execution are separate questions |
| Vulkan diagnostic | Layer-manifest registry warning, then successful device enumeration | Preserve warning; no repair or broad driver investigation justified yet |
| Display | 1920 x 1080 reported | Desktop profile supported by inventory; no compact display tested |
| C: volume | 952.8 GiB capacity; 491.9 GiB free | Sufficient for an initial source tree, build outputs and bounded model trial |
| Physical storage | NVMe SSD, 953.9 GiB, health reported Healthy | Not a storage endurance or integrity test |
| Virtualization | Firmware virtualization true; hypervisor present | Potential isolation options, not proof of a configured safe sandbox |
| Current process | Not elevated administrator | Keep initial development unprivileged; privileged configuration is separate |

## Development tools and runtime prerequisites

| Item | Observed result | Consequence |
|---|---|---|
| Rust / Cargo / rustup | Not on PATH; rustc/cargo absent from standard user .cargo/bin; .rustup/toolchains absent | Immediate Rust build blocker; nonstandard installations were not exhaustively searched |
| Visual Studio | Community 2022, 17.14.37301.10; Build Tools 2026, 18.6.11806.211 | Reuse existing installation before considering more downloads |
| MSVC x64 components | Installed according to vswhere; versions 14.44.35207 and 14.51.36231 | cl.exe and link.exe found in both toolsets; not on ordinary shell PATH |
| Windows SDK library directories | 10.0.19041.0, 10.0.22621.0, 10.0.26100.0 | Present; compile/link compatibility not tested |
| CMake / Ninja | Found inside both Visual Studio installations; absent from PATH | Use a selected developer environment or explicit paths; no reinstall needed on current evidence |
| Git | 2.53.0.windows.3 | Available |
| Node | 24.15.0; npm command located | Available for later UI; package compatibility untested |
| Python | 3.14.4 | Available; optional ML dependencies require separate version compatibility checks |
| WebView2 | Application directory includes 157.0.4341.42 | Presence verified; rendering not tested |
| Vulkan SDK | VULKAN_SDK unset; C:/VulkanSDK absent | SDK not established; functioning driver does not supply all source-build dependencies |
| llama-cli / llama-server / Ollama | Not on PATH | Inference backend not established; model storage was not broadly searched |
| Docker / WSL | Commands present; WSL lists only docker-desktop, stopped, WSL2 | No general Linux development distribution demonstrated; Docker was not started |
| Project | Architecture/planning documents only | No application, Cargo manifest, dependency lockfile or tests to compile |

Tauri's Windows prerequisites include C++ build tools, WebView2 and Rust. The first two have presence evidence; Rust does not. An installer/package build is a later gate, separate from a working CLI or desktop executable. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

The upstream llama.cpp Windows Vulkan build instructions require development dependencies such as the Vulkan SDK. Prefer a verified compatible upstream binary for the first inference trial if available; otherwise plan a specific source-build dependency step. Do not install a GPU SDK merely to start the Rust core. [llama.cpp build instructions](https://github.com/ggml-org/llama.cpp/blob/master/docs/build.md).

## Security observations and remaining uncertainty

- Windows Defender, Windows Firewall, Hyper-V Host Compute and WSL services report Running. All three firewall profiles report enabled. Default-action enum values were NotConfigured, so effective inbound/outbound policy was not inferred. Neither service state nor profile state establishes runtime isolation.
- DeviceGuard reports virtualization-based security status 2, with configured/running security-service arrays containing 0. Record those raw results without claiming a particular credential-protection feature is enabled.
- Optional AppModelUnlock and legacy Vulkan registry probes returned no values. The grouped optional probe returned exit code 1. No supported feature is declared absent solely from those empty registry results; Vulkan was checked through its actual enumeration tool instead.
- No worker token, AppContainer, protected IPC, restricted executor, approval channel, broker ACL, release key or security policy implementation exists in this project. Consequently none is verified.
- No credential stores, private document contents, browser profiles, other repositories or network devices were inspected. No endpoint lists or sensitive process command lines were collected.
- Pi identity, RAM, OS, display, availability and authorization remain unknown. Linux ARM64, macOS, Android and iOS execution are untested. Mobile/Apple distribution requires its own platform toolchain and policy assessment.
- Temperature, sustained power, instruction-set suitability for a selected inference binary, microphone/camera permissions, audio latency and model quality remain unmeasured. These are not prerequisites to the first mock-model CLI.

## Low-cost go/no-go sequence

1. **Toolchain readiness:** after authorized setup, use the existing MSVC/SDK and one stable Rust toolchain. Run one minimal compile/link smoke check. If it fails, diagnose that failure; do not install multiple alternative stacks speculatively.
2. **Core plus isolation spike:** implement a small durable CLI and a separate broker/executor fixture. Check direct file/network/process bypass, forged authorization, cancellation and broker outage. If the chosen boundary fails, stop adding effectful features and decide whether to repair, use stronger isolation or reduce capability.
3. **One model trial:** choose one licensed small quantized model, short context and one inference backend. Confirm end-to-end task usefulness and memory use. Compare CPU with Vulkan only after basic inference works. Do not sweep many models or quantizations initially.
4. **Scope decision:** continue toward the Windows MVP if the core recovers, the boundary holds for the required fixture suite and the model meets a predeclared quality/latency floor. Otherwise revise the specific bottleneck before funding UI/federation work.

An initial planning envelope is one resident model, 4K context and up to 8 GiB for the entire inference worker, with approximately 1 GiB reserved as a target for core/CLI. These are proposed caps, not measured requirements or guarantees. Recheck free RAM at launch, reserve capacity for existing applications and refuse admission when the budget cannot fit. Start with a roughly 3–4B quantized candidate only after artifact/backend/license checks; defer 9B and simultaneous speech/vision trials.

Testing economy: run targeted checks after relevant changes, then one milestone integration pass. Do not repeat passing checks without a change, failure or unresolved concern. Security and crash-recovery gates remain necessary; broad fuzzing, long endurance runs, exhaustive model rankings and additional platforms wait until their features exist. Record a checkpoint after each increment so subsequent work can start from evidence rather than repeated audits. No autonomous retry loop or multi-agent expansion is needed for the first build.

## Reproducible inspection methods

The bounded inventory used Get-CimInstance for Win32_OperatingSystem, Win32_Processor, Win32_ComputerSystem, Win32_PhysicalMemory, Win32_VideoController, Win32_LogicalDisk, Win32_Service and Win32_DeviceGuard; Get-PhysicalDisk; Get-NetFirewallProfile; current-token administrator-role check; Get-Command; targeted Test-Path/Get-ChildItem; vswhere component/file queries; vulkaninfo --summary; git/node/python version commands; and wsl --list --verbose. These commands did not launch a build or guest distribution. Live output was reviewed in this chat; this report retains selected non-secret fields rather than complete machine dumps.

Reference file SHA-256 hashes at audit:

| File | SHA-256 |
|---|---|
| BUILD.md | 4A7A0BD9D099DD97818B598D49E5E035B2B79D3CB6886C3FF9D07AC17F1F497C |
| CONCEPT_RESEARCH_BRIEF.md | 72513B5486B1EE01BB571DF45E1E0B0FA3CA6AF66A4CA4B789FD742706D7DE4F |
| SECURITY.md | D9AD3FD50B04AD310423A4397025305917A02AA5F3132FAA96BFEBF3CC40D468 |

This completes the bounded workstation inventory and feasibility review requested in chat. It does not declare the broader BUILD.md M0 gate complete: device inventory, production owner authentication, signing custody, pinned dependency/license review and enforceable controls remain open.

Final verification: all four project documents passed a direct whitespace/conflict-marker check. A final attempt to re-hash the three Desktop source files failed because their original paths were no longer found. The hashes above describe the successful initial inventory only; end-of-audit source identity could not be reverified. This task did not move, delete or edit those source files. No wider filesystem search was performed.
