import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.check_study_chapter import audit, sha, span, unique


class ChapterAuditTests(unittest.TestCase):
    def test_duplicate_keys_invalid_offsets_and_utf8_fragments_fail(self):
        with self.assertRaises(ValueError):
            json.loads('{"map":{"x":1,"x":2}}', object_pairs_hook=unique)
        for start, end in [(0, True), (-1, 2), (1, 3), (0, 42), (1, 1)]:
            with self.assertRaises(ValueError):
                span({"start_byte": start, "end_byte": end}, "河".encode())

    def test_independent_reverse_lookup_uses_rendered_bytes_and_roles(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            text = "山地影响降雨。"
            heading = "山地影响降雨"
            body = f"# 自然地理\n\n## {heading}\n\n{text}\n\n"
            start = body.encode().index(text.encode())
            where = dict(start_byte=start, end_byte=start + len(text.encode()))
            files = {"主题笔记.md": body, "章节导读.md": f"AI 学习草稿，待核对\n[[主题笔记#{heading}|{heading}]]\n[[来源索引]] · [[待核对]] · [[编排对账]]",
                     "来源索引.md": text, "待核对.md": "无", "编排对账.md": "1"}
            for name, value in files.items():
                (root / name).write_bytes(value.encode())
            pin = "a" * 64
            origin = dict(source_id="s", source_sha256="a", page_number=1, page_sha256="b")
            decision = dict(origin, run_id="r", atom_id="x", request_id="a",
                            unit_id="u", disposition="accepted")
            evidence = dict(origin, request_id="a", unit_id="u", quote=text, start_byte=0,
                            end_byte=len(text.encode()), evidence_id="e",
                            excerpt_sha256=sha(text.encode()))
            link = dict(evidence_id="e", relation="supports")
            atom = dict(atom_id="x", qualifiers=[], evidence_links=[link])
            data = dict(order=["x"], records={"x": dict(atom=atom, decision=decision)},
                        selection=dict(run_id="r", pages=[["s", 1]]), pages=[origin],
                        evidence={"e": evidence}, no_atoms=[])
            result = dict(adopted=1, merged=0, pending=0, unassigned=0, no_atoms=0,
                          evidence=1, cross_page_paragraphs=0,
                          qualifiers_body_pending=[0, 0], known_body_pending=[0, 0])
            report = dict(schema_version=2, pin=pin, atoms=1, evidence=1, topics=1,
                          files={n: sha(t.encode()) for n, t in files.items()}, audit=result)
            row = dict(where, claim=dict(phrase=text, atom_id="x", conditions=[]),
                       paragraph=0, destination="body")
            para = dict(where, path="主题笔记.md", atom_ids=["x"], heading=heading, topic=0,
                        sha256=sha(text.encode()))
            index = dict(report=report, input=data, profile=dict(review_only=[]),
                         coverage={"x": row}, paragraphs=[para])

            def check():
                (root / ".noetome-study.json").write_text(json.dumps(index), encoding="utf8")
                return audit(root, pin)

            self.assertEqual(check()["adopted"], 1)
            for obj, key, invalid in [(evidence, "page_sha256", "bad"), (link, "relation", "refutes"),
                                      (row, "destination", "pending"), (para, "atom_ids", ["x", "x"]),
                                      (row["claim"], "phrase", "海水影响降雨。")]:
                old = obj[key]
                obj[key] = invalid
                with self.assertRaises(ValueError):
                    check()
                obj[key] = old
            new = body.replace("山地影响降雨。", "海水影响降雨。").encode()
            (root / "主题笔记.md").write_bytes(new)
            report["files"]["主题笔记.md"] = sha(new)
            with self.assertRaises(ValueError):
                check()
