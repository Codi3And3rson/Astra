"""Explicit online acquisition for isolated architecture acceptance; never daily assets.

Resolve immutable revisions and publisher LFS hashes, retain provenance, then
stream to a partial file and verify before installation. No inference downloads.
"""
import hashlib
import json
import urllib.request
from pathlib import Path

DEST = Path.home() / 'AstraLocal/image-validation/architectures'
MODELS = {
    'schnell.gguf': ('leejet/FLUX.1-schnell-gguf', 'flux1-schnell-q4_k.gguf'),
    'dev-Q4_K_M.gguf': ('Eviation/flux-imatrix', 'experimental-from-f16-caesar/flux1-dev-Q4_K_M.gguf'),
    't5-Q4_K_M.gguf': ('city96/t5-v1_1-xxl-encoder-gguf', 't5-v1_1-xxl-encoder-Q4_K_M.gguf'),
    'clip_l.safetensors': ('comfyanonymous/flux_text_encoders', 'clip_l.safetensors'),
    'ae.safetensors': ('Comfy-Org/Lumina_Image_2.0_Repackaged', 'split_files/vae/ae.safetensors'),
    'sdxl.safetensors': ('stabilityai/stable-diffusion-xl-base-1.0', 'sd_xl_base_1.0.safetensors'),
}

def acquire():
    DEST.mkdir(parents=True, exist_ok=True)
    catalog = DEST / 'sources.json'
    sources = json.loads(catalog.read_text()) if catalog.exists() else {}
    for name, (repo, filename) in MODELS.items():
        if name not in sources:
            with urllib.request.urlopen(f'https://huggingface.co/api/models/{repo}?blobs=true', timeout=60) as response:
                model = json.load(response)
            item = next(f for f in model['siblings'] if f['rfilename'] == filename)
            sources[name] = dict(repo=repo, revision=model['sha'], filename=filename,
                                 sha256=item['lfs']['sha256'], size=item['lfs']['size'])
            catalog.write_text(json.dumps(sources, indent=2))
        source = sources[name]
        target = DEST / name
        if target.exists():
            with target.open('rb') as stream:
                if hashlib.file_digest(stream, 'sha256').hexdigest() == source['sha256']:
                    print('Verified cache:', name, flush=True)
                    continue
            raise RuntimeError(f'Existing asset hash mismatch: {target}')
        url = f"https://huggingface.co/{source['repo']}/resolve/{source['revision']}/{source['filename']}"
        partial = target.with_suffix(target.suffix + '.partial')
        print('Downloading:', name, source['size'], flush=True)
        digest = hashlib.sha256()
        count = 0
        with urllib.request.urlopen(url, timeout=120) as response, partial.open('wb') as stream:
            while block := response.read(4 * 1024 * 1024):
                count += len(block)
                if count > source['size']:
                    raise RuntimeError('Download exceeds publisher size')
                digest.update(block)
                stream.write(block)
        if count != source['size'] or digest.hexdigest() != source['sha256']:
            raise RuntimeError(f'Download verification failed: {name}')
        partial.rename(target)
        print('Verified:', name, flush=True)

if __name__ == '__main__':
    acquire()
