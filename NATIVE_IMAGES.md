# Native offline image creation

Status: core workflow device-verified. See `NATIVE_IMAGES_ACCEPTANCE.md` for the exact packages, measurements, evidence and limitations. Promotion remains a separate explicit operation.
The installed Astra, selected release and daily ledger are unchanged.
SDXL and GGUF FLUX extension details and device evidence are in
[NATIVE_IMAGE_ARCHITECTURES.md](NATIVE_IMAGE_ARCHITECTURES.md).

## Isolation and storage

Image inference uses stable-diffusion.cpp in a separately verified AppContainer
with no network capabilities, child-process denial, a kill-on-close job, a
12 GiB process-memory ceiling and a five-minute deadline per attempt for SD 1.5.
SDXL/FLUX use separate bounded admission, offloading and deadline policies described
in the architecture acceptance document. An automatic
Vulkan failure may cause one CPU attempt; cancellation and timeouts never retry.
Both attempts retain logs and measurements. Process exit unloads all model state.
Text and image jobs share the desktop busy gate and broker operation lock.

The image manifest is independent of `local_model` and records SHA-256 pins for
the checkpoint, executable and DLLs. Configuration runs the existing read, write,
child and network isolation probes with the image identity. Boundary hashes must
match the current broker/worker before inference. No new AEGIS grants or tool
approvals are created by creative prompts. Optional local text-model prompt
drafting has no tools or execution authority.

Each job gets non-inheriting read/list access to the image directory and write access to one broker-created PNG file. That write grant is
replaced with read access before the result becomes a reusable version. The
worker cannot write the image journal, ledger, reference originals or other
versions. Reference and output digests are checked before reuse. Inputs and
settings are bounded; prompts are passed as individual process arguments, never
through a shell.

Under the explicitly selected runtime, `images/` contains PNGs, per-version JSON,
logs and measurements. `images/originals/` retains uploaded source bytes;
`image-inbox/` is the bounded import staging area. PNG/JPEG/WebP uploads are
decoded and normalized in WebView before model use. The original is retained
separately. The library's Delete action removes an entry from view and preserves
its underlying files for child-version provenance. It is not a secure erase.
No database schema change or implicit merge with installed/daily data is made.
Release transitions reverify compatible image enrollments against the selected
broker/worker pair. Releases record their image-manifest format. Rolling back
to a release without the required format preserves the exact enrollment and
image files but removes image verification; a forward switch revalidates them.
No old verification record is reused for incompatible image semantics.

## Initial setup and isolated acceptance

For ordinary use, open **Images** and choose **Set up image creation**. The native
setup downloads about 2.2 GB, checks pinned file sizes and SHA-256 hashes, unpacks
only the catalogued engine files and runs the existing isolation verification.
It never downloads during generation. Cached verified setup also works offline.
Cancellation removes the incomplete download, and a failed setup leaves the
active model unchanged. Additional full SD 1.5 / SDXL safetensors and FLUX.1 GGUF models are
validated before activation; unsupported families and damaged files leave the
current model unchanged. Inpainting checkpoints require a reference and mask.

The following commands are development and isolated-acceptance tools:

Initial asset acquisition is explicitly online; the build and generation paths
do not download anything. The publisher model hash is pinned. The GitHub release
asset digest is checked when supplied by GitHub, and the resolved archive hash
and model provenance are recorded outside source.

```powershell
python tools/image_setup.py download
# Build and verify a clean committed source snapshot:
.\Astra.ps1 build
# Use the candidate ID printed after all gates pass:
python tools/image_acceptance.py prepare CANDIDATE
python tools/image_acceptance.py generate CANDIDATE
python tools/native_acceptance.py launch CANDIDATE
```

The acceptance tool creates separate synthetic data and a separate WebView
profile under `AstraLocal/acceptance/CANDIDATE`. It must never point at daily data.
Additional compatible full checkpoints may be enrolled with Images → Import
model after initial backend setup. Their original paths and hashes are retained. The native importer checks bounded
safetensors/GGUF layouts, complete-model signatures and architecture dimensions
before activation. Component compatibility is checked by the backend. A manifest
passing isolation is not a claim that every model architecture is supported.
DreamShaper 8 remains the initial SD 1.5 full checkpoint. The architecture-aware
importer also accepts complete SDXL base checkpoints and FLUX.1 GGUF diffusion
models with separately pinned CLIP-L, quantized T5 XXL and VAE components.
Incomplete FLUX imports retain the active model until all required components are
verified. Previously enrolled models are available in the model selector. CPU
processing is available in Advanced.

## Creative behavior

Conversational creation routes image requests to the Images workspace. The
current version is reused for follow-up changes. When a verified local text model
is configured, it rewrites the previous scene with the requested changes before
diffusion; otherwise the instruction and prior scene form the direct prompt.
The exact instruction, prepared prompt, selected reference, seed, dimensions,
settings, parent version and timing/memory receipt persist with each image.

DreamShaper accepts one image-to-image reference at a time. Multiple uploads are
preserved in the library; selecting one chooses its influence. This does not
claim simultaneous semantic conditioning from several images. Higher influence
means lower denoising strength. Automatic influence uses a stronger edit for explicit
changes and style transformations; the slider overrides it with a numeric value. It cannot guarantee identity, layout, exact text
or precise object edits. Automatic aspect selection recognizes common landscape and portrait requests;
automatic batch size recognizes requests for up to four images. Explicit controls
override these defaults. Unsupported transparency, removal, outpainting and
upscaling requests are declined rather than reported as successful generation.
The initial square output is 512 × 512; landscape and
portrait use 640 × 384 and 384 × 640. Quality controls steps (12/20/30).

## Extension boundary

Additional creative components should use adapters with a versioned manifest:
`kind`, compatible base-model architecture/hash, component hashes, adapter
version, supported operations, admission memory, deadline, and device-validation
evidence. Components may only receive explicitly selected immutable image IDs;
they return newly hashed versions. No adapter may grant itself file, network or
execution authority. A component becomes selectable only after its own model,
isolation and real-device operation tests pass. Missing components stay disabled.

| Capability | Intended adapter and validation |
| --- | --- |
| Selective editing | Stable-diffusion.cpp mask plus compatible inpainting checkpoint; validate mask geometry and preserve untouched-region behavior |
| Pose/composition | Compatible SD 1.5 ControlNet and local preprocessor; record conditioning image and strength |
| Style/character references | Compatible IP-Adapter plus vision encoder; evaluate identity and style separately |
| Background removal/object isolation | Local segmentation model; preserve alpha and source version |
| Upscaling | Local ESRGAN component; record scale and measured output dimensions |
| Outpainting | Canvas expansion plus inpainting adapter; preserve source bounds and mask |
| Orthographic/game/Meshy references | Prompt presets and export profiles; never claim geometrical consistency from a single diffusion prompt |

ControlNet composition/pose and IP-Adapter style paths are implemented behind
optional hash-pinned components. Composition creates a local Sobel edge guide.
Pose conditioning accepts a prepared pose map; an automatic pose detector is not
installed. Style requires both IP-Adapter and its compatible CLIP vision encoder.
The native Advanced panel imports these local components. Their compatibility
is checked by the backend at generation; missing components keep their roles
unavailable. `python tools/image_setup.py components` performs optional initial
online acquisition of pinned SD 1.5 components and records their provenance. Diffusers ControlNet tensor names are losslessly
converted to the original SD 1.5 ControlNet layout required by the pinned engine;
the source file and tensor bytes are preserved, and both hashes are recorded.
The native importer rejects incompatible ControlNet layouts before activation.

The mask path is implemented with a paintable or imported black-and-white mask.
The owner broker composites the generated region over the preserved reference;
black-mask pixels retain exact reference RGBA values at matching dimensions, and
soft edges are blended. Aspect changes center-crop and bilinearly resize the
reference. The raw backend PNG is retained alongside the final composited version.
PNG decoding, dimensions and decoded allocations are bounded. Device acceptance
is recorded separately. Remaining extension adapters are design
contracts, not implemented features. The UI explicitly marks transparency,
background removal,
upscaling, outpainting and consistent character references unavailable.

## Evidence scope

`tests/images.py` exercises import, persistence, deduplication, traversal rejection,
tamper rejection and preservation in synthetic data. `tests/images_ui.mjs`
exercises conversation routing, reference retention, comparison, PNG download and
axe accessibility in headless Edge with mocked IPC. These checks are included in
the offline release pipeline. They do not prove native generation or clipboard
behavior. Actual generation logs and sampled GPU counters are retained by the
device-acceptance harness. Job peak memory is process accounting, not total system
or combined GPU memory. Native workflow and restart evidence must be recorded
separately before the primary objective can be declared complete.
