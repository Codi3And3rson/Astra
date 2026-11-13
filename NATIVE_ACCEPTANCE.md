# Native usability and recovery acceptance

Work from `dev`; build only with `Astra.ps1 build`. Do not promote this milestone
until the separate owner decision. All walkthrough data lives under
`AstraLocal/acceptance/<candidate>/data`, including WebView preferences, encrypted
drafts and a new ledger. No daily notes, credentials, projects, devices or model
configuration are copied. The walkthrough needs no model or network connection.

After the offline build passes:

```
python tools/native_acceptance.py prepare <candidate>
python tools/native_acceptance.py launch <candidate>
python tools/native_acceptance.py inspect <candidate>
```

Preparation creates pending synthetic proposals only. CLI tests do not count as
human approval evidence. Re-running preparation refuses to replace existing data.
The launcher verifies the packaged hashes, recovers only the synthetic ledger,
and preserves that same profile for the restart walkthrough.

## Owner walkthrough

Confirm the window title is **Astra Acceptance — TEST DATA**. Use My tasks to
find the clearly named test tasks. Record any navigation help needed, confusing
wording, wrong selection, clipping or focus loss; do not count assisted completion
as an unaided usability pass.

1. Open the note beginning `TEST DATA: acceptance note`. Review and run, inspect
   the exact native request, approve, and confirm its saved result.
2. Open `Print: TEST DATA: declined command`. Review and run, choose **No** in
   Windows confirmation. Confirm it did not run and the same task remains selected.
3. Open `Print: TEST DATA: accepted result`. Review and approve. Confirm the exact
   output is visible on that task, with one completed receipt in Technical details.
4. Open the command containing `TEST-DATA-STOP`. Approve, then use **Stop this
   task** while it is running. Confirm the final recorded outcome is visible. If
   it already timed out, record that rather than claiming cancellation passed.
5. Open `TEST DATA: withdraw this note`. Choose **Don't run this task**, then
   **Withdraw permission**. Confirm history remains and no Run action is offered.
6. Close this test window and reopen with the same Walkthrough.ps1. Find the saved
   note and completed command receipt; declined/withdrawn tasks must not execute.
7. Repeat navigation with keyboard only. Check visible focus, native confirmation
   dismissal, 200% text scaling, and Stop reachability. With a screen reader,
   inspect control names, reading order, status announcements and owner dialogs.

For each step record PASS/FAIL/NOT TESTED, time to find the task/result, operator,
and observed behavior. A wrong-task action blocks that journey. Suggested timing
targets: find a first task within 30 seconds and its result within 10 seconds,
excluding execution. Do not infer screen-reader success from axe results.

## Scope and remaining gates

The build gates cover core recovery, capability/security fixtures, packaged
isolation, finish/controller regressions and automated browser accessibility.
Native walkthrough and screen-reader results remain pending until observed.
Clean-host installation, WebView2 installation, installer lifecycle and constrained
host memory remain separate disposable-Windows gates. Historical physical device
results retain their previous scope. This milestone is not an MVP declaration.

Accessibility dependencies are offline cached under `AstraLocal/cache/ui-test-tools`:
Playwright 1.56.1 and axe-core 4.11.0. The harness rejects different versions.
The cache was copied from preserved preview tooling; no package download occurs.
