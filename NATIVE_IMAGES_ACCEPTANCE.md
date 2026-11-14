# Native Images device acceptance — 14 November 2026

Implementation source: `ee2edba2a1c5`, branch `codex/local-workflow`.
Final verified package: `ee2edba2a1c5-1794639288800413500`.
The installed application and selected daily release were not replaced. All
acceptance used synthetic data under `C:/Users/Andersons/AstraLocal/acceptance`;
the daily data directory was never used for tests. No promotion was performed.

## Device and engine

AMD Ryzen 9 6900HX, integrated AMD Radeon Graphics, 32 GB installed RAM
(27.75 GB visible to Windows), AMD driver 32.0.21045.16010.
Pinned stable-diffusion.cpp Vulkan build `master-1094-3bad892`, DreamShaper 8 SD 1.5.
Sources, SHA-256 pins and sizes are in `protocols/image-backend.json`.
Inference runs in a zero-network-capability AppContainer with child denial,
exact-file output grants, a kill-on-close job, 12 GiB process memory limit and
300-second deadline per attempt. Generation performs no downloads.

## Six-step native workflow

Observed using packaged native candidate `1cd0ed6bdf2e-1794633838183497600`,
with the real model and an isolated local Qwen3.5 4B creative prompt planner:

1. A natural-language request in Command Center created an orange robot garden
   image: `image-1794634269443747600`.
2. Its exported PNG was uploaded through the native file chooser, preserving
   original bytes as `ref-d7bbd66688c4f4e814c1f29dbb596462`. A related image was
   generated: `image-1794634440766171100`.
3. A follow-up instruction requested a cobalt-blue robot and watercolor style,
   retaining the prior scene/reference: `image-1794634585288361500`.
4. The native Before/After dialog displayed the parent and modified version.
5. Save PNG exported `C:/Users/Andersons/Downloads/image-1794634585288361500.png`.
   Export SHA-256 exactly matched the internal image:
   `7a14c54e0dc1a113950559a36a9d55a92d064b714f98764d9fdf305dabf4300b`.
6. Astra was closed normally and restarted with the same synthetic data. All
   three versions and their uploaded reference returned in the library.

Evidence: `C:/Users/Andersons/AstraLocal/acceptance/1cd0ed6bdf2e-1794633838183497600/core-workflow.json`,
`native-core-comparison.jpg` and `native-restored-history.jpg` in that directory.
The final package retains the same core path and adds the fixes and smoke checks below.

## Measured performance

512 × 512 output. Times include cold per-job loading; no model remains loaded
between jobs. End-to-end includes local prompt preparation and broker overhead.
Peak memory is per-process Windows accounting, not total system or GPU memory;
text planner and diffusion run sequentially, so their peaks must not be added.

| Actual job | End-to-end | Diffusion | Diffusion peak | Diffusion CPU time |
| --- | ---: | ---: | ---: | ---: |
| Conversational robot | 77.852 s | 58.201 s | 2.98 GiB | 30.343 s |
| Uploaded reference | 71.502 s | 47.735 s | 3.06 GiB | 22.906 s |
| Follow-up edit | 68.713 s | 43.194 s | 3.05 GiB | 20.093 s |
| IP-Adapter style | 63.983 s | 41.215 s | 5.50 GiB | 24.796 s |
| Composition ControlNet | 122.522 s | 95.985 s | 4.58 GiB | 40.250 s |
| Prepared-pose ControlNet | 84.944 s | 58.843 s | 4.58 GiB | 30.203 s |
| CPU-only draft teapot | 181.566 s | 179.954 s | 2.63 GiB | 1413.453 s |
| Imported inpainting checkpoint | 47.021 s | 44.007 s | 3.09 GiB | 23.265 s |

The CPU run used candidate `2dd669a3384d-1794637557362691600`, job `accept-image-1794639455160001700`; release validation was running concurrently. Its output was visually inspected and showed a blue teapot on a wooden table.

The three core local prompt-planner calls took 13.430, 17.450 and 19.186 seconds,
with process peaks approximately 2.73 GiB. Windows PDH per-process GPU engine
sampling observed Radeon compute-engine utilization up to 99.95% during real
inference. Raw samples: `C:/Users/Andersons/AstraLocal/image-validation/native-hardware-1794634100.jsonl`.
Earlier CIM counters produced values above 100%; those are invalid utilization
measurements and are excluded. CPU time may exceed wall time on multiple cores.

## Additional native and real-model checks

Candidate `2dd669a3384d-1794637557362691600`:

- The native Set up image creation button downloaded the pinned engine and
  2.13 GB checkpoint, verified hashes, unpacked catalogued files and completed
  AppContainer enrollment. Subsequent generation used local files only.
  Evidence: `native-setup-ready.jpg`, managed assets/provenance and setup log.
- Import model accepted the additional DreamShaper 8 inpainting safetensors
  checkpoint, detected its nine-channel input and disabled generation until a
  reference and mask were supplied. Evidence: `native-inpaint-import.jpg`.
- A real masked Vulkan generation completed. All 250,067 black-mask pixels had
  **zero RGBA differences** from the reference; the raw backend PNG was retained.
  Evidence: `inpaint-device-test.json`, `inpaint-preservation.json`, job
  `accept-inpaint-1794639353301448100`.
- Earlier native canvas mask painting, clipboard copy/paste, comparison, export,
  fullscreen viewing and history restoration were observed on isolated packages.
- Composition used a locally generated Sobel edge guide. A real purple-robot
  result retained the broad source layout. A prepared-pose guide produced an
  arm-raised explorer. IP-Adapter plus CLIP vision produced a real style result.
  Receipts and PNGs are retained under the core candidate directory.

## Verification and boundaries

The offline pipeline runs broker/desktop Rust tests, image isolation/tamper/
traversal/persistence tests, ControlNet conversion tests, existing capability and
recovery regressions, endpoint TLS fixtures, six frontend suites and paired
release isolation smoke checks. Headless Images and mask-editor axe audits had
zero WCAG 2 A/AA and 2.1 AA violations. Mocked IPC browser tests are distinct from
the native real-model evidence above. Physical screen-reader acceptance was not performed.

Synthetic lifecycle test `C:/Users/Andersons/AstraLocal/lifecycle-tests/1794639676554606300/result.json`
passed real broker/AppContainer/DB transitions, busy/failure refusal, rollback
and forward preservation of notes, image enrollment and PNG history. Only Git
worktree movement was mocked; no daily promotion was performed.

Known limits:

- Image quality and instruction following do not match current hosted systems.
  The cobalt request produced a mostly white-and-blue robot; watercolor remained
  render-like. A requested red heart was not produced by either mask trial.
  Spatial preservation is verified; precise semantic success is not guaranteed.
- One active img2img reference at a time; multiple uploads are preserved and
  selectable, but are not simultaneously fused. Pose requires a prepared map.
- Native importer accepts complete compatible SD 1.5 safetensors checkpoints.
  SDXL, split pipelines and GGUF are outside that importer. Component matching
  is checked at generation; a successful enrollment alone is not compatibility proof.
- Raw Diffusers ControlNet naming initially failed. Lossless tensor-name conversion
  fixed actual inference; raw files, failures, converted hashes and provenance
  remain recorded. Converted Canny and pose components were each tested.
- Transparency, background removal, upscaling, outpainting and consistent character
  identity are explicitly unavailable. Adapter contracts cover these extensions,
  object isolation and game/orthographic/Meshy export directions; they are not
  implemented capabilities or geometrical consistency guarantees.
- Native file selection and clipboard were exercised; physical OS drag-and-drop
  and simultaneous multiple-file native selection were not separately accepted.
- Insufficient-memory admission, cancellation/deadline and resource isolation are
  bounded in code/tests; system-wide exhaustion was not deliberately induced.
- Delete hides library entries while retaining files for version provenance;
  it is not permanent erasure. Source assets and generated originals are preserved.

## Final package checks

The complete offline build passed at source `ee2edba2a1c5d6bda3e59c2a6ccb97f2ecc02527`.
The package and verification hashes are retained in its release directory. The
acceptance report was added afterward as documentation; no executable changed.

On this exact final package, native Ctrl+Enter started real image inference.
Cancel stopped Vulkan job `image-1794639733737157600` (15.951 s inference,
17.536 s total), persisted status `cancelled`, did not retry on CPU and left no
sd-cli or local planner process running. A new Ctrl+Enter request then succeeded:
`image-1794639775600059400`, 44.651 s inference, 46.383 s total, 3.54 GiB peak
process memory. Native Save PNG matched the internal SHA-256:
`dde7ec2fabbfc08c07c676a00e5f4d08c12bcead2dfc37ed39e0e9996b0d3b55`.
After normal closure and restart, the native Images workspace restored both the
completed image and cancelled history entry. The app was closed after acceptance.

Evidence: `C:/Users/Andersons/AstraLocal/acceptance/ee2edba2a1c5-1794639288800413500/final-native-checks.json`,
`native-progress.jpg`, `native-keyboard-generated.jpg`, `native-restarted.jpg`
and all per-job journals/logs/PNGs in that candidate directory.
The final-pair lifecycle test also passed (path above). CPU-only and inpainting
receipts use the preceding package with the identical diffusion implementation;
the final change only adjusts setup feedback and keyboard routing.

The core six-step offline workflow is device-verified. Extension tools explicitly
listed as unavailable above remain design work for a future release. No daily
promotion or installed-application replacement was performed.
