# Astra usability preview 3

Status: PARTIAL. This is an isolated development preview, not an accepted release or installer. Launch `.checkpoints/usability-v3/desktop/astra-usability-preview-v3.exe`. Title: Astra Usability Preview 3 - isolated test build. It uses its own runtime and `local.astra.usability.v3` profile. The active installation was not modified.

The preview adds line-by-line before/after file comparisons, a mixed-action workflow builder, permitted HTTP request choices, readable-characteristic setup from device inspection, clearer nonterminal native review text and Windows DPAPI-encrypted draft persistence. Task approval, scope/digest checks, AppContainer execution, revocation and audit history continue through the unchanged broker. A comparison is unavailable when the corresponding approved source read is absent; it is not invented. The comparison is indexed by line, not a full diff editor. Workflow targets still require registered names.

Testing found and fixed stale write/simulator flags surviving read-only device setup, and a pending draft-save race with clearing drafts. Regression tests now cover both. Clearing drafts waits for in-flight persistence and cancels its pending debounce; it does not delete task history.

## Verified evidence

| Check | Result | Evidence |
|---|---|---|
| Locked staged release build | VERIFIED | evidence/usability-v3-build.log |
| Task flow and all capability controller/form regressions | VERIFIED, mocked IPC scope | evidence/usability-v3-ui-tests.log; evidence/usability-v3-guided-tests.log |
| File comparison, mixed workflow, escaped content and credential-field exclusion | VERIFIED, scripted scope | evidence/usability-v3-finish-tests.log |
| Desktop unit tests, DPAPI storage/corruption rejection | VERIFIED, 3 tests | evidence/usability-v3-desktop-unit.log |
| Process crash recovery, no uncertain write retry, hash-bound repair, no duplicate routine dispatch | VERIFIED, separate debug broker | evidence/usability-v3-recovery.log |
| Native scheduling draft after orderly process restart | VERIFIED | evidence/usability-v3-native-restart.json |
| Original frontend and pinned release broker unchanged | VERIFIED by hashes | evidence/usability-v3-summary.json |

Native restart testing entered only UI-RESTORE-CHECK, closed the preview, relaunched its staged executable and observed the same form value. No matching task was submitted; SQLite integrity check passed. The marker is absent from the encrypted database bytes. The harmless draft remains in the preview. Persistence is debounced 250 ms; abrupt close during that interval is not verified. Encryption protects stored drafts, not secrets deliberately typed inside general-purpose text fields.

The prior recovery harness failure against a release build remains recorded in v2. The successful v3 recovery run uses debug-only fault injection; production injection was not enabled. Prior six broker suites remain v2 evidence and are not represented as fresh v3 reruns.

## Incomplete gates

Human end-to-end native acceptance remains PARTIAL, including active cancellation, fresh revocation and task-receipt recall in the redesign. Keyboard, screen-reader and scaling coverage remains NOT TESTED. Redesigned installer/payload validation is NOT TESTED. Clean Windows installation/upgrade is BLOCKED without a disposable target; constrained-host acceptance is NOT TESTED. Existing physical LAN/BLE evidence is retained at its original scope, not rerun or expanded by these UI tests. MVP remains incomplete.


## Accessibility and payload follow-up (2026-11-12)

See `ASTRA_USABILITY_V3_ACCESSIBILITY_PAYLOAD.md`. The latest rebuilt executable is `astra-usability-preview-v3-accessibility.exe` in the same staged desktop directory. Automated browser accessibility and extracted MSI payload checks now pass; these supersede the corresponding earlier NOT TESTED entries only within their documented scope. Full native screen-reader/manual acceptance and installer lifecycle remain incomplete.
