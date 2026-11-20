# Durable conversations

A valid text request becomes accepted when its exact user message and turn record
commit together in `conversations.sqlite`. This happens before cancellation,
model verification, or generation. The desktop's pending request is not an
acknowledgement of durable acceptance until the broker reaches that commit.
Duplicate turn IDs cannot append or overwrite originals.

Turn metadata records accepted, running, generated, completed, failed, cancelled,
interrupted, invalid, recovered, or legacy-unverified outcomes. `completed` means
that a valid response and unapproved proposal were recorded. The CLI backend does
not provide a reliable semantic finish reason; the desktop therefore displays
"Response ready; completeness unverified". A zero exit is not evidence that text
is semantically complete or that it did not reach the existing token limit.

Original message rows remain immutable. Original response whitespace is retained;
raw transport bytes are separately preserved in an immutable response-artifact
row for output within the existing 16,384-byte capture bound. Terminal transport
markers do not become message content. Existing proposal normalization, request,
output, model context, and generation limits are unchanged. Output exceeding the
existing capture bound remains in its original protected output file, with an
invalid status rather than being presented as a successful response.

After generation, the broker flushes output and publishes a checksummed completion
journal before committing the response to SQLite. Response/artifact/status writes
are transactional. After restart, an idle broker reconciles a verified journal
exactly once. It reattaches a matching existing task when present; otherwise it
labels the valid response recovered and creates no task. Recovery never reruns a
model, creates a proposal, approves work, or executes effects. Missing, partial,
or corrupt completion evidence produces an interrupted/unverified outcome.

A failed or cancelled generation retains its accepted user message and outcome.
Partial output remains evidence, not a completed assistant message. Empty or
otherwise invalid zero-exit output is retained with an invalid outcome, without
creating a task. Rejected assistant output is excluded from inference context;
its original message and raw evidence remain accessible. Original user requests
remain eligible for retrieval even when their generation failed.

The conversation store is independent of the approval/task ledger and model
configuration. It uses SQLite WAL and FULL synchronous commits, monotonic message
sequences, unique turn/role pairs, and model provenance. Current conversation
selection survives restarts and model changes. Schema version 2 adds turn and
response-artifact tables without rewriting original messages. Earlier transcripts
receive a legacy-unverified outcome, not an invented completion status. The
existing release backup loop includes the sidecar, its committed WAL, completion
journals and output evidence. Rollback keeps current data; an older app without
this lifecycle feature cannot record the newer metadata. Future sidecar schema
compatibility still requires explicit review; the main task schema is unchanged.

Before generation, Astra retrieves up to twelve recent originals plus bounded
older keyword matches, selects whole messages within the existing byte budget,
sorts them chronologically, and encodes them as JSON data with template delimiters
escaped. The context budget, model profile, generation limits, and retrieval
counts were not expanded. Retrieval remains bounded and can omit relevant text.
There is no semantic-memory or summary dependency. Any future summaries/indexes
must remain disposable derivatives and must never replace originals.

The command workspace initially shows the latest 500 stored messages. Load earlier
messages prepends the preceding page without duplicates, preserving chronology
and scroll position. It remains available until the beginning of the conversation.
Refreshing the snapshot returns to the latest page. Conversations reopens previous
sessions, and New session starts an isolated empty one. Selected proposal details
are collapsed separately instead of repeating the archived assistant response.

Broker commands:

```
adaptive-runtime --root PATH conversation-list
adaptive-runtime --root PATH conversation-new
adaptive-runtime --root PATH conversation-select ID
adaptive-runtime --root PATH conversation-history [ID [AFTER_SEQUENCE]]
adaptive-runtime --root PATH conversation-page ID BEFORE_SEQUENCE
```

Without AFTER_SEQUENCE, history returns the latest 500 messages. With it, history
returns the next 500 originals. conversation-page returns the preceding 500.
Page responses include the conversation ID, oldest sequence, has_older flag and
supplementary turn metadata. Context serialization continues to use original
message fields, not presentation metadata. Multiple conversations remain isolated;
cross-conversation retrieval is not enabled. Ordinary task history deletion does
not delete the original conversation archive.

Earlier browser-only prompts are retained in their existing browser storage;
they are not silently imported or reconstructed from hashes. Existing notes are
not misrepresented as original transcripts. Image-workspace history retains its
separate existing persistence model. source-report still stores its prepared
question/evidence request; changing that routing is outside this acceptance fix.

Validation uses synthetic runtime directories and a deterministic native backend
under real AppContainer restrictions, not real language-model acceptance. The
offline build gates include `tests/conversation_acceptance.py` and the headless
Edge `tests/conversation_ui_verification.mjs`. They cover migration, duplicate
IDs, cancellation, errors, interruption, crash reconciliation, original bytes,
invalid output, archive isolation, security, WAL backup and 10,002-message desktop
pagination. The packaged desktop pairing probe also checks conversation history,
list and pagination against its exact packaged broker. No daily data or installed
application is used. Native screen-reader acceptance and actual model finish-reason
reporting retain their separate, unverified scope.
