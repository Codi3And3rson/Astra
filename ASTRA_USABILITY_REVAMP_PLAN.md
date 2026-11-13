# Astra usability redesign and delivery plan

Date: 2026-11-09 (America/Toronto)
Status: PLAN ONLY. Manual acceptance walkthrough stopped at the owner's request. No redesign is implemented or accepted by this document. Existing verified results remain valid for their recorded builds; unfinished manual, clean-install, upgrade and low-memory-host gates remain incomplete.

## 1. Outcome and scope

A person with no programming experience should be able to identify what Astra can do, start a task, understand what they are approving, stop it, and find its result without assistance. Design for varied reading ability, technical familiarity, vision, attention and confidence. Do not promise that every person can operate every advanced capability without support.

Preserve all eight working capabilities, AppContainer restrictions, AEGIS enforcement, explicit exact approvals, protected credentials, cancellation, recovery, revocation and immutable operation history. Improve the interface rather than removing security steps. Work in a separately staged candidate; never replace the active installation, ledger, models, settings or Windows trust store during this redesign.

## 2. Evidence from the current walkthrough

Observed in the user's screenshots and isolated ledger:
- A scrollable dialog mixes task creation, pending work and old execution history.
- Repeated headings such as terminal / proposed do not explain the purpose of each task.
- Users must distinguish long IDs, including manual-final and tool timestamps.
- A newer terminal proposal was selected instead of the checklist task; it also lacked a closing command quote.
- The older fixture receipt was repeatedly shown instead of the new task's result.
- The note intended for revocation was instead approved and executed. This was not evidence of a broker approval bypass; the interface did not make the intended action easy enough to distinguish.
- The actual manual terminal task eventually passed, but only after repeated screenshot-based guidance.
- The user stopped because navigation and meaning were unclear. That is a usability failure even though several broker checks passed.

Source inspection supports these findings: desktop/frontend/app.js uses capability dialogs and technical history; capability_forms.js exposes IDs, JSON, SHA fields, Unix times and decimal Bluetooth addresses; desktop/src/main.rs presents generic native approval text containing the raw request. This is a first focused audit, not a claim that every screen has been inspected.

## 3. Product rules

1. One clear main action per screen; keep secondary actions visually distinct.
2. State what the user wants to accomplish before naming the tool.
3. Never require a user to remember a task ID, hash, UUID or previous screen position.
4. Keep the selected task visible from creation through review, running and result.
5. Say what will happen, where, and what can change before asking permission.
6. Use plain text labels as well as color/icons. No essential hover-only information.
7. Show progress and results persistently, not only in temporary notifications.
8. Put technical details behind a clearly named Details section, but never hide material consequences or exact terminal commands at approval.
9. State uncertainty honestly. Stopping a request does not prove a remote operation did not happen.
10. Do not turn simplification into blanket approvals, automatic retries of uncertain writes, or unrestricted terminal/device access.

## 4. Navigation and home

Proposed main navigation:
- Home: start a task and see anything needing attention.
- My tasks: active work, waiting-for-review work, and searchable past results.
- Saved notes: saved content and recall/search.
- Connections: folders/projects, devices and online/local services, grouped by friendly names.
- Settings: model setup, appearance, accessibility and advanced diagnostics.

Keep terminal and advanced operations reachable through a clearly labeled Advanced tools entry. The eight underlying capabilities remain available through the task catalogue and relevant connections, not eight competing technical abstractions on the first screen.

Home presents a small set of purpose-based choices: Save a note, Research a topic, Work with a project, Check a device, Schedule a task, and More tasks. Show a descriptive sentence and a working example under each. A request box is an additional route, not the only route: users must still be able to use forms when the model is unavailable.

Separate availability from release/testing status. Use Ready, Needs setup, Unavailable, and Needs attention as live user statuses derived from actual configuration. An adapter being implemented must not imply that a device is connected. Release acceptance belongs in diagnostics/release reporting, not an unexplained Partial badge on every tool.

## 5. Shared task page

Each task gets a dedicated route and stable selection keyed by immutable task ID. Friendly titles are display metadata, never authorization identifiers. Example titles: Print a test message; Save shopping list; Read Xbox controller battery; Check Raspberry Pi status. Duplicate titles get date/time and destination context, not reliance on IDs.

Page structure:
- Task title and destination.
- Plain-language status.
- One main action appropriate to the current state.
- What will happen / current progress / result, depending on state.
- Collapsible details: exact request, task ID, digest, executor, raw receipt and timestamps.
- Back to My tasks preserves filter and scroll position.

State presentation:
| Broker meaning | User wording | Safe action |
|---|---|---|
| Draft, not submitted | Draft | Review task |
| Proposed | Waiting for your permission | Review and run; Don't run |
| Approved, not started | Ready to run | Accurate run/revoke actions only if supported |
| Started | Running | Stop this task |
| Cancellation requested | Stopping | Keep result visible; no duplicate stop/run |
| Completed | Finished | View result; start a new task separately |
| Failed | Couldn't finish | Explain cause and next safe action |
| Revoked | Permission withdrawn | Show record; any fresh approval must be explicit |
| Outcome unknown | Stopped — outcome not confirmed | Inspect result/state; never auto-retry |
| Approval expired | Permission expired | Review exact request again |

Do not silently treat every cancelled operation as failed, or every revoked operation as deleted. UI labels must reflect actual broker semantics. If a task can currently be explicitly reapproved, do not promise permanent dismissal without implementing and testing that separate behavior.

## 6. Approval and revocation

Build action-specific review summaries from the canonical validated proposal. The model cannot provide a trusted approval description independently of the actual request. If parsing fails or an operation is unknown, fail closed or require a fully visible technical review; do not show a guessed friendly summary.

Before approval show: action, target, exact changes or data to be sent, relevant limits, and whether anything leaves this PC. A terminal review always includes the full command, shell, working folder and timeout. A project edit shows the actual diff and expected source version. A service write shows method, origin, path and body changes. Secrets stay redacted while credential identity is indicated safely.

Keep explicit owner confirmation and digest matching. Replace generic request wording with consistent action-specific language. For the first implementation, preserve the existing native Yes/No confirmation boundary and default No; improve its wording without changing its semantics. If native action-specific buttons are later added, separately test that cancellation, dismissal and close cannot authorize execution.

Distinguish:
- Don't run: withdraw permission for a pending task; it has not executed.
- Stop this task: request cancellation of running work; wait for its actual result.
- Disconnect: remove future access to a connection, while preserving history.
- Delete history: not an available substitute for revocation.

After choosing No: display Not run. Nothing was executed, only when ledger evidence supports that statement. Return to the same task rather than another list entry. Revocation confirmation must identify one exact task and show the resulting state. Do not place a generic Yes button near a similarly styled revoke control without context.

## 7. Terminal experience: implement first

Default landing page: describe what commands do; offer a small reviewed catalogue of harmless tasks supported by the current sandbox. Never suggest commands requiring privileges or capabilities the sandbox does not provide. Provide an Advanced command editor for knowledgeable users.

Use an editable command field with examples, a shell selector, a folder picker or validated folder field, and a plain timeout control. Show quoting/syntax warnings before proposal creation when reliable; do not execute commands just to validate them. Warnings are not a complete shell-security analysis. Correct path handling/escaping with regression coverage rather than changing approval semantics.

After creating a proposal, open that exact task immediately. Do not drop users into history. The running page keeps the task name, elapsed time, timeout and Stop this task button visible. Show bounded progress without inventing a percentage. Stop must remain operable during a blocking broker call, and focus must not jump elsewhere after refresh.

On success show a compact result such as Finished, the output ASTRA-MANUAL-OK, and Completed in 0.26 seconds. Put exit codes and raw receipts in Details, except when useful to explain an error. On failure show what happened and a safe next action. Do not silently rerun or modify the command.

Acceptance demonstration is an in-app guided checklist in the isolated regression build: open a named task directly, decline once, approve once, inspect its actual result, then open a separately named cancellation task. Test fixtures are visibly marked TEST DATA and separated from normal recent work; underlying history is preserved.

## 8. All eight capability journeys

| Capability | Default user journey | Required simplification |
|---|---|---|
| Notes | Write -> review save -> saved note | Immediate content preview and Open saved note; raw output paths only in details |
| Restricted terminal | Choose task/edit command -> exact review -> run/stop -> output | Dedicated task page, stable selection, no history hunting |
| Project intelligence | Choose folder -> search/read -> review changes -> apply/check | Folder/file pickers, real diff, automatic capture of expected hash; conflict prompts instead of manual hash entry |
| Durable routines | Choose task -> date/time/repeat -> review permissions -> schedule | Local-time picker with timezone, plain recurrence, next-run preview, pause/resume and clear Astra-must-be-open limitation |
| Research | Enter question -> select permitted sources -> retrieve -> sourced answer | Source links and retrieval status; distinguish retrieved facts from generated synthesis; no hidden browsing authority |
| Local services | Add named service -> review allowed actions -> connect -> choose action | Guided URL/permission setup; raw methods/paths still exact; custom CA restrictions remain explicit |
| Device network | Choose authorized device -> connect -> view supported actions -> read/approved command | Friendly names, readable addresses, capabilities discovered honestly; no default simulator or undocumented writes |
| External integrations | Choose supported provider -> secure credentials -> scoped action -> result | Secure credential entry, clear scopes, Disconnect, helpful unsupported-provider message; no invented OAuth support |

For connections, use a selection list of registered items rather than making users type an ID. Advanced custom APIs and GATT UUIDs remain available where unavoidable, but explain that setup requires device documentation. Do not imply every device or API is automatically supported. Keep simulated devices in a separate developer/test area with conspicuous labels.

## 9. Errors, accessibility and recovery

Persistent error panels contain: what failed, whether an action may have occurred, what remains unchanged when known, and one safe next step. Technical error text remains copyable in Details. Do not infer radio causes from generic Windows error strings.

Use readable typography, generous spacing, strong focus indicators, descriptive labels, keyboard navigation and screen-reader status announcements. Respect text scaling and reduced-motion preferences. Avoid reliance on color, long all-caps paragraphs, dense nested cards and scrolling native approvals that hide the actual action.

Check the existing minimum window at 1040x720 and 120% scaling, plus higher text scaling such as 200%. Primary actions, warnings and Stop must remain reachable without clipped content. Do not announce continuous timer updates through a screen reader.

After restart show unfinished work and recorded results accurately. A lost connection must not erase the selected task or pending draft. Refresh merges status by task ID; it never rebinds a visible action to whichever item is newest. Stale approval state requires a new review. A crash or uncertain result cannot create an automatic write retry.

## 10. Implementation sequence and deliverables

Phase 0 — Preserve evidence and define scope
- Snapshot/hash the staged candidate and the prior acceptance reports.
- Record the owner's usability stop as an incomplete manual gate, not a pass.
- Create an isolated redesign checkout/build/profile with synthetic data and explicit TEST BUILD labeling.
- Audit current action dispatch, task selection, focus, status rendering and native approval mapping. Capture the exact current flows before changing them.
Exit: verified baseline, safe test environment and a bounded issue list.

Phase 1 — Repair the shared task flow and terminal
- Extract task selectors/actions and a presentation layer from the monolithic app.js.
- Implement stable task routing, readable names, selected-task result page and visible running/stop state.
- Replace JSON-first terminal cards with exact readable review and outcome panels.
- Fix decline/revoke feedback and distinguish new work from history.
- Add the isolated guided acceptance route.
Exit: the owner completes terminal No, Yes, Stop and Don't run tasks without locating IDs or relying on chat screenshots.

Phase 2 — Simplify home, navigation and forms
- Deliver the purpose-based home, My tasks filters and Saved notes.
- Convert common ID fields to pickers, Unix time to scheduling controls, and project edits to diffs.
- Preserve advanced controls through a secondary disclosure rather than removing capabilities.
Exit: all eight capabilities have a complete discoverable entry/review/result flow.

Phase 3 — Connections, permissions and trustworthy feedback
- Implement friendly connection cards, secure setup guidance and explicit disconnect semantics.
- Add canonical action summaries to native confirmations; check long arguments and malformed requests.
- Audit every status and error for supported wording and honest uncertainty.
Exit: no permission is hidden behind a friendly label or accidentally broadened.

Phase 4 — Accessibility and usability validation
- Keyboard/screen-reader/focus/zoom checks and low-familiarity task sessions.
- Record where people hesitate or select the wrong operation; fix those points before cosmetic polish.
- Retest the original owner walkthrough without assistant navigation.
Exit: documented usability criteria below pass; remaining failures stay open.

Phase 5 — Security, capability and release validation
- Run existing capability/security/recovery suites against the changed staged build.
- Add targeted UI-to-broker contract and selection-race regressions.
- Recheck native UI, extracted installer payload and all changed adapters. Reuse old physical evidence only for unchanged scope/build components and label that explicitly; rerun physical integration where changes affect it.
- Perform clean-install, upgrade, preservation and low-memory-host tests only on an authorized disposable Windows target.
Exit: evidence-based updated matrix. No deployment or MVP declaration before all required gates pass.

Do not rewrite every screen at once. Deliver Phase 1 as the first reviewable vertical slice, validate it with the owner, then apply the shared components to the remaining capabilities. A new visual theme alone is not an acceptable Phase 1 result.

## 11. Technical change map

- desktop/frontend/app.js: split routing, task display and action dispatch into small modules while retaining existing invoke contracts until intentionally changed.
- desktop/frontend/capability_forms.js: typed form metadata, friendly selectors, input validation and operation-specific review summaries.
- desktop/frontend/store.js: preserve selected task and draft safely; frontend preference migrations must not alter active user data during staging.
- desktop/frontend/components.js and styles.css: shared task cards, action bars, status panels, focus and responsive layouts.
- desktop/src/main.rs: action-specific native review derived from broker proposal; retain immutable digest checks, native owner choice, busy-state enforcement and cancellation.
- Broker changes only if required by a separately specified UX contract. Never make the frontend the permission authority. Presentation metadata must not rewrite signed/approved task content or receipts.
- New tests target behavioral outcomes, not brittle pixel snapshots or functions mirroring implementation.

## 12. Verification and release criteria

Functional/security regression cases:
- Two similarly named tasks cannot cross-wire approval, cancellation, revocation or result display.
- Refresh/reordering while a confirmation is open cannot change its target or digest.
- Declining/dismissing a confirmation creates no execution; approve executes only the reviewed operation once.
- Repeated clicks cannot dispatch duplicate writes. Editing makes a new proposal with a new review.
- Stop remains available during execution; receipt distinguishes cancelled, timed out, completed and unknown outcome.
- Revocation disables the intended future action without deleting audit history.
- All eight capabilities remain available and enforce their original permissions.
- Credentials never appear in raw details, screenshots/log exports or ordinary app state.
- Long/malformed content cannot obscure native confirmation meaning or execute HTML/script.
- Restart preserves notes, settings, history, selected work and honest uncertain states; no implicit replay.

Proposed usability acceptance targets, not current results:
- Owner completes the original four core operations without being told an internal ID: note save, terminal result, active stop, pending-task withdrawal.
- In a small formative test with at least five people unfamiliar with Astra, at least four complete each core journey without navigation help; record every failure. This sample is feedback, not a universal accessibility claim.
- No participant executes the wrong task or mistakes an old result for a new one. Any occurrence blocks acceptance of that flow until corrected and retested.
- People can state the task's target and effect before approving it; core review content is not technical JSON.
- First task can be found within 30 seconds and its result within 10 seconds after completion, excluding actual processing/setup time. Record observed times rather than assuming success.
- Keyboard-only operation and scaled layouts support the entire core journey, including stop and revoke.
- Help is available inline; task completion does not require chat guidance.

Evidence per run: candidate/build hashes, synthetic profile root, task IDs internally, operator observations, step timings, before/after states, screenshots when useful, durable receipts, cancellation behavior and failures. Mark VERIFIED, PARTIAL, BLOCKED or NOT TESTED separately for usability, security and environment coverage.

## 13. Remaining constraints and decisions

Current physical LAN and one-controller BLE evidence remain recorded passes for their tested scope. Native cancellation, fresh revocation and restart/recall remain incomplete. A disposable Windows 11 target is still required for installation/upgrade and constrained-host testing. Do not use the working installation as a substitute.

The owner's reference to 85 usage left is not a measurable engineering budget: its unit and remaining tool/model allowance are unknown. Do not invent a conversion into hours, tokens or guaranteed completion. Prioritize the verified vertical slices above and provide progress/evidence at each boundary. This plan does not start implementation or a background goal.

First implementation deliverable: a staged terminal/task-flow redesign with one clear current task, understandable review, immediate result, visible Stop, safe Don't run, and no loss of audit/security behavior. Review that concrete build before expanding the new design across all eight capabilities.
