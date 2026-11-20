# Offline intelligence

This source adds an on-demand specialist capability behind the existing exact
proposal approval, revocation, task journal and AppContainer boundaries. It does
not promote a release or change the installed application. It uses the existing
`meta` table for enrollment and derived vectors; the ledger schema is unchanged.

## Operations and resource choices

| Operation | Local implementation | Scope |
| --- | --- | --- |
| `memory_index`, `memory_search` | Quantized BGE-small-en-v1.5 ONNX, ONNX Runtime CPU, tokenizers, SQLite-vec | Persistent model-bound vectors for approved saved notes, semantic ranking with source and timestamp |
| `code` | Tree-sitter with Python, JavaScript and Rust grammars | Functions, classes, structs, imports and syntactic calls, line ranges and parse-error reporting |
| `search` | Rust regex, the regex engine family used by ripgrep | Bounded enrolled-project search with matching lines and file hashes |
| `document` | MarkItDown and pdfplumber | Text/Markdown/HTML/CSV/JSON/XML, DOCX/XLSX/PPTX; PDF text, layout and tables |
| `data` | DuckDB, PyArrow for Parquet decoding | Numeric count/sum/mean/min/max/population standard deviation over inline rows or enrolled CSV/JSON/Parquet files |
| `graph` | NetworkX | Directed relationships, descendants, cycle detection and shortest paths |
| `math` | SymPy | Exact integer/rational expressions, simplification, derivatives, integrals and equation solving |

pdfplumber is the initial lightweight alternative to Docling; scanned-document
OCR, vision models and general layout understanding are **not** implemented.
Search uses Rust regex directly instead of spawning ripgrep, preserving the
single-process sandbox. Code relationships are syntactic, not whole-program
type/name resolution. Graph results are computations over supplied edges, not
automatically verified claims. Data operations are deliberately typed; there is
no arbitrary SQL or Python evaluation.

## Provision separately from the offline build

```
python tools/prepare_intelligence.py --destination C:\Users\Andersons\AstraLocal\capabilities\intelligence-v1
```

This explicit online preparation obtains CPython's embeddable Windows runtime,
binary wheels and the model. It retains the Python archive, wheelhouse, package
license files, model card/license, pinned model revision, a SHA-256 preservation
lock and a manifest of every bundle file. No package manager or downloader runs
from Astra. `--offline` reconstructs from retained resources after verifying
archive, wheel and model hashes. Use a new destination for dependency upgrades;
do not mutate a bundle while a specialist is using it. The bundle is about
hundreds of megabytes rather than a permanently resident service.

The preserved artifacts are outside Git and daily `data`. Include this directory
in backups along with the runtime. Source includes the operation implementation;
local manifests identify the concrete executable resources. HTTPS acquisition
and recorded hashes establish the retained bytes, not a third-party security audit.

## Enroll and use a candidate on synthetic data

With matching candidate broker and worker binaries, initialize a synthetic
runtime and run its ordinary `check-isolation`, then:

```
adaptive-runtime --root SYNTHETIC_ROOT configure-intelligence C:\Users\Andersons\AstraLocal\capabilities\intelligence-v1\manifest.json
adaptive-runtime --root SYNTHETIC_ROOT intelligence-status
adaptive-runtime --root SYNTHETIC_ROOT tool-propose derive intelligence "{\"operation\":\"math\",\"data\":{\"expression\":\"x**3\",\"operation\":\"differentiate\"}}"
adaptive-runtime --root SYNTHETIC_ROOT approve derive
adaptive-runtime --root SYNTHETIC_ROOT run derive
```

The JSON example uses Windows native argument quoting; PowerShell users can
instead construct argument arrays or use the desktop form. The desktop task
chooser includes **Use offline intelligence**, with the existing review/results
flow. `plan-tool ID intelligence INSTRUCTION` lets the configured local language
model choose an operation and draft its arguments from the tool contract. Model
output remains an unapproved proposal. There is no unbounded self-directed loop.

File operations require an active enrolled project and a normal relative path.
The broker locks and reads only the requested file, then supplies a bounded
snapshot; the specialist gets no read grant to the project itself. Source hashes
travel with results. Project revocation applies on execution. Search is usable
without the Python bundle; other operations fail clearly until enrollment.

`memory_index` embeds existing approved notes. `memory_search` accepts a `query`.
New/changed notes or a different bundle require explicit reindexing. Vectors are
derived caches in the existing SQLite ledger; notes remain plain text with their
original source and time and survive model replacement. Search never uses vectors
for notes absent from the live note set. Retrieval ranks similarity, not truth.
The original `recall` remains a lexical fallback. Semantic results are returned to
the task; automatic insertion into every model prompt is not implemented.

## Bounds and security

* Worker: one AppContainer process, no network capabilities or child processes,
  60-second execution deadline, 1 GiB memory cap and cancellation marker support.
* The broker rehashes every bundled file and holds it against changes while the
  worker runs. The trusted script must match the compiled release. All temporary
  input and bundle grants are recorded for crash recovery and removed afterwards.
* Enrollment probes actual ledger read/write denial, child denial and loopback
  denial against a live listener. Enrollment binds to the current broker/worker
  pair and manifest, so binary changes require reenrollment.
* Inputs: exact proposal up to 4 KiB; project file up to 8 MiB; result up to 1 MiB.
  Project search scans at most 4,000 entries/16 MiB and returns at most 100 lines.
* Memory: at most 128 notes per initial profile, 384 dimensions, 512 tokens per
  note, batches of eight and two CPU inference threads. Full original notes are
  preserved. Oversized collections fail rather than silently drop records.
* Documents: at most 50 PDF pages; datasets: at most 100,000 numeric rows; graph:
  at most 256 supplied edges. Symbolic input is parsed through a small AST
  allowlist with bounded powers, depth and node count; SymPy never parses raw
  owner/model text with `eval` or `sympify`.

The host's existing kernel/owner-compromise exclusions remain. Package code is
third-party executable code confined by the same OS boundary; hash checking does
not establish package correctness. The offline release pipeline remains the
only candidate build path, and promotion remains an explicit separate action.

## Validation

`python tests/intelligence.py` uses a new synthetic runtime/project each time.
Set `ASTRA_INTELLIGENCE_MANIFEST` to select a preserved bundle. It checks actual
specialist computations, semantic ranking across different wording, stale-index
failure, approval/replay/revocation, path traversal rejection, sandbox probes and
grant cleanup. Evidence is generated in the isolated build/source evidence tree.
The release controller includes this regression; it does not provision resources.

Upstream references: [SQLite-vec](https://github.com/asg017/sqlite-vec),
[Tree-sitter](https://github.com/tree-sitter/tree-sitter),
[ripgrep](https://github.com/BurntSushi/ripgrep),
[MarkItDown](https://github.com/microsoft/markitdown),
[pdfplumber](https://github.com/jsvine/pdfplumber),
[DuckDB](https://duckdb.org/docs/), [NetworkX](https://networkx.org/documentation/stable/),
[SymPy](https://docs.sympy.org/), [BGE model card](https://huggingface.co/BAAI/bge-small-en-v1.5),
[ONNX conversion](https://huggingface.co/Xenova/bge-small-en-v1.5).
