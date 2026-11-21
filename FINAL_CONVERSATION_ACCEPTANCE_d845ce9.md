# Final conversation acceptance — d845ce94dfc5-1795209114765623500

Date: 2026-11-20 (America/Toronto)  
Source commit: `d845ce94dfc5d75028e2db839a8906d678b1d5df`

**Disposition: applicable offline, native, and candidate-specific rollback gates PASS. Conversation feature acceptance criteria met within the tested scope and limitations below. No promotion authorized or performed.** No observed failure remains in the tested conversation paths. This report consolidates retained results; it does not claim that all suites were rerun during consolidation.

Durable storage, ordered retrieval, restart recovery, conversation isolation, and desktop integration passed their applicable tested paths. Candidate-specific backup and rollback now pass as well. No required conversation acceptance gate remains open within this scope. This acceptance does not authorize daily-use promotion or certify unrelated application features.

## Evidence and provenance

All paths below are under `C:\Users\Andersons\AstraLocal` unless fully qualified.

- Exact packaged release: `releases/d845ce94dfc5-1795209114765623500`, with `release.json` and `verification.json`.
- Offline exported source and complete log: `builds/d845ce94dfc5-1795209114765623500/source` and `build-test.log`.
- Offline conversation fixture: the build source's `.checkpoints/conversation-acceptance-1795209351452123800`, including `results.json`, `broker.jsonl`, `frontend-results.json`, screenshots, completion journals, model fixture output, and `wal-snapshot`.
- Native test profile: `acceptance/d845ce94dfc5-1795209114765623500`; private model copies and separate runtime/WebView data, never daily data.
- Native evidence: that profile's `full-native` and `remaining-native` directories. The former contains chooser, model-recall, switching, reopening and restart snapshots; the latter contains cancellation/crash/paging accessibility snapshots, SQL snapshots, baseline and `final-verification.json`.
- Native title fixture: `conversation-verification/stable-titles`.
- Preserved development reports: `STABLE_CONVERSATION_TITLES_VERIFICATION.txt`, `NATIVE_FULL_d845ce9.txt`, and `NATIVE_REMAINING_d845ce9.txt`.

During consolidation, `verify_release()` revalidated the package. The complete offline log SHA256 matched verification.json:
`449691af5f4b6558f5ead5ead649a946add4f86f9d6471e61a83ae82f5e86262`.
Runtime SHA256: `3e064741509f5173d7c5ac7671c59a27e4ca19579734fcf36abd26422b5fe32a`.
Desktop SHA256: `c0c14f377796a65f9b12f1dfd19fd297b3adbe25c3693633c9933850add2e925`.
Worker SHA256: `c38733a8dbdfad4abb23c416c3f392e72480526d804a2d7edd3adae44dc02b12`.

## Offline build, frontend and packaged gates

PASS: locked offline compilation/tests/release builds of both Rust packages. Runtime unit result: 23 passed, 0 failed, 2 ignored; desktop unit result: 10 passed, 0 failed, 1 ignored; worker unit result: 0 tests. Real acquired image-architecture asset tests remain ignored; the ignored local TLS unit fixture has separate endpoint_tls regression coverage.

PASS: all 18 broker regressions listed in verification.json, including conversations, conversation_acceptance, capability_security, capability_recovery and endpoint_tls. PASS: all seven frontend suites, including conversation_ui_verification. PASS: packaged release-pair smoke, actual desktop conversation bridge probe, approval/no-replay and maintenance-lease checks. Security fixtures include real AppContainer isolation; deterministic completion fixtures are synthetic, not language models. Frontend conversation tests use headless Edge and an explicit adapter to the real broker, not native Tauri IPC. Native evidence below supplies that separate coverage.

## Requirement outcomes

| Requirement | Outcome and tested evidence |
| --- | --- |
| 1. Exactly-once accepted requests/responses | PASS within stable turn-ID and durable-commit boundary. Offline successful and concurrent duplicate requests produce one original pair; duplicate IDs cannot overwrite. Immediate cancellation commits one user and status. Verified completed-output crash recovery appends once across repeated reads. This is not a universal distributed-delivery guarantee or durable acknowledgement before broker acceptance. |
| 2. Restart/failure/cancellation/model continuity | PASS. Offline nonzero exit, timeout, parent exit, broker kill and completion-journal recovery retain truthful state. Native real 4B → 9B → 4B, two normal restart cycles, reopening, Stop Generation, and forced broker/desktop termination passed. |
| 3. Order, roles and original content | PASS. Captured actual fixture inference prompt matches stored sequence, conversation, turn, role, content and model; delimiter escaping decodes to originals. Invalid assistant output excluded from context. Whitespace retained, raw transport separately immutable. Native history shows correct roles/order. Bounded retrieval is not complete recall. |
| 4. Conversation isolation | PASS. Broker and frontend select/reopen isolated conversations; AppContainer cannot read/write archive/WAL/SHM. Native OTHER and ZEBRA reopen independently. Explicit cross-conversation retrieval is not implemented or tested. |
| 5. Large archive access | PASS. Offline reverse broker traversal covers 10,001 originals; headless frontend covers 10,002 including committed WAL message, exact order and deduplication. Native 1,002-message fixture traversed latest 500, preceding 500, oldest two; oldest user/assistant visible and earlier-page button removed. |
| 6. Original history protection | PASS within broker/model boundary. Mutation attempts rejected, raw artifacts immutable, hostile generated text inert, originals unchanged. Not protection against owner/admin modification of database or application. |
| 7. Authorization/security | PASS for finite build gates: AppContainer archive denial, capability security/recovery/TLS, proposal-only generation, approval/replay denial, maintenance exclusion and paired bridge. Browsing issues no execution/approval/inference. Not a universal security certification. |
| 8. Backup and rollback | PASS. Candidate offline WAL-aware backup plus isolated a5c93a0 → d845ce9 → a5c93a0 → d845ce9 controller round trip. All message/turn/artifact/conversation/selection rows preserved, including a post-update FULL-synchronous committed WAL transaction and its rollback snapshot. Both packaged readers verified retained history. Git worktree movement only was mocked; real brokers, AppContainer, snapshots, leases and state transitions ran. See candidate-specific evidence below. |
| 9. Desktop history/reopening/duplicates/titles | PASS. Headless regression confirms collapsed proposal details without repeated user/assistant transcript, pagination, reload and reopening. Actual packaged native IPC, model switching, normal restarts, reopening OTHER/ZEBRA, and stable first-user titles pass. Native duplicate-node counting across every state was not separately performed. |
| 10. Honest failed/incomplete outcomes | PASS for accurate labeling. Offline empty/oversized outputs retained as invalid without tasks, failed/cancelled/interrupted/recovered statuses displayed, zero exit has unknown semantic finish. Native cancellation/interruption visibly labeled. Actual token-cap versus natural stop detection remains unavailable; UI explicitly says completeness unverified. |

## Native details and preservation

Actual pinned Huihui 4B and Qwen3.5 9B models were enrolled and validated through native Settings. The 4B request introduced INDIGO-926; after restart/reopening, actual 9B returned INDIGO-926 without the follow-up repeating it. Return to 4B and another restart retained history and model choice. OTHER and ZEBRA titles stayed recognizable despite alphabetically earlier AAAA follow-ups. This finite recall example does not certify model quality generally.

Native cancellation turn `desktop-1795226185418294700` (conversation 3) remained cancelled across restarts: exactly one accepted user, zero assistant messages or proposal, 161 raw partial-output bytes with verified SHA256. Native crash turn `desktop-1795226215740263200` (conversation 4) was interrupted after deliberately killing only the exact candidate inference broker and desktop. Restart reopened the original request as interrupted; no assistant/proposal was fabricated. No partial artifact existed in that crash window. Offline completion-before-SQLite-commit recovery covers a separate controlled window, not a native reproduction of that window.

Final native archive: 1,011 rows = seven pre-existing originals + two accepted test requests + 1,002 synthetic archive messages. All seven pre-existing rows compare identically to baseline; archive content/role/order checked in full through SQL; SQLite integrity_check and all stored raw artifact hashes pass. UI automation truncates large document text, so native evidence demonstrates page boundaries and oldest visibility, not exhaustive DOM counting.

Profiles stayed at context=8192, max_tokens=256, threads=8, gpu_layers=0, memory_mib=12288, deadline_seconds=300, qwen35=true. No memory/context/response limits changed. Model-generated wording “Full native test executed” is untrusted response text, not execution evidence; native tasks remained unapproved. Original source/evidence, installed application, daily runtime and verified worktree were preserved. Existing user edits to CONVERSATION_ACCEPTANCE_REPORT.txt were not replaced. No promotion, rollback of daily use, semantic memory, context expansion, or limit work occurred.

## Candidate-specific rollback verification — 2026-11-20

PASS: fresh isolated home at `C:\Users\Andersons\AstraLocal\conversation-verification\rollback-d845ce9-1795226806653144700/home`. Read-only SQLite backup copied the native acceptance conversation store; fresh task/runtime state was initialized separately. No daily runtime was used. Exact release copies were hash-verified before switching.

The real controller selected a5c93a046e3d-1795206418721330800 → d845ce94dfc5-1795209114765623500 → a5c93a046e3d-1795206418721330800 → d845ce94dfc5-1795209114765623500. Only Git status/checkout/tag commands were mocked. Real packaged init/isolation, controller leases, SQLite snapshots, transition journals and isolated state pointers ran.

After update, a labelled synthetic recovered turn, user/assistant pair and SHA256 raw artifact were committed with synchronous=FULL and WAL auto-checkpoint disabled. The connection remained open through rollback, with 41,232 committed WAL bytes present beforehand. Exact table comparisons verified all original 1,011 messages plus the two new originals (1,013 final), every turn column, raw artifact bytes/hash, conversations and active selection after rollback and forward switch. Rollback snapshot matched the full post-update state, including that committed transaction. Every inspected conversation database passed integrity_check. Both real packaged conversation-history readers returned the selected conversation and post-update messages. No generation, approval or task replay was invoked.

Original native profile compared identically before/after; user-edited CONVERSATION_ACCEPTANCE_REPORT.txt hash and original release manifests/executable hashes were unchanged. Synthetic AppContainer profiles were cleaned up; evidence remains. Existing final report was preserved as `report-before.md` before this update.

Evidence directory: `C:\Users\Andersons\AstraLocal\conversation-verification\rollback-d845ce9-1795226806653144700` contains `result.json`, `original.json`, `post-update.json`, `final.json`, `broker.log`, isolated `home/snapshots/*/transition.log`, SQLite snapshots and the pre-update report. Reproduction harness: `tests/conversation_rollback_d845ce9.py`. This is a finite synthetic controller/SQLite acceptance test; model configuration switching and real models retain the separate native evidence above.

## Remaining limitations (no open required gate in tested scope)

1. Candidate-specific rollback gate is closed for the exact tested pair a5c93a046e3d-1795206418721330800 and d845ce94dfc5-1795209114765623500. Other release pairs and future schemas are not covered. Git checkout/tag operations were mocked to preserve the shared Git database and verified worktree; no real daily release switch was performed or authorized.
2. Sidecar schema compatibility is outside the main task-schema fingerprint; future migration/old-writer compatibility needs explicit review. Older applications preserve files but cannot record newer lifecycle metadata. This is an implementation limitation, not a tested compatibility guarantee.
3. Native crash testing used process termination, not machine power loss. Disk faults, every crash window, indefinite concurrent load and arbitrary archive sizes were not exhaustively tested. Native 1,002 and headless 10,002 message checks are finite functional fixtures, not performance benchmarks.
4. Native screen-reader and unaided human usability acceptance remain unverified. Automated accessibility reports retain incomplete color-contrast/ARIA checks. Native approval-dialog acceptance and unrelated physical device/image features were not recertified by these conversation runs.
5. Semantic finish reasons are unknown. Stable turn IDs enforce idempotency after durable acceptance; no general delivery protocol covers a UI request lost before that commit. Recovery of a verified response without a matching task deliberately creates no task.
6. Existing retrieval is bounded recent-message/keyword retrieval, with no semantic index/summary dependency; it may omit relevant content. Older browser-only prompts are not migrated, image history is separate, and source-report stores its prepared question/evidence request. These are documented capability boundaries.

## Source references

References identify implementation and test locations; the retained outcomes above are the acceptance evidence.

- `src/conversation.rs:70`: earliest-user title query; `:101`: atomic acceptance/original; `:356`: journal recovery; `:416`: interrupted/cancelled state; `:422`: idle recovery.
- `desktop/src/main.rs:72`: conversation IPC/earlier-page bridge; `:98`: cancellation result.
- `desktop/frontend/app.js:28`: earlier-page retrieval; `:36`: role-aware transcript/status and separate proposal display.
- `tests/conversation_acceptance.py`: synthetic broker lifecycle, originals, security, context, recovery, paging and WAL backup assertions.
- `tests/conversation_ui_verification.mjs`: real-broker headless transcript, pagination, deduplication and status assertions.
- `tools/local_workflow.py:103`: SQLite backup API; `:116`: package verification.
- `CONVERSATIONS.md`: durable-acceptance boundary, raw/presentation distinction and documented capability limitations.

Earlier failure reports remain preserved historical records for their named older candidates. Their fixed failures are superseded by this candidate's explicit passes above; their untested scope is not silently converted to a pass.
