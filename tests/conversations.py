"""Synthetic conversation regression; no model assets or daily runtime access."""
import json
import subprocess
import tempfile
from pathlib import Path

P = Path(__file__).resolve().parents[1]
EXE = P / 'target/debug/adaptive-runtime.exe'
with tempfile.TemporaryDirectory(prefix='astra-conversations-') as directory:
    root = Path(directory) / '.runtime'
    def call(*args, ok=True):
        result = subprocess.run([str(EXE), '--root', str(root), *args], capture_output=True,
                                text=True, encoding='utf-8', timeout=40)
        assert (result.returncode == 0) == ok, (args, result.stdout, result.stderr)
        return json.loads(result.stdout) if ok and result.stdout else result.stderr
    try:
        call('init')
        first = call('conversation-history')['conversation']
        # No isolation enrollment: the request must survive this pre-generation failure.
        original = 'Remember the exact original: café 🦀\nsecond line'
        call('infer', 'failed-turn', original, ok=False)
        history = call('conversation-history')
        assert history['conversation'] == first
        assert [(m['role'], m['content']) for m in history['messages']] == [('user', original)]
        assert call('status') == []
        second = call('conversation-new')['conversation']
        assert second != first and call('conversation-history')['messages'] == []
        call('conversation-select', str(first))
        assert call('conversation-history')['messages'] == history['messages']
        call('conversation-select', '999999', ok=False)
        assert call('conversation-history')['conversation'] == first
        assert len(call('conversation-list')) == 2
        assert call('conversation-history', str(first), '0')['messages'] == history['messages']
    finally:
        if (root / 'state.sqlite').exists():
            call('cleanup-profiles')
print('PASS: exact request retained across broker failure/restarts; sessions isolated and resumable; no task or approval fabricated.')
