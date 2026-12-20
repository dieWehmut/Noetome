import copy
import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODEL = ROOT / "apps/desktop/src/ReaderModel.ts"
SHA = dict(manifest="a" * 64, digest="b" * 64, source="c" * 64, page="d" * 64)
PREFIX, QUOTE, SUFFIX = "甲：", "风险一", "；乙：风险二"
ORIGINAL = PREFIX + QUOTE + SUFFIX
START = len(PREFIX.encode("utf-8"))
END = START + len(QUOTE.encode("utf-8"))
PROOF = dict(id="e-" + "3" * 24, role="supports", start=START, end=END,
             before=PREFIX, quote=QUOTE, after=SUFFIX)
BLOCK = dict(id="c-" + "2" * 24, name="风险一", kind=None, parallel=False,
             detail="甲涉及风险一。", conditions=[], quantity=None, run="run-1", page=1,
             page_sha256=SHA["page"], original=ORIGINAL, proofs=[PROOF])
READER = {
    "version": 1, "job": "job-1", "revision": 6, "human_review": "pending",
    "manifest": SHA["manifest"], "digest": SHA["digest"], "parallel": [],
    "sources": [{"run": "run-1", "name": "合成教材.md", "sha256": SHA["source"]}],
    "topics": [{"id": BLOCK["id"], "title": "风险概念", "file": "合成教材.md",
                "after": [], "groups": [{"title": "风险组", "blocks": [BLOCK]}]}],
    "pages": [{"page": 1, "counts": {"body": 1, "risks": [], "failed": 0,
                                     "rejected": 0, "missing_receipts": 0}}],
}
CHECK = {"human_review": "pending", "mode": "offline_unverified", "files": 6,
         "links": 9, "concepts": 1, "revision": 6, "isolated": 0, "covered": 1,
         "total": 1, "partial": 0, "evidence": 1}
EXPECTED = {"session": "session-1", "job": "job-1", "revision": 6,
            "digest": SHA["digest"], "parallel": [], "output": "out-1"}
VALUE = {"session": "session-1", "output": "out-1", "check": CHECK, "reader": READER}

_JS = """import {readFileSync} from "node:fs"; import {pathToFileURL} from "node:url";
const {readDocument} = await import(pathToFileURL(process.argv[1]).href);
const {value, expected} = JSON.parse(readFileSync(0, "utf8"));
try { process.stdout.write(JSON.stringify({ok: true, reader: readDocument(value, expected)})); }
catch (error) { process.stdout.write(JSON.stringify({ok: false, error: String(error?.message ?? error)})); }"""

def run_reader(value, expected):
    cmd = ["node", "--experimental-strip-types", "--input-type=module", "-e", _JS, str(MODEL)]
    data = json.dumps({"value": value, "expected": expected}, ensure_ascii=False)
    proc = subprocess.run(cmd, cwd=ROOT, input=data, encoding="utf-8", capture_output=True, timeout=20)
    if proc.returncode:
        raise AssertionError(proc.stderr or proc.stdout)
    return json.loads(proc.stdout)

def set_at(obj, path, val):
    for key in path[:-1]:
        obj = obj[key]
    obj[path[-1]] = val

class StudyReaderTest(unittest.TestCase):
    def test_valid_chinese_utf8_bytes(self):
        raw = ORIGINAL.encode("utf-8")
        self.assertEqual(raw[START:END].decode("utf-8"), QUOTE)
        self.assertNotEqual(ORIGINAL[START:END], QUOTE)
        result = run_reader(VALUE, EXPECTED)
        self.assertTrue(result["ok"], result.get("error"))
        self.assertEqual(result["reader"], READER)

    def reject(self, value, expected=EXPECTED):
        self.assertFalse(run_reader(value, expected)["ok"])

    def test_empty_body_and_wrong_topic_identity(self):
        for field, value in [(["groups", 0, "blocks", 0, "detail"], None),
                             (["id"], "c-" + "1" * 24)]:
            changed = copy.deepcopy(VALUE)
            set_at(changed["reader"]["topics"][0], field, value)
            self.reject(changed)

    def test_bad_ranges_duplicate_block_and_body_count(self):
        for start, end in [(2, 5), (START, END - 1), (START, 34), (START + 1, END + 1), (START - 1, END - 1)]:
            value = copy.deepcopy(VALUE)
            proof = value["reader"]["topics"][0]["groups"][0]["blocks"][0]["proofs"][0]
            proof.update(start=start, end=end)
            with self.subTest(start=start, end=end):
                self.reject(value)
        value = copy.deepcopy(VALUE)
        blocks = value["reader"]["topics"][0]["groups"][0]["blocks"]
        dup = copy.deepcopy(blocks[0])
        dup["proofs"][0]["id"] = "e-" + "4" * 24
        blocks.append(dup)
        value["reader"]["pages"][0]["counts"]["body"] = 2
        value["check"]["evidence"] = 2
        self.reject(value)
        value = copy.deepcopy(VALUE)
        set_at(value, ["reader", "pages", 0, "counts", "body"], 2)
        self.reject(value)

    def test_fake_signoff_and_contract_rejections(self):
        cases = [
            ("fake_reader", ["reader", "human_review"], "approved", None, None),
            ("fake_check", ["check", "human_review"], "approved", None, None),
            ("session", ["session"], "session-other", None, None),
            ("version", ["reader", "version"], 2, None, None),
            ("selection", None, None, ["parallel"], [1]),
            ("source_sha", ["reader", "sources", 0, "sha256"], "A" * 64, None, None),
            ("source_run", ["reader", "topics", 0, "groups", 0, "blocks", 0, "run"], "run-missing", None, None),
        ]
        for name, vpath, vval, epath, eval_ in cases:
            value, expected = copy.deepcopy(VALUE), copy.deepcopy(EXPECTED)
            if vpath:
                set_at(value, vpath, vval)
            if epath:
                set_at(expected, epath, eval_)
            with self.subTest(name=name):
                self.reject(value, expected)
