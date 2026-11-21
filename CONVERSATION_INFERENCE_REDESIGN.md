# Conversation and persistent inference

## Implemented

The desktop now owns one long-lived `chat-session` broker over private stdin/stdout
pipes. It supervises one capability-free AppContainer worker using the pinned
llama.cpp b12110 C ABI. There is no HTTP listener or network permission exception.
The worker retains model weights, attention KV and recurrent state across turns.
It reuses the entire evaluated sequence only when the next tokenized prompt is a
strict extension in the same conversation. Backend sequence position must match
the retained token count. Successful EOS enables reuse; the sampled EOS itself is
not falsely counted as evaluated. Changing or shortening the prefix, changing
conversation, identical prompts or incomplete generation clears both memories.
Switching the enrolled manifest,
cancellation, worker errors, desktop death, EOF or idle memory pressure releases
the worker. Held asset handles preserve verification for the resident lifetime.
CPU backend selection scores only DLLs named in the pinned catalog, then loads
that exact path; directory-wide backend discovery is no longer used.

This is one live conversation prefix, not a disk cache or arbitrary prefix lookup.
Token IDs are checked exactly, including generated tokens: retokenization changes,
neutralized control text and history eviction safely fall back to full prefill.
Historical assistant rendering retains the same empty-thinking prefix as generation
without altering archived originals. A tokenization-only request does not mutate
model state. No second multi-gigabyte attention cache is allocated.

Qwen3.5 mixes full attention with recurrent layers. Arbitrary KV tail removal does
not reconstruct an earlier recurrent state. Recurrent-only checkpoints are possible
in the pinned backend but require a separate verified restore protocol; they are
not used in this increment. See upstream [hybrid memory](https://github.com/ggml-org/llama.cpp/blob/b12110/src/llama-memory-hybrid.cpp)
and [recurrent memory](https://github.com/ggml-org/llama.cpp/blob/b12110/src/llama-memory-recurrent.cpp).

Conversation still cannot create or execute an action. Explicit note/tool routes
retain their contracts and approval requirements. The legacy `chat` CLI remains
available for compatibility fixtures; the desktop uses `chat-session`.

## Context and generation

The actual pinned tokenizer counts the complete rendered Qwen ChatML prompt.
Recent original user/assistant messages are rendered with their roles; template
control delimiters in content are neutralized without changing the archive.
Whole recent messages are added until their exact rendered token count consumes
half the space left after the current request. This history-allocation policy
leaves room for the answer; it is not an output cap. Generation may use every
remaining context position and stops at EOS or context capacity. Context-full
answers are visibly partial; there is no hidden context shift or automatic
continuation. Invalid/failed/cancelled/interrupted replies are excluded from
future history selection. Explicit continuation across exhausted windows and
semantic retrieval remain separate future work.

Chat no longer uses the legacy 256/512 output-token allowance, 8K context ceiling,
4KiB note contract, 16KiB response prefix or five-minute generation deadline.
Sampling remains greedy and non-thinking for a controlled baseline with this
non-thinking-tuned Huihui derivative. Sampling-quality tuning is not claimed.

## Hardware-aware policy

The GGUF inspector reads native context, attention dimensions and recurrent state.
FP16 attention cache cost is derived from full-attention layers only. Fixed cost
includes model bytes, recurrent state and a conservative workspace allowance of
half the quantized file size. This is an estimate; allocation failures fail closed.

Admission uses the smaller of available physical memory and available commit,
leaving one eighth of OS-visible RAM for other host activity. The remaining cache
budget determines context, rounded down to backend cache alignment and bounded
by the model's native window. The job enforces the admitted process-commit limit.
CPU generation uses half the reported logical processors (at least one).

Live physical/commit availability and free storage are checked while the worker
loads, tokenizes and generates. Memory or storage pressure stops the request,
retains available partial output and releases the worker. Idle pressure also
unloads it. Integrated GPU memory is not counted as separate RAM; this worker
uses CPU only. There is no thermal or power telemetry claim.

The 300-second watchdog detects missing worker events, not total generation
runtime; healthy token/prefill progress renews it. Pipe writes have a separate
30-second stalled-transport watchdog and responsive cancellation. IPC frames
remain bounded (16MiB), desktop input is bounded to 8MiB before JSON encoding,
and individual stream chunks are 64KiB. These protect transport allocation and
are not output-length targets. Output materialization is also constrained by
available host memory; the original artifact remains available if loading fails.

## Storage and display

The broker streams bytes to its own response file, never to a worker-selected
path. Small hashed completion journals reference the exact response by turn ID
and checksum. Recovery checks length/hash and preserves raw bytes and original
messages transactionally, without tasks or schema changes. The desktop consumes
incremental UTF-8-safe chunks rather than polling a fixed prefix. Transcript pages
bound aggregate content while retaining whole messages and keyset pagination.

Hard broker termination before journal publication still leaves raw evidence
without automatically importing an unverifiable partial response. Worker finish
reasons distinguish EOS, context exhaustion, cancellation and resource/backend
interruptions. A natural EOS establishes model termination, not factual accuracy.

## Verification

Offline unit/regression coverage includes real AppContainer pipe isolation,
worker reuse, cancellation during blocked input, EOF/drop cleanup, oversized and
malformed transport, resource estimation/pressure, ABI sizes, larger artifacts,
checksum recovery and no task replay. Existing action security and UI gates remain.
`tests/persistent_inference.py --real` is opt-in real-model acceptance in an isolated
runtime with copied assets. `--long` checks output beyond the old generation and
note-size ceilings. Tests never enroll permissions on daily asset directories.

`tests/prefix_endurance.py --real` adds exact warm/cold prompt comparison, scoped
reuse, successively larger real-token prompts, repeated cached follow-ups,
cancellation/replacement and EOF cleanup. Fixture sizes and harness deadlines
are finite test parameters, not production output/context limits. Receipts record
a prompt hash, validated reused/evaluated token counts, prefill/generation time,
and owner-observed first-piece/total time. The harness records worker lifetime peak
working set and commit. Recall and tiny factual observations are reported separately
from infrastructure checks; they do not certify general model quality.

Offline cache tests cover prefix divergence, shortening, identical prompts,
conversation changes, incomplete generation, inconsistent backend position, canonical
history formatting and invalid token-accounting reports.

Real-model acceptance is finite: allocating the native window does not establish
full-window quality, speed or endurance. No promotion is performed by building or
testing this redesign. The daily application and unrelated acceptance-report edits
remain unchanged.
