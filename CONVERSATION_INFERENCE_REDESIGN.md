# Conversation / inference redesign

## Implemented foundation

Ordinary desktop messages now use `chat`, a distinct conversation-purpose
inference route. Replies are durable conversation messages, not `create_note`
proposals. The legacy CLI `infer` remains a note-proposal operation for explicit
callers, setup validation and compatibility. `plan-tool` cannot request `chat`.

The conversation prompt requests an appropriately detailed answer rather than
a concise note. Historical excerpts remain escaped data and are inserted outside
the system role. Tool planning and its validation are unchanged.

No task is submitted for chat, including after restart recovery. Completion
journals for chat cannot carry a proposal or attach a proposal ID. The existing
conversation schema is unchanged; no daily ledger migration is required.

Normal cancellation, backend errors and timeouts retain decodable chat partials
with the actual failure status. Those assistant partials are excluded from later
context. A killed broker before journal publication still leaves only its raw
output file; importing such partials safely remains future work. A verified
generated chat journal recovers once without creating an action.

The UI consumes a response envelope, offers Copy, and can open an explicit note
draft for content that meets the separate note contract. Opening the draft does
not submit or approve anything. Oversized responses are not silently shortened
to become notes. Existing proposals remain visible and reviewable.

## Remaining architecture work

This is the first independently testable increment, not the completed inference
redesign. The following remain unchanged and must not be described as delivered:

- Per-request completion processes, repeated asset verification and loading.
- The existing profile, token allowances, context and memory admission rules,
  input byte limit, deadline, raw output/stream/journal bounds and sampling.
- Byte-based context selection and JSON historical excerpts instead of native
  tokenized conversation turns.
- A zero-exit backend still reports `backend_exit_unknown`; it does not prove
  natural completion or distinguish token exhaustion from EOS.
- Source reports remain explicit bounded note proposals.

The next architectural increment is a pinned persistent inference worker with
structured local IPC, tokenizer/chat-template integration, valid state reuse,
streamed response artifacts and explicit finish events. It must preserve asset
locking, AppContainer denial of network and unrelated filesystem access, parent
lifetime cancellation, crash isolation and the separate approval broker. Context
and admission policies should then be based on measured hardware/model costs,
not a new universal numerical target. No network exception or HTTP service is
introduced by this foundation.

## Verification and release scope

`tests/chat_acceptance.py` uses a synthetic backend inside real AppContainer to
check response/task separation, a response exceeding the note contract, unchanged
note validation, history placement, partial preservation, context exclusion,
duplicate rejection, journal crash recovery and approval enforcement. The
controller regression exercises the desktop's response envelope and explicit
note-draft gesture. The complete offline pipeline also retains existing history,
action/security, release-pair and accessibility gates.

These tests do not measure model quality, long-context behavior or throughput.
Generation profiles are unchanged. A candidate build does not promote or replace
the daily or installed application. The user's existing
`CONVERSATION_ACCEPTANCE_REPORT.txt` edits are unrelated and must be preserved.
