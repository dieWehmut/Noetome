import json
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULE = ROOT / "apps/desktop/src/guideFilename.ts"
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


class GuideFilenameTest(unittest.TestCase):
    def test_pdf_name_extracts_windows_and_linux_basenames(self):
        cases = [
            (r"C:\Users\student\资料\第一章.PDF", "第一章.PDF"),
            ("C:/Users/student/notes.pdf", "notes.pdf"),
            ("/home/student/books/第二章.pdf", "第二章.pdf"),
            (r"\\server\share\final.v2.PDF", "final.v2.PDF"),
            ("../../secret.pdf", "secret.pdf"),
            ("chapter3.pdf", "chapter3.pdf"),
        ]
        for path, expected in cases:
            with self.subTest(path=path):
                self.assertEqual(call("pdfName", path), {"ok": True, "value": expected})

    def test_project_suggestion_sanitizes_pdf_names(self):
        cases = [
            (r"C:\docs\我的论文.PDF", "我的论文"),
            ("/tmp/Report.PdF", "Report"),
            ("/tmp/lesson.txt", "lesson.txt"),
            ('/tmp/bad<>:"|?*name.pdf', "badname"),
            ("/tmp/line\nbreak\ttab\x01.pdf", "linebreaktab"),
            (r"C:\docs\???###.pdf", "我的学习项目"),
            ("/tmp/.pdf", "我的学习项目"),
        ]
        for path, expected in cases:
            with self.subTest(path=path):
                self.assertEqual(call("projectSuggestion", path), {"ok": True, "value": expected})

    def test_project_suggestion_renames_windows_device_names(self):
        devices = ("CON", "prn", "AUX", "nul", "COM1", "LPT9")
        reserved = {name.upper() for name in devices}
        for name in devices:
            with self.subTest(name=name):
                result = call("projectSuggestion", rf"C:\docs\{name}.pdf")
                self.assertTrue(result["ok"], result)
                value = result["value"]
                self.assertTrue(value)
                self.assertNotIn(value.upper().split(".")[0], reserved)
                self.assertNotIn("/", value)
                self.assertNotIn("\\", value)

    def test_project_suggestion_limits_unicode_code_points(self):
        self.assertEqual(
            call("projectSuggestion", "/tmp/" + "学" * 45 + ".pdf"),
            {"ok": True, "value": "学" * 40},
        )
        self.assertEqual(
            call("projectSuggestion", "/tmp/" + "😀" * 45 + ".pdf"),
            {"ok": True, "value": "😀" * 40},
        )

    def test_project_suggestion_blocks_path_injection(self):
        cases = [
            (r"C:\docs\..\..\secret\report.pdf", "report"),
            ("/tmp/../private/notes.pdf", "notes"),
        ]
        for path, expected in cases:
            with self.subTest(path=path):
                result = call("projectSuggestion", path)
                self.assertEqual(result, {"ok": True, "value": expected})
                self.assertNotIn("..", result["value"])
                self.assertNotIn("/", result["value"])
                self.assertNotIn("\\", result["value"])

        result = call("projectSuggestion", r"..\..\CON.pdf")
        self.assertTrue(result["ok"], result)
        value = result["value"]
        self.assertNotIn("..", value)
        self.assertNotIn("\\", value)
        self.assertNotEqual(value.upper().split(".")[0], "CON")

    def test_export_suggestion_uses_uuid_prefix_or_fallback(self):
        run_id = "123e4567-e89b-42d3-a456-426614174000"
        self.assertEqual(
            call("exportSuggestion", "/tmp/我的论文.PDF", run_id),
            {"ok": True, "value": "我的论文 · 学习草稿-123e4567"},
        )
        for bad_id in (
            "",
            "not-a-uuid",
            "123e4567-e89b-42d3-a456",
            "123e4567-e89b-42d3-a456-426614174000/../../x",
            "../123e4567-e89b-42d3-a456-426614174000",
        ):
            with self.subTest(run_id=bad_id):
                self.assertEqual(
                    call("exportSuggestion", "/tmp/我的论文.pdf", bad_id),
                    {"ok": True, "value": "我的论文 · 学习草稿-新任务"},
                )

    def test_export_suggestion_blocks_path_injection(self):
        run_id = "123e4567-e89b-42d3-a456-426614174000"
        result = call("exportSuggestion", r"..\..\CON.pdf", run_id)
        self.assertTrue(result["ok"], result)
        project, sep, suffix = result["value"].partition(" · 学习草稿-")
        self.assertEqual(sep, " · 学习草稿-")
        self.assertEqual(suffix, "123e4567")
        self.assertNotIn("..", project)
        self.assertNotIn("/", project)
        self.assertNotIn("\\", project)
        self.assertNotEqual(project.upper().split(".")[0], "CON")
        self.assertEqual(
            call("exportSuggestion", r"C:\docs\???###.pdf", run_id),
            {"ok": True, "value": "我的学习项目 · 学习草稿-123e4567"},
        )
