# Astra desktop — current release

Use the [0.2.2 installer and release guide](ASTRA_RELEASE.md) for the packaged desktop, first-launch local model setup, streaming, and Stop Generation. The remainder records the original 0.1 desktop baseline. Its no-cancellation and four/six-command descriptions are historical.

# Adaptive desktop

## Launch on this workstation

From `C:\Users\Andersons\Documents\ChatGPT\1` in PowerShell:

```powershell
.\launch-desktop.ps1
```

Or open `desktop\target\release\adaptive-desktop.exe` directly. The launcher checks that the desktop, broker, and runtime database exist. It does not initialize or reset data. Close the window to exit. No service, startup entry, or recurring job is installed.

The desktop requires Windows with Microsoft Edge WebView2 Runtime (present on this workstation). Keep the executable in this project tree: it locates `.runtime` and the release broker from there. This is a local release build, not an installer or a portable distribution. Opening `desktop/frontend/index.html` in a browser does not connect to the broker.

## Use

1. In Command Center, enter a short drafting request or choose a prompt card. Ctrl+Enter submits it to the configured local model.
2. The response is an unapproved proposal. Review its exact content, destination, and digest.
3. Continue to the separate Windows owner-confirmation dialog only when you intend to create that note. It defaults to No. Yes grants this exact proposal 300 seconds and calls the existing broker to execute it.
4. Inspect task details for the receipt. Completed notes appear in Memory & Knowledge; provenance describes an observed write, not factual correctness.

Use **Write note** to compose without running the model, or **Edit as new draft** to revise any existing note. **Save proposal** stores a new, unapproved task; it does not create the output file. The original task, receipt, and approval remain unchanged. Review and approve the new draft separately. Notes are limited to 4,096 UTF-8 bytes. A failed save preserves the editor text for retry; closing an unsaved editor discards that edit.

In Memory & Knowledge, enter text and press **Search** or Enter. Search runs against all saved note content and returns the latest 20 matches. An empty search returns the latest 20 notes. This is substring search using the existing runtime, not semantic search.

Requests, including attached `.txt` or `.md` content, are limited to 4,096 UTF-8 bytes. Draft prompts and appearance preferences are stored locally in the WebView profile; task records and audit events live in `.runtime/state.sqlite`. There is no streaming response or active inference cancellation; an in-flight model call has the existing 60-second deadline.

Ctrl+1–7 switches workspaces, Ctrl+K opens navigation, and Escape closes a web dialog. Workspace/send shortcuts are disabled while a web dialog is open. Planned capabilities and collaboration previews do not execute tools. Monitor CPU/GPU metrics are explicitly unavailable; host memory is measured and the acceptance benchmark is historical.

## Build and check

Close Adaptive before rebuilding its executable:

```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build --release --manifest-path desktop\Cargo.toml --locked --offline
node tests\desktop_ui.mjs
.\launch-desktop.ps1
```

Offline builds require the already populated Cargo cache. For a new workstation, first follow the root README's broker/model setup and verification instructions, then build the desktop with `--locked` (omit `--offline` if dependencies must be fetched). The model manifest uses workstation-specific absolute paths.

A desktop-only rebuild does not require changing the worker or reinitializing the runtime. If the broker/worker changes, follow the root README's isolation re-verification procedure. An unavailable runtime is shown as unavailable; there is no unrestricted fallback.

## Boundary retained

The desktop runs in the trusted owner session. Its six bridge commands are snapshot, infer, propose, search-memory, approve-and-run, and revoke. Propose creates an owner-input task without an approval; search-memory calls the existing recall command. There are no shell/filesystem/network plugins, no remote-content permission, and no new executor capability. The existing broker still validates and enforces grants; proposal content is rendered as escaped text. The native confirmation defaults to No and binds the displayed digest. AppContainer identities, ACLs, network denial, child-process restrictions, and job limits are unchanged.

The security banner reports a match with recorded binary-hash evidence; it is not a live OS isolation audit. This desktop does not provide independent authentication against a compromised owner account.

## Screenshots and verification

See [focused check report](evidence/desktop/UI_CHECKS.md). Screenshots show the native release app with real local runtime records:

- [Command Center](evidence/desktop/01-command.jpg)
- [AEGIS Security](evidence/desktop/02-security.jpg)
- [Agent Workspace](evidence/desktop/03-agents.jpg)
- [Tools & Capabilities](evidence/desktop/04-tools.jpg)
- [Memory & Knowledge](evidence/desktop/05-memory.jpg)
- [System Monitor](evidence/desktop/06-monitor.jpg)
- [Settings](evidence/desktop/07-settings.jpg)

If AppContainer launch reports file-not-found while the pinned files are present, the profile setup may be missing. On this workstation the documented `init`, `check-isolation`, and `configure-model evidence/model-manifest.json` sequence restored it. Re-run verification; never bypass isolation to make inference work.
