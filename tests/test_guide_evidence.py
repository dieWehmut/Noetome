import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/guideEvidence.ts"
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

PAGE_TEXT = "\ufeff开头🌸引文：证据甲。重复：证据甲。尾巴"

def make_case():
    result = {
        "evidence": {
            "evidence_id": "ev-1", "source_id": "src-1", "page_number": 2,
            "start_byte": 22, "end_byte": 31, "quote": "证据甲", "page_sha256": "a" * 64,
        },
        "page": {"page_number": 2, "text": PAGE_TEXT},
    }
    run = {"sources": [{
        "source_id": "src-1", "display_name": "合成教材.pdf", "physical_pages": 10,
        "page_ranges": [{"start_page": 1, "end_page": 5}],
    }]}
    return result, run, "ev-1"

def passage(result, run, expected_id="ev-1"):
    return call("passageFor", result, run, expected_id)

class GuideEvidenceTest(unittest.TestCase):
    def test_returns_exact_context_with_bom_emoji_and_repeated_quote(self):
        result, run, expected_id = make_case()
        expected = {
            "before": "\ufeff开头🌸引文：", "quote": "证据甲", "after": "。重复：证据甲。尾巴",
            "page": 2, "name": "合成教材.pdf", "start": 22, "end": 31,
        }
        self.assertEqual(passage(result, run, expected_id), {"ok": True, "value": expected})
        result["evidence"].update(start_byte=43, end_byte=52)
        expected.update(before="\ufeff开头🌸引文：证据甲。重复：", after="。尾巴", start=43, end=52)
        self.assertEqual(passage(result, run, expected_id), {"ok": True, "value": expected})

    def test_rejects_changed_or_missing_pdf_fingerprint_even_when_quote_is_identical(self):
        result, run, expected_id = make_case()
        run["sources"][0]["source_sha256"] = "b" * 64
        for digest in [None, "", "b" * 63, "a" * 64, "g" * 64]:
            with self.subTest(fingerprint=digest):
                result["evidence"]["source_sha256"] = digest
                self.assertEqual(passage(result, run, expected_id),
                                {"ok": False, "error": "证据与任务的原件校验值不一致，请检查来源版本。"})
        result["evidence"]["source_sha256"] = "B" * 64
        self.assertEqual(passage(result, run, expected_id)["value"]["quote"], "证据甲")

    def test_rejects_offsets_splitting_multibyte_characters(self):
        cases = [(22, 26, "证据甲"), (23, 31, "证据甲"), (9, 12, "🌸"), (10, 19, "🌸引文")]
        for start, end, quote in cases:
            with self.subTest(start=start, end=end, quote=quote):
                result, run, expected_id = make_case()
                result["evidence"].update(start_byte=start, end_byte=end, quote=quote)
                self.assertEqual(
                    passage(result, run, expected_id),
                    {"ok": False, "error": "引文位置落在文字中间，无法准确读取。"},
                )

    def test_rejects_fake_ids_and_bad_quotes(self):
        id_cases = [
            ("ev-2", "ev-1", "证据编号与当前条目不一致。"),
            ("", "ev-1", "证据编号为空，无法定位原文。"),
            ("ev-1", "", "证据编号与当前条目不一致。"),
            ("ev-1", "   ", "证据编号与当前条目不一致。"),
        ]
        for evidence_id, expected_id, error in id_cases:
            with self.subTest(evidence_id=evidence_id, expected_id=expected_id):
                result, run, _ = make_case()
                result["evidence"]["evidence_id"] = evidence_id
                self.assertEqual(passage(result, run, expected_id), {"ok": False, "error": error})
        for quote, error in [
            ("", "引文内容缺失，无法定位原文。"),
            ("证据乙", "引文与原文内容不一致，无法定位原文。"),
        ]:
            with self.subTest(quote=quote):
                result, run, expected_id = make_case()
                result["evidence"]["quote"] = quote
                self.assertEqual(passage(result, run, expected_id), {"ok": False, "error": error})

    def test_rejects_unknown_source_and_bad_page_scope(self):
        result, run, expected_id = make_case()
        result["evidence"]["source_id"] = "src-404"
        self.assertEqual(
            passage(result, run, expected_id),
            {"ok": False, "error": "找不到该证据对应的来源文件。"},
        )
        result, run, expected_id = make_case()
        result["page"]["source_id"] = "src-2"
        self.assertEqual(
            passage(result, run, expected_id),
            {"ok": False, "error": "证据页面与来源文件不一致。"},
        )
        page_cases = [
            (0, 0, "证据页码无效，无法定位原文。"),
            (-1, -1, "证据页码无效，无法定位原文。"),
            (1.5, 1.5, "证据页码无效，无法定位原文。"),
            (2**53, 2**53, "证据页码无效，无法定位原文。"),
            (3, 2, "证据页码与原文页面不一致。"),
            (11, 11, "证据页码超出该来源的总页数。"),
            (6, 6, "证据页码不在该来源的选定页范围内。"),
        ]
        for evidence_page, page_page, error in page_cases:
            with self.subTest(evidence_page=evidence_page, page_page=page_page):
                result, run, expected_id = make_case()
                result["evidence"]["page_number"] = evidence_page
                result["page"]["page_number"] = page_page
                self.assertEqual(passage(result, run, expected_id), {"ok": False, "error": error})
