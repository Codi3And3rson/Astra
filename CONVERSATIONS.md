# Durable conversations

Text requests accepted by `infer`, `plan-tool`, and `source-report` are appended
before model verification/generation. Completed decoded assistant responses are
appended before proposal validation or display. A failed or cancelled inference
leaves its user message, without inventing an assistant response or retrying it.
Undelivered partial output remains generation evidence, not a completed message.

`conversations.sqlite` lives in the selected runtime beside `state.sqlite`. It
uses SQLite WAL, FULL synchronous commits, monotonic message sequence numbers,
immutable original-message rows, unique turn/role pairs, and model provenance.
The conversation and its active selection survive process restarts and model
configuration changes. This is a separate additive store: existing task schema,
notes, approvals, and historical evidence are not migrated or overwritten.
The release controller's existing SQLite backup loop includes this database and
its committed WAL. Rollback keeps current runtime data.

Before generation, Astra retrieves up to twelve recent originals and older
originals matching request words. It selects whole messages within a conservative
UTF-8 byte budget, sorts them chronologically, and encodes them as JSON data with
chat-template delimiters escaped. Output/template capacity is reserved. Requests
that cannot fit fail explicitly; the original remains stored. Retrieval is
bounded and may omit relevant history: it does not promise perfect recall.
There is no dependency on a particular model, embedding, or summary. Future
summaries or semantic indexes must remain disposable derivatives referencing
original sequence IDs; they must never replace original messages.

The command workspace displays the latest 500 stored messages. Conversations
opens previously created sessions; New session starts an empty one. Full original
history is available in chronological pages through the broker:

```
adaptive-runtime --root PATH conversation-list
adaptive-runtime --root PATH conversation-new
adaptive-runtime --root PATH conversation-select ID
adaptive-runtime --root PATH conversation-history [ID [AFTER_SEQUENCE]]
```

Without AFTER_SEQUENCE, history returns the latest 500 messages. With it, history
returns the next 500 originals; continue from the last returned sequence until
empty. Model provenance and timestamps accompany each original. Ordinary task
history deletion does not delete this conversation archive.

Earlier browser-only prompts are retained in their existing browser storage;
they are not silently imported or reconstructed from hashes. Existing generated
notes are not misrepresented as original conversation transcripts. Image
workspace history retains its separate existing persistence model.

Validation uses synthetic temporary runtime directories. Run `cargo test
--offline`, `python tests/conversations.py` after building the debug broker, and
the offline `Astra.ps1 build` gates. No daily runtime or installed app is used.
