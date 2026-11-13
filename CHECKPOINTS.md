# Windows MVP checkpoint record

Date: 2026-11-07. **All three bounded checkpoints passed on the audited Windows workstation.** This records a working local-model note workflow, not completion of the full architecture.

## 1 — Durable core: PASS

Rust 1.99.1 MSVC, debug/release builds, SQLite WAL with FULL synchronization and a deterministic CLI. The official rustup installer was unsigned according to Authenticode and retrieved from the official HTTPS endpoint. Its recorded SHA-256 is `38027D51D69A5D05493627A0634DBEA52D6CD793C8F072D2373D3F4163EEC7DB`; this is a local fingerprint, not separate publisher attestation. Existing MSVC/SDK installations were reused. Machine PATH was not changed.

Core tests cover durable identity, conflicting duplicate IDs, unknown proposal fields/schema/action rejection, actual abrupt exit before/after journal commit, approval bounds/revocation, unverified-gate denial, schema/digest corruption, junction rejection, and recovery of synthetic interrupted-effect fixtures. Those synthetic fixtures are separately labelled; the later executor tests use actual effects.

## 2 — Broker and restricted executor: PASS for tested effects

The former `0xC0000142` failure was traced to KERNELBASE initialization before worker code. A targeted A/B change from `CREATE_NO_WINDOW` to `DETACHED_PROCESS` made the same constrained worker start. Microsoft documents these as distinct console-creation modes. The evidence identifies console initialization as the failing path in this configuration; it does not prove which internal console-host operation caused the failure. [Windows process creation flags](https://learn.microsoft.com/en-us/windows/win32/procthread/process-creation-flags).

AppContainer with zero capability SIDs, blocked child creation, explicit inherited handles, a one-process job, memory limit, kill-on-close and timeouts remain in place. The worker reports that it is an AppContainer. Controlled attempts to read/write a private sentinel, create an unapproved file, connect to a reachable loopback endpoint and spawn a child are denied. A timed-out worker terminates. The model's separate identity passes the same private-resource/child/network checks after its read grants are installed.

Actual broker tests demonstrate: no effect without approval; exact approved file contents; no duplicate effect on replay; expired/revoked grants denied; process interruption before effect remains uncertain; interruption after a real effect is reconciled into completion without replay. Output-directory junctions are rejected and outside sentinel contents remain unchanged.

Eleven integration groups passed. A separate asset-integrity unit test confirms hash mismatch rejection and that open handles prevent asset modification/replacement while held. See `evidence/checkpoint-1-2.json`, `evidence/isolation.json` and `evidence/model-isolation.json`.

Investigation was bounded: a private-window-station attempt was denied and abandoned; an explicit desktop selection did not fix the issue. No desktop ACL was changed. Loader diagnostics affected only the owned suspended test child and were removed. No registry debugging settings, elevation, network capabilities or firewall changes were used.

## 3 — One useful local-model task: PASS

Chosen to minimize download and test cost:

- CPU backend: llama.cpp b12110, `llama-b12110-bin-win-cpu-x64.zip`, 24,708,445 bytes. Published release-asset SHA-256 matched: `98901e327c252875accaf2d1bf364e10e868843b0b63468baad1aa945cdc5da2`. [Upstream release](https://github.com/ggml-org/llama.cpp/releases/tag/b12110).
- Model: Qwen2.5-0.5B-Instruct Q4_K_M, 491,400,032 bytes; publisher revision `9217f5db79a29953eb74d5343926648285ec7e67`. Published LFS SHA-256 matched: `74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db`. The model card lists Apache-2.0. [Publisher model](https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/tree/9217f5db79a29953eb74d5343926648285ec7e67).

Initial backend attempts exited before generation because DLL discovery could not enumerate its directory. The final model grant adds non-inheriting read/list permission on that backend directory only; individual assets remain hash-pinned and read-only. Private project access and network/child-process denial were rechecked afterward. No broader filesystem write access was granted.

The fixed task requested a backup checklist containing copying, verification and a second copy in a separate location. The model produced all three. It remained `proposed` with no approval; attempted execution was denied. The owner-authorized fixture then explicitly approved the exact proposal, wrote it through the restricted executor and recalled it from a fresh CLI process.

Final acceptance run:

| Measurement | Observed |
|---|---|
| Model-process elapsed time | 1,392 ms |
| Full infer-command wall time | 1,757 ms, including asset validation |
| Job-reported peak process memory | 490,475,520 bytes, about 468 MiB |
| Job process-memory cap | 2 GiB |
| CPU threads / GPU layers | 4 / 0 |
| Context / maximum generated tokens | 2,048 / 128 |
| Deadline / exit | 60 seconds / 0 |
| Proposal → explicit approval → observed file → recall | Passed |

There were two successful generations of the same simple task: the initial proof and the final acceptance after trimming the backend's trailing display marker. Earlier loader/backend failures are retained locally and are not counted as successful inference. No model sweep, GPU comparison or long benchmark was run. This demonstrates one useful workflow, not broad model reliability. Job memory accounting is not total system memory. Full output and receipts are in `evidence/checkpoint-3.json`.

## Installed artifacts and limits

Project source, locked dependencies, Rust/rustfmt, release binaries, the pinned CPU backend and one model are local. License copies and immutable source URLs are retained. Executable/source fingerprints are in `evidence/artifact-hashes.json`; model/dependency asset hashes are in `evidence/model-manifest.json`.

Per-user profiles:

- `AdaptiveRuntime.Mvp.f8fcb8962537e52b` — main executor.
- `AdaptiveRuntime.Mvp.e49fdd6e21509a05` — core fixture.
- `AdaptiveRuntime.Mvp.f8fcb8962537e52b.Model` — model worker.

No devices enrolled, autostart entries, persistent servers, firewall exceptions or production credentials were added. Base isolation evidence is bound to launcher/worker hashes; model evidence also binds the pinned manifest. Re-init or changed binaries require revalidation. A failed recheck clears prior evidence.

Remaining scope includes robust active cancellation, disk quotas, broader adversarial/race tests, independent owner authentication, signed releases, general-purpose planning, additional models/platforms and federation. Same-account unrestricted processes and OS/kernel compromise are outside this MVP's protection guarantee. All three checkpoints are complete at their stated scope; further feature expansion is a separate decision. Credit usage was not available, so no numeric credit-cost claim is made.
