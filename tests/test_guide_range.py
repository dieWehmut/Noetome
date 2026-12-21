import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/guideRange.ts"
_JS = """import {readFileSync} from "node:fs"; import {pathToFileURL} from "node:url";
const mod = await import(pathToFileURL(process.argv[1]).href);
const {fn, args} = JSON.parse(readFileSync(0, "utf8"));
try { process.stdout.write(JSON.stringify({ok: true, value: mod[fn](...args)})); }
catch (error) { process.stdout.write(JSON.stringify({ok: false, error: String(error?.message ?? error)})); }"""

def call(fn, *args):
    cmd = ["node", "--experimental-strip-types", "--input-type=module", "-e", _JS, str(MODULE)]
    data = json.dumps({"fn": fn, "args": list(args)}, ensure_ascii=False)
    proc = subprocess.run(cmd, cwd=ROOT, input=data, encoding="utf-8", capture_output=True, timeout=20)
    if proc.returncode:
        raise AssertionError(proc.stderr or proc.stdout)
    return json.loads(proc.stdout)

class GuideRangeTest(unittest.TestCase):
    def test_recreate_is_bound_to_unchanged_source_and_explicit_pages(self):
        current = {"source_id": "book", "content_sha256": "a"*64, "page_count":9, "status":"needs_review"}
        pages = [{"start_page":2, "end_page":2}, {"start_page":6, "end_page":7}]
        original = {"source_id":"book", "source_sha256":"a"*64, "physical_pages":9,
                    "scope_schema_version":1, "page_ranges":pages}
        run = {"sources":[original], "physical_pages":9, "selected_pages":3, "out_of_scope_pages":6}
        def copy(record, sources):
            result = call("copyRunScope", record, sources)
            self.assertTrue(result["ok"])
            return result["value"]
        self.assertEqual(copy(run,[current])["sources"], [{"source_id":"book", "page_ranges":pages}])
        for override in ({"content_sha256":"b"*64},{"status":"running"},{"page_count":10}):
            self.assertIsNone(copy(run,[{**current,**override}]))
        self.assertIsNone(copy(run,[current,current]))
        self.assertIsNone(copy({**run,"selected_pages":4},[current]))
        for value in ([], None, [{"start_page":8,"end_page":10}], [pages[0]]*3):
            self.assertIsNone(copy({**run,"sources":[{**original,"page_ranges":value}]},[current]))

    def test_normalizes_sorts_and_counts(self):
        ranges = [{"start_page": 1, "end_page": 3}, {"start_page": 7, "end_page": 7}]
        scope = {"schema_version": 1, "sources": [{"source_id": "src-1", "page_ranges": ranges}]}
        expected = {"ok": True, "value": {"scope": scope, "pages": 4, "label": "1–3、7"}}
        self.assertEqual(call("guideScope", "src-1", 10, "7，1-3"), expected)

    def test_rejects_invalid_scopes(self):
        cases = [
            ("", 10, "1"), ("s", 10, ""), ("s", 10, "11"), ("s", 10, "1-3,2-4"),
            ("s", 10, "-1"), ("s", 10, "1.5"), ("s", 10, "0"),
            ("s", 10, "9007199254740992"), ("s", 0, "1"), ("s", -1, "1"),
            ("s", 1.5, "1"), ("s", 2**53, "1"),
        ]
        for source, total, raw in cases:
            with self.subTest(total=total, raw=raw):
                self.assertFalse(call("guideScope", source, total, raw)["ok"])

    def test_default_range(self):
        self.assertEqual(call("defaultRange", 1), {"ok": True, "value": "1"})
        default = call("defaultRange", 10)
        self.assertTrue(default["ok"])
        scope = call("guideScope", "s", 10, default["value"])
        self.assertTrue(scope["ok"])
        self.assertEqual((scope["value"]["pages"], scope["value"]["label"]), (5, "1–5"))
        for total in (0, -1, 1.5, 2**53):
            with self.subTest(total=total):
                self.assertEqual(call("defaultRange", total), {"ok": True, "value": ""})

    def test_reopening_preserves_selection_without_inventing_whole_book(self):
        run = {"sources": [{"source_id": "A", "physical_pages": 90}], "selected_pages": 5}
        self.assertEqual(call("runRange", run)["value"], "已选 5 页")
        run["sources"][0]["page_ranges"] = [{"start_page": 16, "end_page": 20}]
        self.assertEqual(call("runRange", run)["value"], "16–20")
