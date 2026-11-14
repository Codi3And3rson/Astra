"""Explicit online acquisition for isolated architecture acceptance; never daily assets.

Resolve immutable revisions and publisher LFS hashes, retain provenance, then
stream to a partial file and verify before installation. No inference downloads.
"""
import hashlib
import json
import urllib.request
from pathlib import Path

DEST = Path.home() / 'AstraLocal/image-validation/architectures'
CATALOG = Path(__file__).resolve().parents[1] / 'protocols/image-architectures.json'
MODELS = json.loads(CATALOG.read_text(encoding='utf-8'))

def acquire():
    DEST.mkdir(parents=True, exist_ok=True)
    catalog = DEST / 'sources.json'
    sources = MODELS
    catalog.write_text(json.dumps(sources, indent=2), encoding='utf-8')
    for name in sources:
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
