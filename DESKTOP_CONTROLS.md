# Desktop controls and ordinary records

Development only; no daily-runtime data, installed application or verified worktree is modified by source edits.

## Storage and retention

`src/desktop_records.rs` owns a versioned `desktop_catalog_v1` document in the existing `meta` table. No ledger schema change is required. Each catalog write and bulk operation is one immediate SQLite transaction. Tombstones contain identifiers only and prevent deleted ordinary records from being reconstructed from protected ledger events. Ordinary task/history operations leave the protected task proposal, state, receipt, events, knowledge and capability enrollment tables untouched. The explicitly confirmed associated-data operation removes only the selected owned note from ordinary knowledge storage; protected execution evidence remains. Security evidence retains the existing indefinite retention policy. Deletion means removal of the ordinary record from current logical storage, not forensic erasure from SQLite media or historical backups.

Task catalog entries explicitly reference protected task IDs. Ordinary task-history entries reference event sequence IDs and task IDs. Imported session entries reference task IDs. Session/search records have independent stable IDs. UI preferences and legacy prompt storage remain in the existing WebView store. Deleting ordinary history does not delete saved prompts or task content; these remain associated task/session data.

## Five distinct operations

- **Remove Task From List:** persistent `removed` visibility, retains files and protected records; restore/undo supported.
- **Delete Task:** confirmed removal of the ordinary desktop task catalog entry; protected execution record and all associated data remain. Identifier tombstone prevents resurrection. This does not delete the protected broker task.
- **Delete Task and Associated Data:** separate per-task preview and explicit confirmation. Newly completed notes receive an ownership manifest binding task ID, request digest, content hash and Windows volume/file identity. Only the exact unchanged, single-link generated note file is eligible, together with its saved-note knowledge row, ordinary task entry and linked ordinary history/prompt. Workflow/routine dependencies, enrolled-project overlap, links, changed files and legacy/untracked outputs are refused. Protected proposals, receipts and AEGIS events remain. Terminal-created files, model logs, project files and pre-manifest legacy note files have no verified exclusive ownership and are ineligible. The combined operation handles one task per explicit preview; ordinary bulk operations handle up to 500 entries.
- **Clear Visible History:** persistent hidden state; restore/undo supported; no task, note, file or process mutation.
- **Permanently Delete Eligible History:** confirmed removal of ordinary catalog history entries. Protected source events, receipts, tasks and saved prompts remain. All selected entries must still exist, otherwise the transaction fails without partial deletion.

Pending unrevoked proposals must first be withdrawn through the existing broker. Started and outcome-unknown tasks cannot be removed, archived or deleted. Stop running terminal tasks using their existing task view; inspect the final outcome before removal. Active history entries can be hidden/deleted because ordinary history has no execution authority.

The note deletion path commits a durable intent before deleting by a checked Windows file handle. A failure after physical deletion leaves the intent and reports failure. On the next broker request, recovery finalizes ordinary database deletion only when the previously confirmed output is already absent; it never automatically retries a filesystem effect. Persistent data-deletion tombstones remove the matching WebView prompt on the next frontend snapshot after interrupted operations. Historical backups and protected proposals can still contain note text.

## Controls

Existing visual shell with File/Edit/View/History/Tools/Help menus and a navigation toolbar. Navigation keeps up to 100 exact in-process workspace/task/capability routes and invalidates forward entries after branching. Refresh re-fetches broker state without executing work. Standard editing uses WebView editing/clipboard permissions. Export downloads the current visible view as text. Exit goes through the existing window-close handler. Fullscreen uses the native window command. Zoom/sidebar preferences persist in the existing preference store.

Task and history screens offer search, sorting, type/status filters, date intervals (last hour, local today, seven/thirty days, all time, custom local date/time), checked-entry bulk operations, and completed-task selection. Select filtered entries, then choose the separately labeled operation; clearing is limited to the selected entries (500 per batch). Visibility undo lasts for the current desktop process; archived/removed/hidden states survive restart. Session history imports up to the latest 500 existing locally stored model sessions; New session records and saved-note searches are recorded going forward. There is no historical search log to recover before this change.

## Validation

New broker unit tests cover task removal/archive/restore, ordinary deletion and no resurrection, active/uncertain protections, bulk atomicity, verified output deletion, ownership/dependency refusal, interrupted-deletion recovery, history independence, forced SQLite write failure, receipt/audit preservation, and disk reopen persistence. `tests/desktop_controls.mjs` covers date intervals, filters, shortcut dispatch, exact-route back/forward, branch invalidation, refresh and desktop command dispatch. Existing controller and accessibility tests remain build gates. The offline pipeline includes the new frontend suite.

Native Windows visual/clipboard/fullscreen/exit acceptance and real-model inference require a synthetic candidate walkthrough; automated mock/headless evidence must not be represented as manual or real-model verification. The installed/daily application is not promoted by a build.
