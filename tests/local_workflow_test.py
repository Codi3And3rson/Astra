"""Release-controller negative tests; no daily runtime access."""
import importlib.util
import json
from pathlib import Path
import sqlite3
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('workflow', Path(__file__).parents[1] / 'tools/local_workflow.py')
w = importlib.util.module_from_spec(spec)
spec.loader.exec_module(w)

class ControllerTests(unittest.TestCase):
    def test_pair_and_evidence_tampering_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp)
            for name in w.EXES:
                (p / name).write_bytes(name.encode())
            files = {name: w.digest(p / name) for name in w.EXES}
            v = {'commit': 'test', 'files': files, 'schema': {'version': 1, 'sha256': 'schema'}}
            w.atomic(p / 'verification.json', v)
            m = dict(v, format=1, status='verified', verification_sha256=w.digest(p / 'verification.json'))
            w.atomic(p / 'release.json', m)
            w.verify_release(p)
            (p / w.EXES[2]).write_bytes(b'different frontend')
            with self.assertRaisesRegex(RuntimeError, 'changed'):
                w.verify_release(p)
            (p / w.EXES[2]).write_bytes(w.EXES[2].encode())
            w.atomic(p / 'verification.json', dict(v, commit='different'))
            with self.assertRaisesRegex(RuntimeError, 'evidence changed'):
                w.verify_release(p)

    def test_lifetime_lock_blocks_concurrent_maintenance(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'lease.lock'
            with w.exclusive(path):
                with self.assertRaisesRegex(RuntimeError, 'Close it'):
                    with w.exclusive(path):
                        self.fail('Second writer acquired lease')
            with w.exclusive(path):
                pass

    def test_sqlite_backup_includes_wal_and_does_not_rewind_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'source'
            root.mkdir()
            with w.database(root / 'state.sqlite') as db:
                db.execute('PRAGMA journal_mode=WAL')
                db.execute('CREATE TABLE notes(content TEXT)')
                db.execute("INSERT INTO notes VALUES('preserve')")
                db.commit()
                w.backup_data(root, Path(tmp) / 'snapshot')
                db.execute("INSERT INTO notes VALUES('new note')")
                db.commit()
                self.assertEqual(db.execute('SELECT count(*) FROM notes').fetchone()[0], 2)
            with w.database(Path(tmp) / 'snapshot/state.sqlite') as db:
                self.assertEqual(db.execute('SELECT content FROM notes').fetchall(), [('preserve',)])

    def test_schema_changes_are_distinguished(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with w.database(root / 'state.sqlite') as db:
                db.execute('CREATE TABLE notes(content TEXT)')
            before = w.schema(root)
            with w.database(root / 'state.sqlite') as db:
                db.execute('ALTER TABLE notes ADD COLUMN revision INTEGER')
            self.assertNotEqual(before, w.schema(root))

    def test_path_escape_is_rejected(self):
        for name in ('../data', '..', 'C:\\data', 'release/other', ''):
            with self.assertRaises(RuntimeError):
                w.release_path(name)

    def test_incompatible_promotion_preserves_pointer_and_data(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(w, 'HOME', Path(tmp)):
            w.atomic(w.HOME / 'state.json', {'current': 'old', 'previous': 'older'})
            root = w.HOME / 'data/.runtime'
            root.mkdir(parents=True)
            with w.database(root / 'state.sqlite') as db:
                db.execute('CREATE TABLE notes(content TEXT)')
                db.execute("INSERT INTO notes VALUES('must survive')")
            before = (w.HOME / 'state.json').read_bytes()
            old = w.schema(root)
            with patch.object(w, 'verify_release', side_effect=[{'schema': {'sha256': 'new'}}, {'schema': old}]):
                with self.assertRaisesRegex(RuntimeError, 'Schema incompatible'):
                    w.transition('new')
            self.assertEqual((w.HOME / 'state.json').read_bytes(), before)
            self.assertFalse((w.HOME / 'transition.json').exists())
            with w.database(root / 'state.sqlite') as db:
                self.assertEqual(db.execute('SELECT content FROM notes').fetchone()[0], 'must survive')

    def test_interrupted_transition_blocks_launch_before_execution(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(w, 'HOME', Path(tmp)):
            w.atomic(w.HOME / 'transition.json', {'from': 'old', 'to': 'new'})
            with patch.object(w.subprocess, 'run') as child:
                with self.assertRaisesRegex(RuntimeError, 'Interrupted transition'):
                    w.launch()
                child.assert_not_called()

if __name__ == '__main__':
    unittest.main()
