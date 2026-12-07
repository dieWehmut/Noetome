import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch


SOURCE = Path(__file__).resolve().parents[1] / 'scripts/verify_pdf_source.py'
SPEC = importlib.util.spec_from_file_location('verify_pdf_source', SOURCE)
AUDIT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(AUDIT)


class InstalledMissingRuntimeTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.root = Path(self.temporary.name)
        self.install = self.root / 'install'
        self.install.mkdir()
        (self.install / 'noetome.exe').write_bytes(b'not-a-product-cli; unit fixture only')
        (self.install / 'vcruntime140.dll').write_bytes(b'unit fixture DLL')
        (self.install / 'pdf-python').mkdir()
        (self.install / 'pdf-python/python.exe').write_bytes(b'unit fixture runtime')
        rows = []
        for name in ('noetome.exe', 'vcruntime140.dll', 'pdf-python/python.exe'):
            data = (self.install / name).read_bytes()
            rows.append({'path': name, 'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(), 'source': 'unit fixture'})
        for name in ('noetome-desktop.exe', 'uninstall.exe'):
            (self.install / name).write_bytes(b'official installer extra; unit fixture')
        self.commit = 'c45c6be1364dc0d7c4042909b0ce75e41132bf6d'
        manifest = {'source_commit': self.commit, 'files': rows}
        (self.install / 'payload-manifest.json').write_text(json.dumps(manifest), encoding='utf-8')
        digest = hashlib.sha256((self.install / 'payload-manifest.json').read_bytes()).hexdigest()
        (self.install / 'payload-manifest.sha256').write_bytes((digest + '\n').encode('ascii'))
        self.fixtures = self.root / 'fixtures/pdf-text-v1'
        self.fixtures.mkdir(parents=True)
        (self.fixtures / 'expected.json').write_text(json.dumps({'schema_version': 1, 'producer': 'authoring_fixture', 'cases': {}}), encoding='utf-8')
        self.audit_root = self.root / 'new-audit-root'
        self.audit_root.mkdir()
        with patch.dict(AUDIT.os.environ, {'NOETOME_PDF_PYTHON': str(self.install / 'pdf-python/python.exe')}):
            self.verifier = AUDIT.Verifier(self.audit_root, self.install / 'noetome.exe', self.root)

    def tearDown(self):
        self.temporary.cleanup()

    def test_only_audit_owned_copy_runs_without_runtime(self):
        def output(command, **kwargs):
            binary = Path(command[0])
            self.assertEqual(binary.parent.parent, self.audit_root / 'isolated-missing-runtime-cli')
            self.assertEqual(binary.name, 'noetome.exe')
            self.assertFalse((binary.parent / 'pdf-python').exists())
            self.assertNotIn('NOETOME_PDF_PYTHON', kwargs['env'])
            return subprocess.CompletedProcess(command, 3, json.dumps({'error': {'code': 'PDF_RUNTIME'}}).encode(), b'PDF_RUNTIME')
        before = AUDIT.snapshot(self.install)
        with patch.object(AUDIT.subprocess, 'run', side_effect=output):
            record = self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
        self.assertEqual(record['error']['code'], 'PDF_RUNTIME')
        self.assertEqual(self.verifier.facts['calls'][-1]['exit_code'], 3)
        self.assertEqual(AUDIT.snapshot(self.install), before)
        self.assertEqual(self.verifier.binary, self.install / 'noetome.exe')

    def test_repeated_isolation_uses_fresh_audit_owned_copies(self):
        result = subprocess.CompletedProcess([], 3, json.dumps({'error': {'code': 'PDF_RUNTIME'}}).encode(), b'PDF_RUNTIME')
        with patch.object(AUDIT.subprocess, 'run', return_value=result):
            self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
            self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
        binaries = [Path(call['argv'][0]) for call in self.verifier.facts['calls']]
        self.assertTrue(all(call['runtime_negative']['mode'] == 'audit_owned_real_cli_copy_without_sibling_runtime' for call in self.verifier.facts['calls']))
        self.assertNotEqual(binaries[0], binaries[1])
        for binary in binaries:
            self.assertEqual(binary.parent.parent, self.audit_root / 'isolated-missing-runtime-cli')
            self.assertFalse((binary.parent / 'pdf-python').exists())
            self.assertTrue(binary.is_file())

    def test_development_binary_keeps_pinned_environment_contract_and_refuses_unprovenanced_runtime(self):
        binary = self.root / 'development/noetome.exe'
        binary.parent.mkdir()
        binary.write_bytes(b'development-cli')
        (self.root / 'development-audit').mkdir()
        with patch.dict(AUDIT.os.environ, {'NOETOME_PDF_PYTHON': str(self.install / 'pdf-python/python.exe')}):
            verifier = AUDIT.Verifier(self.root / 'development-audit', binary, self.root)
        (binary.parent / 'pdf-python/python.exe').parent.mkdir()
        (binary.parent / 'pdf-python/python.exe').write_bytes(b'development-runtime')
        with self.assertRaisesRegex(AssertionError, 'Sibling runtime without payload provenance'):
            verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
        with patch.object(verifier, 'execute', return_value={'exit_code': 3}) as execute:
            verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False)
        execute.assert_called_once()
        self.assertIsNone(execute.call_args.kwargs['runtime_provenance'])

    def test_non_runtime_exit_three_is_not_rewritten(self):
        result = subprocess.CompletedProcess([], 3, json.dumps({'error': {'code': 'PDF_ADAPTER'}}).encode(), b'PDF_ADAPTER')
        with patch.object(AUDIT.subprocess, 'run', return_value=result):
            with self.assertRaisesRegex(AssertionError, 'PDF_ADAPTER'):
                self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)

    def test_changed_installation_fails_before_running_a_copy(self):
        (self.install / 'pdf-python/python.exe').write_bytes(b'changed')
        with patch.object(AUDIT.subprocess, 'run') as run:
            with self.assertRaisesRegex(AssertionError, 'pdf-python/python.exe'):
                self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
        run.assert_not_called()

    def test_unexpected_installed_file_is_rejected(self):
        (self.install / 'unexpected.txt').write_text('changed', encoding='utf-8')
        with patch.object(AUDIT.subprocess, 'run') as run:
            with self.assertRaisesRegex(AssertionError, 'inventory'):
                self.verifier.call('source', 'import', self.root / 'project', self.root / 'input.pdf', expected=3, runtime=False, isolated=True)
        run.assert_not_called()


if __name__ == '__main__':
    unittest.main()
