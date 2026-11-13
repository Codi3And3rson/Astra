# Preview 3 accessibility and installer payload review

Date: 2026-11-12. Overall PARTIAL; not an MVP declaration.

Latest executable: `.checkpoints/usability-v3/desktop/astra-usability-preview-v3-accessibility.exe`. Earlier preview executables are retained. The new executable was rebuilt from the corrected staged sources; it was not installed or launched as an installed application.

## Fixes

- Added a keyboard skip link, workspace navigation name, named dialogs and main-content focus after navigation.
- Raised secondary-text contrast, removed the low-opacity page entrance, and styled terminal buttons with readable foreground/background colors.
- Added explicit labels to advanced workflow JSON, visible textarea/summary focus, narrow-layout reflow and OS reduced-motion support.
- Fixed the staged desktop's installed-layout data path: it now uses `%LOCALAPPDATA%/Astra Usability Preview 3`, never the production Astra folder. A Rust regression test checks this separation.
- Created a staged-only MSI builder with a separate product/upgrade/component namespace, install folder, Start-menu name, registry keys and cleanup paths. The original installer builder is unchanged.

## Evidence matrix

| Check | Status | Evidence and limits |
|---|---|---|
| Automated accessibility | VERIFIED | 55 checks; headless Edge and axe-core 4.11.0 against staged frontend, with mocked read-only IPC. Covers chooser, all registered operation forms with advanced sections expanded, remaining workspaces, dialog, three themes, 200% text, reduced motion, and 720/360 px reflow. No unauthorized test mutations or page errors. |
| Keyboard skip link and Escape dismissal | VERIFIED | Browser-level interaction, not native assistive-technology certification. |
| Full screen-reader / manual contrast acceptance | PARTIAL | Native screen-reader test NOT TESTED. Axe retains manual color-contrast review items; zero automated violations is not full WCAG conformance. |
| Desktop unit and UI regressions | VERIFIED | Four Rust tests and all three existing frontend regression suites pass. |
| Locked release build | VERIFIED | accessibility-build.log; exact executable hash in summary. |
| MSI build | VERIFIED | Separate preview MSI; ICE91 warnings retained because package targets a single user's profile. No per-machine installation claim. |
| Extracted installer payload | VERIFIED | Administrative extraction only, exit 0. All 49 files match staging; backend catalog hashes verified; WebView2 payload included; no ledger or model weights packaged. |
| Packaged broker behavior | VERIFIED | Actual AppContainer terminal stdout/exit, all eight capabilities, isolated note/receipt preservation across profile cleanup and reinitialization. Final isolated profile cleanup succeeded. |
| Install, upgrade, repair, uninstall and missing-WebView2 setup | BLOCKED | Requires a disposable Windows target. No product installation was performed. Packaged desktop launch NOT TESTED. |
| Active installation preservation | VERIFIED, scoped | All 56 fingerprinted installed-payload/original-frontend files unchanged. Active ledger, models and settings were not targeted. |

Evidence: `evidence/usability-v3-accessibility-payload-summary.json`, `evidence/usability-v3-accessibility.json`, `evidence/usability-v3-payload.json`, and `evidence/usability-v3-payload-transcript.json`. Earlier failed accessibility output is retained in `evidence/usability-v3-accessibility-initial.json`. The broader audit additionally found and fixed the workflow label failure before the final passing run.

Reproduce with `node tests/usability_v3_accessibility.mjs` and `python tests/usability_v3_payload.py`. Test dependencies are pinned only under `.checkpoints/usability-v3/test-tools`. The payload script performs `/a` administrative extraction and isolated CLI tests; it does not call installer install/repair/uninstall modes. Do not use the production lifecycle harness on this machine.

Remaining acceptance requires a human with a screen reader to inspect names, reading order, focus and announcements through the native app, including owner dialogs and active cancellation; manually resolve contrast review items; and exercise installation/upgrade on a disposable Windows 11 host. Existing physical evidence is unchanged and not expanded by these tests.
