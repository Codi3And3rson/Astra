# Native image architecture acceptance

Status: implementation, device evaluation and final native acceptance completed
within the tested scope below on 2026-11-14. This is not a promotion record. The accepted SD 1.5 workflow remains documented in
`NATIVE_IMAGES_ACCEPTANCE.md`. No installed application, daily runtime, selected
release, original model or historical evidence is replaced by this work.

## Import and execution contract

- Complete SD 1.5 / inpainting and SDXL base safetensors use bounded tensor-layout
  inspection. SDXL requires both text encoders, VAE and the base-model ADM shape;
  a refiner, LoRA or partial checkpoint is not accepted as a full model.
- FLUX.1 diffusion GGUF v3 is identified from tensor shapes and block signatures,
  including the guidance embedding distinguishing Dev from Schnell. The filename
  is not used to decide architecture. Quantized tensor storage ranges, block
  dimensions, alignment and bounded metadata are checked before enrollment.
- FLUX requires separate CLIP-L, T5 XXL and 16-channel VAE components. An incomplete
  native import is staged separately; the current model remains active. Components
  are SHA-256 pinned and checked again by the owner broker. SD 1.5 ControlNet and
  IP-Adapter components cannot silently carry over into SDXL/FLUX.
- Previously enrolled image manifests can be selected again without importing or
  replacing their model files. Selection reruns hash and AppContainer checks.
- SD 1.5 keeps its existing dimensions, sampler, guidance, step counts, 12 GiB job
  ceiling, five-minute deadline and bounded automatic CPU retry.
- SDXL/FLUX use 768 square or 1024x640 / 640x1024. They require 14 GiB available
  physical memory, use a 20 GiB process ceiling, a 30-minute deadline and stop if
  available system RAM falls below 2 GiB. These are conservative admission limits,
  not guarantees of quality or completion on all devices.
- Larger models use mapped weights, CPU text encoding and tiled GPU VAE with a 3 GiB Vulkan
  budget with CPU weight offloading. Automatic CPU retries are disabled for these
  models; CPU remains an explicit choice. FLUX uses Euler and CFG 1; Schnell uses
  2 draft / 4 balanced or high steps, Dev uses 12 / 20 / 30 and distilled guidance
  3.5. SDXL uses 12 / 20 / 30 steps. Every process exits after its job.
- The image-only deadline extension does not change ordinary sandbox execution
  limits. Network denial, child-process denial, exact output-file grants,
  cancellation, image provenance and mask compositing remain in place.
- Release image semantics are version 4. Older releases preserve incompatible
  enrollment and image files while disabling image verification on rollback.

## Reproduction

Initial acquisition is explicitly online and separate from runtime inference:

```powershell
python tools/image_architecture_assets.py
.\Astra.ps1 build
python tools/image_architecture_benchmark.py CANDIDATE schnell --case composition
python tools/image_architecture_benchmark.py CANDIDATE dev --case text
python tools/image_architecture_benchmark.py CANDIDATE sdxl --case quality
python tools/image_architecture_benchmark.py CANDIDATE sd15 --case composition
```

The acquisition tool retains immutable repository revisions, source filenames,
publisher sizes and SHA-256 values in
`AstraLocal/image-validation/architectures/sources.json`. Test model files remain
outside Git and daily data. Benchmarks use seed 42, explicit Vulkan, direct prompts
without a local prompt planner, and synthetic candidate runtime directories.
The manifest, exact request, output, stderr, backend log, process receipt,
per-second system memory and per-process Windows PDH GPU samples are retained.
GPU samples with nonzero status or values outside 0..100 must be excluded;
per-engine percentages must not be summed into a device utilization percentage.
Cold wall time includes model integrity checking/loading. Job CPU time is summed
across cores; process peak is not GPU memory or total system use.

## Acquisition observations

- FLUX.1 Schnell: leejet `flux1-schnell-q4_k.gguf`, not claimed as Q4_K_M.
- FLUX.1 Dev Q4_K_M: Eviation `experimental-from-f16-caesar` variant. It is
  explicitly experimental; the original Dev license continues to apply.
- T5 XXL: city96 Q4_K_M. CLIP-L is the small FP16 encoder, not an unnecessarily
  large unquantized T5. VAE is the original 335 MB asset.
- The Black Forest Labs Schnell VAE URL returned HTTP 401 during acquisition.
  The public Comfy-Org Lumina repackaged VAE has the identical publisher SHA-256
  `afc8e28272cd15db3919bacdb6918ce9c1ed22e96cb12c4d5ed0fba823529e38`.

## Results

Device: Ryzen 9 6900HX (8 cores / 16 threads), AMD Radeon integrated UMA GPU,
driver 32.0.21045.16010. Windows reports 29,794,021,376 physical bytes visible.
The pinned engine reports FP16 and integer dot support, no matrix cores and no
BF16 acceleration. Engine/DLLs are unchanged from the accepted SD 1.5 baseline.

### Offloading comparison

Same 768x768 Schnell Q4_K, seed 42, two Euler steps and composition prompt:

| Configuration | Generation request wall time | Lowest available system RAM |
| --- | ---: | ---: |
| CPU T5 + CPU tiled VAE | 224.915 s | 7.62 GiB |
| CPU T5 + Vulkan tiled VAE | 122.518 s | 8.14 GiB |

The saved images differ by at most one 8-bit value in each RGB channel; mean
absolute channel errors are 0.080 / 0.072 / 0.080. Both show exactly the requested
red cube, blue sphere and yellow cone in the requested left-to-right order,
on a white table against a pale gray background. This is a single prompt/seed,
not a general quality guarantee. The first run overlapped the end of asset
downloads; the optimized run had no acquisition or compilation running.

Raw evidence:

- CPU VAE: acceptance `fe623ae3bf82-1794640693799215400`, job
  `arch-schnell-composition-1794641027654869800`.
- Vulkan VAE: acceptance `02b409a91429-1794641281539086000`, job
  `arch-schnell-composition-1794641584108534300`, plus `vae-comparison.json`.
- Both are under `C:/Users/Andersons/AstraLocal/acceptance`; the actual PNGs,
  model manifests, engine logs, system samples and PDH counters are retained.

### Cancellation

Dev Q4_K_M cancellation was requested 45 seconds after starting the broker.
The broker returned a cancelled job (Windows exit 1223), no CPU retry and no
remaining `sd-cli` process. The benchmark including sampler shutdown finished
in 47.831 seconds. Its process receipt records 32.931 seconds of inference;
earlier wall time includes hashing. Available system RAM remained above 11.78
GiB and recovered after termination. This was a cancellation test during a
concurrent build, not a speed benchmark.

Evidence: first candidate above, job `arch-dev-text-1794641308686633300`.

### Completed benchmark suite

Candidate `02b409a91429-1794641281539086000`. Runs were sequential with no build or acquisition active. Every run succeeded without fallback, timeout or memory-pressure termination.

| Model / case | Size / steps | Wall / inference (s) | Job peak / working set (GiB) | Minimum free RAM (GiB) | GPU peak | CPU mean |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| dev / text | 768 square / 20 | 925.7 / 911.3 | 3.75 / 11.73 | 8.38 | 99.9% | 3.2% |
| schnell / composition | 768 square / 2 | 122.5 / 110.2 | 3.88 / 12.00 | 8.14 | 99.1% | 4.8% |
| schnell / text | 768 square / 4 | 214.5 / 200.9 | 3.83 / 11.97 | 7.92 | 99.6% | 3.7% |
| sd15 / composition | 512 square / 20 | 69.6 / 66.3 | 3.55 / 0.88 | 19.89 | 100.0% | 3.1% |
| sdxl / composition | 768 square / 20 | 256.5 / 247.8 | 3.48 / 6.79 | 13.78 | 99.4% | 2.7% |

Job peak is Windows job committed process accounting; working set includes mapped resident weights and is sampled separately. GPU peak is the maximum valid per-engine sample, not a sustained utilization claim. CPU mean is process CPU time divided by inference wall time and 16 logical processors. Nonzero-status and out-of-range PDH samples were excluded (counts retained in the JSON).

Schnell correctly bound the three colors/shapes/order and rendered exact ASTRA text. Dev also rendered exact ASTRA text with coherent detail but showed the robot posing rather than tending flowers; this one paired prompt did not demonstrate an instruction-following advantage over Schnell. SDXL rendered clean surfaces but failed color/shape bindings and order. DreamShaper produced only two objects and also failed exact composition. These are direct inspections of actual saved PNGs, not automated quality scores or a broad statistical comparison.

Raw job IDs, SHA-256 values, CPU time, memory, counter exclusions and visual criteria are in `architecture-summary.json` and `visual-assessment.json` in that candidate acceptance directory. Run `python tools/image_architecture_report.py CANDIDATE` to reproduce numeric summaries.

### Supported scope and limitations

The supported added families are full SDXL base checkpoints and FLUX.1 Schnell/Dev GGUF with the validated component layouts. SDXL refiners, split SDXL bundles, FLUX.2/Kontext, arbitrary GGUF quantization types and cross-family SD 1.5 adapters are not claimed supported. Only these six pinned assets were device-tested. CLIP-L remains FP16; the much larger T5 encoder uses Q4_K_M.

Large-model CPU-only execution, 1024-square generation, all seeds/styles, and exhaustive GGUF corruption fuzzing were not device-certified. The 2 GiB memory-pressure guard was not tested by deliberately exhausting this workstation. Dev is compatible but slow on this integrated GPU; Schnell is the practical tested FLUX option. DreamShaper remains the preserved fast baseline.

### Final packaged native acceptance

Verified candidate `26f2c1d4f7a3-1794671807689448600` was built from source
`26f2c1d4f7a3e7e548c5738fb8a6a555b98a53ee`. The complete offline pipeline passed:
15 regression groups, six frontend suites, Rust package tests and packaged
release/pair/AppContainer smoke checks. No schema migration or promotion occurred.
The benchmark candidate above predates parser and pending-import UI hardening;
inference settings are unchanged. The final package was additionally exercised
with the real assets through its Windows interface:

- Imported Schnell through the file picker. DreamShaper stayed active while the
  missing-component notice tracked CLIP-L, T5 and VAE imports. Activation occurred
  only after the final component passed validation; pending state was removed.
- Generated and displayed a 768-square, four-step Schnell image using automatic
  backend/settings. Job `image-1794672699733904100` completed in 180.268 seconds
  of inference, exit 0, no fallback or memory-pressure termination. Job peak was
  4,120,383,488 bytes; minimum available system RAM was 8,794,480,640 bytes.
  The image shows an orange robot, purple flowers and an exact white ASTRA sign.
  Native seed was 1174664312; this is additional functional evidence, not the
  controlled seed-42 benchmark comparison.
- Imported Dev Q4_K_M through the picker, reusing validated FLUX components.
  Regenerate followed by Cancel produced job `image-1794672952646253400`,
  architecture `flux-dev`, cancelled=true, exit 1223, no fallback. Its inference
  receipt is 35.723 seconds. No image-engine process remained after cancellation.
  The interface currently prefixes the cancellation notice with `error:`; the
  stored status is correctly `cancelled`. This is a presentation limitation.
- Imported SDXL through the picker. Its enrollment contains no carried-over FLUX
  components. The selector retained Dev, Schnell, SDXL and DreamShaper; selecting
  DreamShaper and pressing Use selected model restored the original enrollment.
- Closed and relaunched the isolated acceptance app. DreamShaper remained active;
  the generated image, cancelled record and all six prior fixture images persisted.
  All six fixture PNG hashes match their pre-walkthrough values.

Evidence is under
`C:/Users/Andersons/AstraLocal/acceptance/26f2c1d4f7a3-1794671807689448600`:
`native-architecture-acceptance.json`, `native-model-catalog.json`,
`native-restart-accessibility.txt`, `native-*.png`, `preservation-checks.json`,
and `data/.runtime/images/image-*.json`, `.log`, `.png`.
The accessibility tree is evidence of native controls, not screen-reader testing;
a screen-reader walkthrough remains NOT TESTED.

### Failures and preservation audit

The broker negative tests rejected missing T5, a cross-family model declaration
and an unpinned VAE, preserving the active model each time. Evidence:
`02b409a91429-1794641281539086000/architecture-negative-tests.json`.

The SD 1.5 reference edit `arch-sd15-edit-1794643345676879900` completed with its
parent retained (36.188 seconds inference). It failed the requested semantic edit:
the robot stayed largely orange, anatomy changed and the sign became TAR instead
of ASTRA. This validates the reference workflow, not edit fidelity. It overlapped
a build and is excluded from the controlled performance table.

Build `810855b23c8f-1794643322114717500` failed on a JSON macro expression; the
parenthesized-expression fix is in final source `26f2c1d`. An earlier build of
that source was interrupted before release completion; the final candidate above
reran the entire pipeline successfully. A native launch attempted during a
concurrent broker operation was rejected by the operation lock and succeeded
after that operation ended. No security bypass was used.

All 49 installed files compared with their preserved copies match SHA-256.
DreamShaper remains
`879db523c30d3b9017143d56705015e15a2cb5628762c11d086fed9538abd7fd`.
The daily state is unchanged: current `ee2edba2a1c5-1794639288800413500`, previous
`5a48d59076dc-1794621215863103100`, snapshot `1794640126074395700`.
Tests used only synthetic acceptance data. AEGIS and offline isolation gates
passed; no installed app, daily release, original model or historical runtime
was replaced. No additional image features were started.
