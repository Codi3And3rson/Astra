# Final manual native UI acceptance

Status: PARTIAL. See latest ledger review below before continuing; the intended revocation note already executed and must not be counted as revoked.

Open only `C:\Users\Andersons\Documents\ChatGPT\1\.checkpoints\native-ui\desktop\target\release\astra-native-regression.exe`. The window must say **Astra native regression**. Do not use the installed Astra. This uses isolated runtime `C:\Users\Andersons\Documents\ChatGPT\1\.checkpoints\native-ui\.runtime`. If the title differs, stop and report it. The regression desktop has a different binary hash from the packaged desktop because it uses its separate regression title/profile; this test does not replace clean installed-candidate verification.

1. In History, select `manual-final-1794268132-note`. Review the content/digest, continue to the Windows owner confirmation, choose **No**, and verify the proposal remains unexecuted. Review again and choose **Yes**; expect one completed receipt and one saved note.
2. In Restricted Terminal, select `manual-final-1794268132-terminal`. Review PowerShell, `C:\Windows`, 10 seconds, and `Write-Output 'ASTRA-MANUAL-OK'`. Choose **No** at Windows confirmation first; verify no execution. Review again and accept; expect stdout `ASTRA-MANUAL-OK`, exit 0 and a receipt.
3. Select `manual-final-1794268132-cancel` in Restricted Terminal. This is an isolated no-output cmd loop with a 30-second limit. Accept its exact approval, then click **Cancel execution** while running. Expect prompt termination and a cancellation receipt. Report if it instead reaches its timeout; a timeout alone does not prove manual cancellation.
4. Revoke pending note `manual-final-1794268132-revoke` and verify it cannot execute. Inspect history for the failed/cancelled terminal and successful note/terminal.
5. Close and reopen this same regression executable. Verify the completed note/terminal, revoked note and cancellation receipt remain; use Knowledge recall for `ASTRA-MANUAL-NOTE` and confirm the note returns. Report any UI error or recovery problem.

Reply with each step's outcome and whether both native **No** paths and **Yes** paths appeared. No passwords or tokens needed. I will independently inspect the ledger and receipts before marking anything verified. Manual visual observations remain owner-attested; CLI-seeded proposals do not themselves count as native approvals. UI parts not exercised remain incomplete.

## Manual native ledger review (2026-11-09)

**PARTIAL.** Owner reported completing the checklist; independent evidence in `evidence/manual-native-review.json` does not establish all steps. The review reads only the isolated ledger and outputs; no test task was approved, executed or revoked by the reviewer.

| Check | Status | Evidence |
|---|---|---|
| Approved synthetic note and durable output | VERIFIED | `manual-final-1794268132-note` has one owner_approved/start/completed sequence, matching request digest and output SHA-256, and matching knowledge content. SQLite quick_check ok. Native dialog appearance is not proven by the ledger alone. |
| Native No-dialog path before approval | NOT TESTED | No per-step owner confirmation or observation; final completed receipt cannot prove earlier dialog cancellation. |
| Terminal execution/stdout | NOT TESTED | `manual-final-1794268132-terminal` remains proposed with no approval/start/receipt. The additional UI-created terminal proposal also remains proposed. |
| Active terminal cancellation | NOT TESTED | `manual-final-1794268132-cancel` remains proposed, with no execution or cancellation evidence. |
| Pending-note revocation / no execution | PARTIAL | Expected outcome not achieved: `manual-final-1794268132-revoke` was owner-approved and completed, revoked=false, with saved output and knowledge entry. This does not establish an authorization bypass; the observed execution had an approval event. Do not reuse this completed task as proof of pending-task revocation. |
| Restart, visual history and UI recall | NOT TESTED | Saved knowledge exists, but individual restart/recall observations were not supplied. Owner requested app reopening for follow-up. |

The manual gate remains incomplete. Physical LAN/BLE scoped verification is unchanged. Clean Windows installation/upgrade remains BLOCKED without a disposable target; constrained-host testing remains NOT TESTED. Existing ledger history and synthetic outputs are preserved.
