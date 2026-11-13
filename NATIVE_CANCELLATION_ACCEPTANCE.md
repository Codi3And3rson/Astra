# Native terminal cancellation acceptance

VERIFIED on 2026-11-12 for one real, owner-approved task in the staged usability-v3 desktop. No product code change was necessary.

Task: `native-cancel-1794539018554826700`

Desktop SHA-256: `8974748b2060772c1ab39e077ddf780fa2988d41ee28a6a6f09e006ff28f4ead`

Broker SHA-256: `1a1b6c942d9daaea4ac747b809539f815440e00a08bac49343b8d9b22054884c`

The unapproved test proposal was prepared ahead of time. The owner used the actual native Review and run / Windows Yes approval, then Stop this task. No CLI approve, run or cancel was used. The command was a no-output cmd built-in loop in C:\Windows\System32, with a 60-second deadline. AppContainer and existing approval controls were preserved.

The restricted cmd.exe PID 2772 (parent broker PID 19584) was observed alive and subsequently absent. The observer measured 59.776 ms from observing the cancellation marker to observing process absence (approximately 50 ms polling; this is not click-to-exit timing). The task ran for 2585 ms total, well below its 60-second timeout. The observer ended with no tracked execution processes remaining.

Receipt: state cancelled; executor windows-appcontainer; cancelled=true; timed_out=false; automatic_retry=false; exit=1223; stdout/stderr empty; request digest matches the immutable proposal. Ledger events are exactly proposed, owner_approved, started, cancelled. This is a confirmed local termination, so no uncertain-outcome classification was needed for this test.

Native UI showed Stopped and the execution result. The staged desktop was closed, its process exit checked, and the exact same executable relaunched. The new native window recovered Stopped and the expanded receipt for the same task. Read-only ledger comparison established that the complete task row and all task events were unchanged; exactly one start remains. SQLite quick_check returned ok.

Evidence:

- `evidence/native-cancellation-verified.json`: full result, timing, hashes and evidence manifest.
- `evidence/native-cancellation-observer.jsonl`: process lineage, cancellation-marker observation and ledger transitions.
- `evidence/native-cancellation-before-restart.json` and `evidence/native-cancellation-after-restart.json`: identical task and event snapshots.
- `evidence/native-cancellation-before-restart-ui.txt` and `evidence/native-cancellation-after-restart-ui.txt`: observed native UI trees, including expanded receipt after restart.

Definition of done met for this task. The active installation and models were untouched. This does not mark unrelated native, clean-machine, or MVP gates complete.
