"""Harness checks plus opt-in real-CLI synthetic HTTP regression."""
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from types import SimpleNamespace
import unittest
import urllib.request

MODULE = Path(__file__).resolve().parents[1] / "scripts/check_production_compile.py"
spec = importlib.util.spec_from_file_location("check_production_compile", MODULE)
import sys
checker = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = checker
spec.loader.exec_module(checker)


def request_body():
    source = "Authored café text"
    return {"messages": [{"role": "system", "content": "explicit test"}, {"role": "user", "content": json.dumps({"request": {"request_id": "request-test", "binding": {"source_id": "source-test"}, "unit": {"unit_id": "unit-test", "text": source, "evidence_anchor": {"excerpt_start_byte": 7, "excerpt_end_byte": 7 + len(source.encode("utf8")), "excerpt_sha256": checker.sha(source.encode("utf8"))}}, "existing_concepts": []}})}]}


class FakeHttpTests(unittest.TestCase):
    def test_loopback_server_records_exact_request_bytes_and_utf8_anchor(self):
        with tempfile.TemporaryDirectory() as temporary:
            with checker.FakeChat(Path(temporary) / "http") as server:
                body = json.dumps(request_body(), ensure_ascii=False).encode("utf8")
                request = urllib.request.Request(server.endpoint, body, {"Content-Type": "application/json", "Authorization": "Bearer " + checker.FAKE_KEY})
                with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=5) as response:
                    envelope = json.load(response)
                candidate = json.loads(envelope["choices"][0]["message"]["content"])
                self.assertEqual(candidate["request_id"], "request-test")
                self.assertEqual(candidate["evidence"][0]["excerpt_start_byte"], 7)
                self.assertEqual(candidate["evidence"][0]["excerpt_end_byte"], 26)
                self.assertEqual(candidate["evidence"][0]["excerpt_sha256"], checker.sha("Authored café text".encode("utf8")))
                self.assertEqual(candidate["evidence"][0]["quote"], "Authored café text")
                self.assertEqual(server.records[0]["body_sha256"], checker.sha(body))
                self.assertTrue(server.records[0]["auth_valid"])
                self.assertNotIn("Authorization", server.records[0])

    def test_empty_candidates_keep_binding_and_known_usage(self):
        envelope = json.loads(checker.chat_response(request_body(), empty=True))
        candidate = json.loads(envelope["choices"][0]["message"]["content"])
        self.assertEqual(candidate["binding"], {"source_id": "source-test"})
        self.assertEqual((candidate["concepts"], candidate["evidence"], candidate["atoms"]), ([], [], []))
        self.assertEqual(envelope["usage"]["total_tokens"], 150)

    def test_auth_failure_is_real_http_401_on_loopback(self):
        with tempfile.TemporaryDirectory() as temporary:
            with checker.FakeChat(Path(temporary) / "http", mode="auth", fault_at=1) as server:
                request = urllib.request.Request(server.endpoint, json.dumps(request_body()).encode(), {"Authorization": "Bearer " + checker.FAKE_KEY})
                with self.assertRaises(urllib.error.HTTPError) as error:
                    urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request, timeout=5)
                self.assertEqual(error.exception.code, 401)
                self.assertEqual(len(server.records), 1)


class AuthoredPdfTests(unittest.TestCase):
    def test_fault_sequences_keep_the_fifth_and_the_success_between_streaks(self):
        modes = lambda name: [checker.injected_mode(name, index, 2) for index in range(1, 12)]
        self.assertEqual(modes("five_empty"), ["good"] + ["empty"] * 5 + ["good"] * 5)
        self.assertEqual(modes("reset_streak"), ["empty"] * 4 + ["good"] + ["empty"] * 5 + ["good"])
        for name in ("auth", "forbidden", "delay", "empty", "malformed", *checker.SERVICE_ERRORS):
            self.assertEqual(modes(name), ["good", name] + ["good"] * 9)

    def test_error_words_in_candidate_are_not_an_error_envelope(self):
        envelope = json.loads(checker.chat_response(request_body(), error_words=True))
        self.assertNotIn("error", envelope)
        candidate = json.loads(envelope["choices"][0]["message"]["content"])
        self.assertIn("authentication_error", candidate["atoms"][0]["atom"]["content"])
        self.assertEqual(envelope["usage"]["total_tokens"], 150)

    def test_independent_pdf_engine_reads_all_pages_and_accented_source(self):
        try:
            import pypdfium2
        except ImportError:
            self.skipTest("pypdfium2 is not installed in selected test interpreter")
        document = pypdfium2.PdfDocument(checker.authored_pdf(pages=4, lines=10, blank_last=True))
        try:
            self.assertEqual(len(document), 5)
            for index in range(4):
                page = document[index]
                text = page.get_textpage()
                try:
                    extracted = text.get_text_range()
                    self.assertIn(f"Page {index+1} line 10", extracted)
                    self.assertIn("Café", extracted)
                finally:
                    text.close()
                    page.close()
        finally:
            document.close()


class DesktopCompileTests(unittest.TestCase):
    def test_desktop_only_reopens_exhausted_budget_for_matched_recovery(self):
        node = shutil.which("node")
        if not node or int(subprocess.check_output([node, "-p", "process.versions.node.split('.')[0]"])) < 23:
            self.skipTest("Node with TypeScript stripping is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", """
            import assert from 'node:assert/strict';
            import { compileBudgetAllowsWork, compileBlockReason } from './apps/desktop/src/compileTypes.ts';
            const base = {status: 'interrupted', bound_provider: {mode:'local_openai'},
                budget: {remaining_tokens:0, stopped:true, pending_reserved_tokens:2000}};
            assert.ok(compileBlockReason(base));
            assert.equal(compileBudgetAllowsWork(base), false);
            const recovery = {...base, has_recoverable_attempt:true};
            assert.equal(compileBlockReason(recovery), '');
            assert.equal(compileBudgetAllowsWork(recovery), true);
            assert.ok(compileBlockReason({...recovery, status:'cancelled'}));
            assert.ok(compileBlockReason({...recovery, bound_provider:null}));
            assert.ok(compileBlockReason({...recovery, error:{code:'COMPILE_SERVICE_STOP'}}));
            assert.ok(compileBlockReason({...recovery, budget:null}));
            assert.equal(compileBlockReason({...base, budget:{remaining_tokens:1}}), '');
        """], check=True, cwd=MODULE.parents[1], timeout=10)

    def test_r01_worker_exit_after_project_round_trip(self):
        node = shutil.which("node")
        root = MODULE.parents[1]
        if not node or not (root / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", """
            import assert from 'node:assert/strict';
            import { registerHooks } from 'node:module';
            import { act, createElement } from 'react';
            import { createRoot } from 'react-dom/client';
            import { compileBlockReason, isCompileActive } from './apps/desktop/src/compileTypes.ts';
            registerHooks({resolve(name, context, next) {
                return next(['./workbenchTypes', './compileTypes'].includes(name) ? name + '.ts' : name, context);
            }});
            const { default: useCompile } = await import('./apps/desktop/src/useCompile.ts');
            const calls = [], workers = new Map();
            const run = (id) => ({run_id:id, status:'queued', pause_revision:0,
                bound_provider:{mode:'local_openai'}, budget:{remaining_tokens:100}});
            const runs = {A:[run('same'), run('other')], B:[run('same')]};
            async function invoke(command, {project, runId, action, kind, offset, pauseRevision}) {
                const row = runs[project].find(item => item.run_id === runId);
                switch (command) {
                    case 'compile_list': return runs[project];
                    case 'compile_status': return row;
                    case 'compile_query': return {run_id:runId, kind, offset, items:[]};
                    case 'compile_control':
                        assert.equal(action, 'pause');
                        return runs[project][0] = {...row, status:'paused', pause_revision:1};
                    case 'compile_run':
                        calls.push([project, runId, pauseRevision]);
                        return new Promise(resolve => workers.set(project + runId, resolve));
                    default: throw Error(command);
                }
            }
            globalThis.IS_REACT_ACT_ENVIRONMENT = true;
            globalThis.window = {__TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {}, setInterval(){}, clearInterval(){}};
            const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
            let hook;
            function Probe({project}) { hook = useCompile(project); return null; }
            const visit = path => act(async () => { root.render(createElement(Probe, {project:{project_id:path, path}})); });
            const start = id => act(async () => { void hook.start(id); });
            await visit('A');
            await start('same');
            await visit('B');
            assert.deepEqual(hook.runningIds, []);
            await start('same');
            await visit('A');
            await start('other');
            await act(async () => { await hook.control('pause'); });
            await start('same');
            assert.deepEqual(hook.runningIds, ['same','other']);
            assert.equal(calls.length, 3);
            await act(async () => { workers.get('Asame')({...run('same'), status:'cancelled'}); });
            assert.equal(hook.selected.status, 'paused');
            assert.deepEqual(hook.runningIds, ['other']);
            assert.equal(isCompileActive(hook.selected), false);
            assert.equal(compileBlockReason(hook.selected), '');
            await start('same');
            await visit('B');
            assert.deepEqual(hook.runningIds, ['same']);
            await act(async () => { workers.get('Asame')({...run('same'), status:'cancelled'}); });
            await start('same');
            assert.equal(hook.selected.status, 'queued');
            assert.deepEqual(hook.runningIds, ['same']);
            assert.deepEqual(calls, [['A','same',0], ['B','same',0], ['A','other',0], ['A','same',1]]);
            await act(async () => { workers.get('Bsame')(run('same')); workers.get('Aother')(run('other')); });
            assert.deepEqual(hook.runningIds, []);
            await act(async () => { root.unmount(); });
        """], check=True, cwd=root, timeout=10)


class ProductionCompileBlackboxTests(unittest.TestCase):
    @unittest.skipUnless(os.environ.get("NOETOME_TEST_COMPILE_BINARY") and os.environ.get("NOETOME_TEST_COMPILE_PDF_PYTHON"), "Select explicit CLI and pinned PDF Python")
    def test_real_cli_blank_only_zero_requests_and_reexport(self):
        with tempfile.TemporaryDirectory() as temporary:
            harness = checker.Blackbox(Path(os.environ["NOETOME_TEST_COMPILE_BINARY"]), Path(os.environ["NOETOME_TEST_COMPILE_PDF_PYTHON"]), Path(temporary) / "evidence")
            self.addCleanup(harness.cleanup)
            fixture = harness.fixture("blank", SimpleNamespace(endpoint="http://127.0.0.1:1/v1/chat/completions"), pages=0)
            before = harness.status(fixture)
            for revision in (0, 1):
                paused = harness.call("compile", "control", fixture["project"], fixture["run_id"], "pause")
                self.assertEqual(paused["pause_revision"], revision + 1)
                harness.env["NOETOME_COMPILE_PAUSE_REVISION"] = str(revision)
                late = harness.run_cli(fixture)
                self.assertEqual(late, paused)
                self.assertEqual((late["status"], late["prepared_pages"]), ("paused", 0))
            del harness.env["NOETOME_COMPILE_PAUSE_REVISION"]
            final = harness.run_cli(fixture)
            self.assertEqual(final["budget"], before["budget"])
            self.assertEqual((final["blank_pages"], final["pending_ocr_pages"], final["unresolved_pages"], final["units_total"], final["attempts"]), (1, 0, 0, 0, 0))
            self.assertEqual(final["status"], "completed")
            args = ("compile", "export", fixture["project"], fixture["run_id"])
            first = harness.call(*args, fixture["root"] / "first")
            harness.verify_terminal_budget(fixture, first, before["budget"])
            self.assertEqual(first, harness.call(*args, fixture["root"] / "second"))
            page = json.loads((fixture["root"] / "first/.noetome-index/pages.ndjson").read_bytes())
            self.assertEqual([page], harness.query(fixture, "pages"))
            self.assertEqual((page["source_sha256"], page["page_number"], page["status"], page["units_total"]), (fixture["original_sha"], 1, "blank", 0))
            self.assertEqual(page["page_sha256"], harness.db_rows(fixture, "pages")[0]["page_sha256"])

    @unittest.skipUnless(os.environ.get("NOETOME_TEST_COMPILE_BINARY") and os.environ.get("NOETOME_TEST_COMPILE_PDF_PYTHON"), "Select explicit CLI and pinned PDF Python to run synthetic HTTP/CLI blackbox")
    def test_real_cli_entire_synthetic_matrix(self):
        with tempfile.TemporaryDirectory() as temporary:
            harness = checker.Blackbox(Path(os.environ["NOETOME_TEST_COMPILE_BINARY"]), Path(os.environ["NOETOME_TEST_COMPILE_PDF_PYTHON"]), Path(temporary) / "evidence")
            try:
                result = harness.run()
                self.assertTrue(result["all_passed"], json.dumps(result["scenarios"], ensure_ascii=False))
            finally:
                harness.cleanup()


if __name__ == "__main__":
    unittest.main()
