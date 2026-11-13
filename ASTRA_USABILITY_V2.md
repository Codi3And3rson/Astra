# Astra usability preview 2

Status: PARTIAL staged redesign, not an accepted release. Run `.checkpoints/usability-v2/desktop/astra-usability-preview-v2-final.exe`; title **Astra Usability Preview 2 - isolated test build**. It has a separate runtime and `local.astra.usability.v2` preference profile. The earlier preview and active installation are preserved.

Implemented across the remaining capabilities: purpose-based task chooser, full-page forms, exact task review/result routing, named connection selection, local date/time scheduling, fixed-repeat labels, simple note workflows, one-source/request-per-line entry, hexadecimal Bluetooth addresses, physical-device defaults, and readable nested request/results. Notes open their exact review; project read results can prepare edits carrying the approved source hash and content. The broker still enforces scope, hash matching, native approvals and credentials. No automatic write/permission grant was introduced.

Tests: `node tests/usability_v2_ui.mjs` and `node tests/usability_v2_guided.mjs` passed. Six staged broker suites passed: projects, routines, workflows, devices, network and research_search. Native inspection found a grouped-routines picker failure; it was fixed, given regression coverage (including paused routines), rebuilt and visually rechecked. `evidence/usability-v2-summary.json` records exact hashes and classifications.

The crash-recovery harness did NOT pass against the release broker: its requested fault injection is deliberately debug-only. Keep `evidence/usability-v2-capability_recovery.log` as the actual unsuccessful test record; it is not a newly verified recovery result. No production failure injection was enabled to make it pass.

Pending work remains: human end-to-end usability, scale/keyboard/screen-reader coverage, full project diff editor, simplified advanced GATT/API setup, non-note workflow builder, restart persistence of drafts, nonterminal native confirmation redesign and installer validation. No new physical hardware pass is claimed from simulator/local tests. Clean install/upgrade remains blocked without a disposable Windows target. Do not deploy over the active installation.

Build: `cargo build --release --locked --manifest-path .checkpoints/usability-v2/desktop/Cargo.toml`. This run reused `desktop/target` only as a compiler cache and copied the finished desktop into the stage. Original frontend source hashes and pinned broker hash were independently verified unchanged.
