"""End-to-end through the selected CLI, with a second, DB-free acceptance path."""

import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from scripts.b20.chapter_links import inspect_links
from scripts.b20.verify_chapter import verify

ROOT = Path(__file__).resolve().parents[1]
DEFAULT = ROOT / "target/debug" / ("noetome.exe" if os.name == "nt" else "noetome")


def run(*args, success=True):
    proc = subprocess.run([os.environ.get("NOETOME_TEST_BINARY", DEFAULT), "draft", *args],
                          capture_output=True, timeout=45)
    if success:
        proc.check_returncode()
        return json.loads(proc.stdout)
    if proc.returncode == 0:
        raise AssertionError("invalid operation accepted")


class ExampleDraftTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        tmp = tempfile.TemporaryDirectory(prefix="noetome-authored-")
        cls.addClassCleanup(tmp.cleanup)
        cls.root = Path(tmp.name)
        for k in ("atlas", "echo", "context"):
            run("example", k, cls.root / k)
            run("export", cls.root / k, cls.root / (k + "-vault"))

    def test_complete_offline_examples(self):
        for key, raw, covered, roots, links in (("atlas", 29, 23, 17, 192), ("echo", 24, 18, 14, 163)):
            with self.subTest(key=key):
                work, vault = self.root / key, self.root / (key + "-vault")
                result = verify(key, vault)
                product = run("verify", work, vault)
                for field in ("covered", "concepts", "isolated", "evidence", "files", "links", "human_review"):
                    self.assertEqual(product[field], result[field], field)
                self.assertEqual((result["raw"], result["covered"], result["concepts"], result["links"]),
                                 (raw, covered, roots, links))
                self.assertEqual((result["failed"], result["isolated"], result["unlocated"]), (1, 5, 1))
                self.assertIsNone(run("next", work))
                self.assertEqual(run("status", work)["forecast"], {"requests": 0, "reserve": 0})
                self.assertEqual(len(run("identities", work)["items"]), raw-1)
                with self.assertRaises(ValueError):
                    verify("echo" if key == "atlas" else "atlas", vault)

    def test_incomplete_scopes_are_isolated_but_known_differences_remain(self):
        work, vault = self.root / "context", self.root / "context-vault"
        result = verify("context", vault)
        product = run("verify", work, vault)
        for field in ("covered", "concepts", "isolated", "evidence", "files", "links", "human_review"):
            self.assertEqual(product[field], result[field], field)
        self.assertEqual((result["raw"], result["covered"], result["concepts"], result["isolated"]),
                         (13, 7, 6, 6))
        self.assertEqual((result["relations"], result["insufficient"], result["conflicts"]), (1, 2, 1))
        self.assertEqual((result["links"], result["blocks"], result["evidence"]), (101, 41, 13))
        self.assertIsNone(run("next", work))
        self.assertEqual(run("status", work)["forecast"], {"requests": 0, "reserve": 0})
        self.assertEqual(len(run("identities", work)["items"]), 13)

    def test_scope_uncertainty_is_not_a_contradiction(self):
        folder = shutil.copytree(self.root / "context-vault", self.root / "context-conflict")
        manifest_path = folder / "对账.json"
        manifest = json.loads(manifest_path.read_bytes())
        missing = "缺证，无法确定适用条件或时期是否相同"
        conflict = "同一条件下说法冲突，双方待核"
        groups = manifest["coordination"]["groups"]
        [false_label] = [member[1:] for _, members in groups for member in members if member[1] == "conflict"]
        affected = set()
        for head, members in groups:
            for member in members:
                if member[1] == "insufficient":
                    affected.update((head, member[0]))
                    member[1:] = false_label
        self.assertEqual(len(affected), 4)
        for index in affected:
            entry = manifest["claims"][index - 1]
            self.assertEqual(entry["result"], {"risk": missing})
            entry["result"] = {"risk": conflict}

        def links():
            return inspect_links({p.name: p.read_text(encoding="utf-8") for p in sorted(folder.glob("*.md"))})

        before = links()
        risk = folder / "风险清单.md"
        text = risk.read_text(encoding="utf-8")
        self.assertEqual((text.count("对照缺证项"), text.count(missing), text.count(conflict)), (4, 4, 2))
        risk.write_bytes(text.replace(missing, conflict).replace("对照缺证项", "对照冲突项").encode())
        manifest["files"][risk.name] = hashlib.sha256(risk.read_bytes()).hexdigest()
        manifest_path.write_bytes(json.dumps(manifest, ensure_ascii=False, separators=(",", ":")).encode())
        self.assertEqual(links(), before)
        with self.assertRaises(ValueError):
            verify("context", folder)
        run("verify", self.root / "context", folder, success=False)

    def test_cannot_reuse_existing_or_unapproved_input(self):
        work, vault = self.root / "atlas", self.root / "atlas-vault"
        before = run("status", work)
        run("example", "echo", work, success=False)
        run("export", work, vault, success=False)
        run("example", "atlas.json", self.root / "unknown", success=False)
        run("example", "echo", work / "nested", success=False)
        self.assertFalse((self.root / "unknown").exists())
        self.assertFalse((work / "nested").exists())
        self.assertEqual(run("status", work), before)
        self.assertEqual(verify("atlas", vault)["covered"], 23)

    def test_semantic_tampering_with_consistent_file_hashes_and_resolvable_links(self):
        src = self.root / "echo-vault"
        original = json.loads((src / "对账.json").read_bytes())
        lesson = next(src.glob("01-*.md")).name
        first, second = re.findall(r"来源索引#\^(e-[a-f0-9]+)", (src / lesson).read_text(encoding="utf-8"))[:2]
        cases = [
            (lesson, first, second),  # duplicate points to the wrong, valid source
            (lesson, "背景出现持续啸叫时", "背景一直安静时"),
            (lesson, "例外 · ", "提示 · "),
            ("来源索引.md", "page-echo-a-1", "page-echo-b-1"),
            ("按资料阅读.md", " · 空白页", ""),
            ("按资料阅读.md", "隔离待核", "查看正文"),
            ("风险清单.md", "12 毫秒", "12 秒"),
            ("风险清单.md", "缺少原文定位", "无需定位"),
            (lesson, "本节回看", original["input"]["candidates"][7]["text"] + "\n\n本节回看"),
        ]
        for i, (file, before, after) in enumerate(cases):
            with self.subTest(i=i):
                folder = shutil.copytree(src, self.root / f"changed-{i}")
                path = folder / file
                text = path.read_text(encoding="utf-8")
                self.assertIn(before, text)
                path.write_bytes(text.replace(before, after, 1).encode())
                self.assertEqual(inspect_links({p.name: p.read_text(encoding="utf-8")
                                                for p in folder.glob("*.md")})["links"], 163)
                manifest = json.loads((folder / "对账.json").read_bytes())
                manifest["files"][file] = hashlib.sha256(path.read_bytes()).hexdigest()
                (folder / "对账.json").write_bytes(json.dumps(manifest, separators=(",", ":"),
                                                            ensure_ascii=False).encode())
                with self.assertRaises(ValueError):
                    verify("echo", folder)
                run("verify", self.root / "echo", folder, success=False)

    def test_projection_cannot_override_frozen_expectations(self):
        folder = shutil.copytree(self.root / "atlas-vault", self.root / "relabel")
        path = folder / "对账.json"
        original = path.read_bytes()
        for change in (
            lambda m: m["coordination"]["groups"][0][1][0].__setitem__(1, "complement"),
            lambda m: m["plan"]["topics"][2][2].pop(),
            lambda m: m["claims"][1]["result"].update(canonical=m["claims"][0]["stable_id"]),
            lambda m: m["claims"][0]["review"].update(excerpt="其他来源的合法位置"),
            lambda m: m["input"]["attempts"][-1].update(receipt={"ok": True}),
            lambda m: m["input"]["rejected"].clear(),
            lambda m: m["status"].update(human_review="signed"),
            lambda m: m["status"].update(scientific_pass=True),
            lambda m: m["input"]["candidates"][0].update(manual_approval=True),
            lambda m: m["claims"][0].update(verified=True),
            lambda m: m["status"].update(revision=True),
        ):
            with self.subTest(case=change.__code__.co_firstlineno):
                manifest = json.loads(original)
                change(manifest)
                path.write_bytes(json.dumps(manifest, ensure_ascii=False).encode())
                with self.assertRaises(ValueError):
                    verify("atlas", folder)
