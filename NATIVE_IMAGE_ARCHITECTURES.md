# Native image architecture acceptance

Status: implementation and device evaluation in progress. This is not a promotion
record. The accepted SD 1.5 workflow remains documented in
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

Pending real-device benchmark completion and final native-interface verification.
No quality, speed or compatibility claim should be inferred from compilation or
synthetic tests alone.
