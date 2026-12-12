import os
from pathlib import Path
import sqlite3
import tempfile
import unittest

from scripts.b20 import extract_t01_fixtures as replay


class ControlMappingTests(unittest.TestCase):
    case = {'request_id': 'synthetic', 'observed_atoms': 1, 'observed_concepts': 1, 'observed_evidence': 2}

    @staticmethod
    def records(prefix):
        return {
            'atoms': {'a1': {'atom_id': prefix + 'atom', 'concept_ids': [prefix + 'concept'],
                             'evidence_links': [{'evidence_id': prefix + 'right'}], 'measurement': None}},
            'concepts': {'c1': {'concept_id': prefix + 'concept'}},
            'evidence': {'e1': {'evidence_id': prefix + 'left', 'start_byte': 0},
                         'e2': {'evidence_id': prefix + 'right', 'start_byte': 4}},
        }

    def test_local_ids_resolve_fresh_persistent_ids_independent_of_row_order(self):
        current = self.records('new-')
        current['evidence'] = dict(reversed(current['evidence'].items()))
        replay.compare_control(self.records('old-'), current, self.case)

    def test_same_counts_do_not_mask_a_replaced_local_id(self):
        current = self.records('new-')
        current['atoms']['replaced'] = current['atoms'].pop('a1')
        with self.assertRaisesRegex(ValueError, 'local IDs'):
            replay.compare_control(self.records('old-'), current, self.case)

    def test_duplicate_persistent_ids_are_not_a_bijection(self):
        current = self.records('new-')
        current['evidence']['e1']['evidence_id'] = 'new-right'
        with self.assertRaisesRegex(ValueError, 'persistent IDs'):
            replay.compare_control(self.records('old-'), current, self.case)

    def test_same_ids_do_not_mask_a_redirected_link_or_changed_measurement(self):
        for field, value in [('evidence_links', [{'evidence_id': 'new-left'}]), ('measurement', 3)]:
            with self.subTest(field=field):
                current = self.records('new-')
                current['atoms']['a1'][field] = value
                with self.assertRaisesRegex(ValueError, 'candidate mismatch'):
                    replay.compare_control(self.records('old-'), current, self.case)


@unittest.skipUnless(os.name == 'posix' and Path('/tmp').resolve() == Path('/tmp'), 'WSL fixture isolation')
class IsolationTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory(prefix='noetome-b20-', dir='/tmp')
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def test_private_empty_directory_only(self):
        replay.private_directory(self.root)
        with self.assertRaises(ValueError):
            replay.private_directory(replay.REPO)
        self.root.chmod(0o755)
        with self.assertRaises(ValueError):
            replay.private_directory(self.root)
        self.root.chmod(0o700)
        (self.root / 'existing').touch()
        with self.assertRaises(ValueError):
            replay.private_directory(self.root)

    def test_missing_or_changed_response_cannot_become_a_timeout(self):
        response = self.root / 'response.bin'
        empty = replay.digest(b'')
        with self.assertRaises(FileNotFoundError):
            replay.pinned(response, empty, 128)
        response.touch()
        self.assertEqual(replay.pinned(response, empty, 128), b'')
        response.write_bytes(b'changed')
        with self.assertRaises(ValueError):
            replay.pinned(response, empty, 128)
        with self.assertRaises(ValueError):
            replay.pinned(response, replay.digest(b'changed'), 4)
        link = self.root / 'link'
        link.symlink_to(response)
        with self.assertRaises(ValueError):
            replay.pinned(link, replay.digest(b'changed'), 128)

    def test_readonly_rejects_updates_and_unmerged_wal(self):
        path = self.root / 'synthetic.sqlite'
        database = sqlite3.connect(path)
        database.execute('CREATE TABLE ids(id INTEGER)')
        database.close()
        with replay.readonly(path) as connection:
            with self.assertRaises(sqlite3.OperationalError):
                connection.execute('INSERT INTO ids VALUES(1)')
        self.assertEqual(list(self.root.iterdir()), [path])
        (self.root / 'synthetic.sqlite-wal').write_bytes(b'pending')
        with self.assertRaisesRegex(ValueError, 'pending changes'):
            replay.readonly(path)
