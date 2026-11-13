# Astra workspace routing

This directory is the preserved original Astra source and historical evidence.
Active development is in the linked Git worktree:

`C:\Users\Andersons\AstraLocal\dev`

For future Astra implementation tasks, work in that directory and first read
`LOCAL_WORKFLOW.md`. The shared Git object database remains in this directory's
`.git`; never delete or reinitialize it. Preserve original `.runtime`, models,
checkpoints, staged binaries, installed application and historical evidence.

Daily runtime data is `C:\Users\Andersons\AstraLocal\data`. Do not use it for tests.
Use the offline build pipeline in the development worktree. The verified
worktree and release directories are controlled by explicit promotion, not
ordinary source edits. Do not rebuild or replace the installed Astra application.

The daily launcher is `C:\Users\Andersons\AstraLocal\Astra.ps1`, also exposed by
the new **Astra Local** desktop shortcut. Read `LOCAL_WORKFLOW_AUDIT.md` here for
the initial migration audit, and the external `WORKFLOW_ACCEPTANCE.md` for results.
