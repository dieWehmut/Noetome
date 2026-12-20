import copy
import hashlib
import json
import unittest

from scripts.b20.chapter_evidence import check_evidence


def _sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def _case():
    pages = [["第一行😀", "第二行🚀", "第三行"], []]
    book = {
        "sources": [{"id": "x", "title": "示例", "pages": pages}],
        "candidates": [
            {
                "id": "r0", "source": "x", "page": 1, "line": 0,
                "name": "缺定位", "concept": "c0", "text": "无定位",
                "conditions": [], "exceptions": [], "period": "",
                "quantity": None,
            },
            {
                "id": "r1", "source": "x", "page": 1, "line": 2,
                "name": "量值", "concept": "c1", "text": "第二行🚀",
                "conditions": ["光照充足"], "exceptions": ["雨天"],
                "period": "2024年", "quantity": {"value": "42", "unit": "分钟"},
            },
        ],
    }
    raw = json.dumps(pages, ensure_ascii=False, separators=(",", ":"))
    page_text = "\n".join(pages[0])
    page_sha = _sha(page_text)
    data = {
        "sources": [{
            "run": "demo-x",
            "scope": {
                "display_name": "示例", "id": "x", "source_sha256": _sha(raw),
                "example": "demo", "kind": "authored-1",
            },
            "pages": [
                {"page": 1, "text": page_text, "sha": page_sha,
                 "text_sha": page_sha, "warnings": []},
                {"page": 2, "text": "", "sha": _sha(""), "text_sha": _sha(""),
                 "warnings": []},
            ],
        }],
        "candidates": [{
            "run": "demo-x", "unit": "demo-x-1", "request": "demo-x-1",
            "kind": "statement", "page": 1, "page_sha": page_sha,
            "atom": "r1", "concept": "c1", "name": "量值", "text": "第二行🚀",
            "ordinal": 2,
            "conditions": ["光照充足", "雨天", "2024年", "分钟"],
            "measure": {
                "value_status": "known", "value": "42", "unit": "分钟",
                "conditions": ["光照充足"],
            },
            "evidence": [{
                "id": "r1", "start": 14, "end": 27, "quote": "第二行🚀",
                "relation": "supports",
            }],
        }],
        "rejected": [{
            "run": "demo-x", "unit": "demo-x-1", "request": "demo-x-1",
            "page": 1, "ordinal": 1, "reason": "缺少原文定位",
            "atom": {"id": "r0", "text": "无定位", "concept": "缺定位"},
        }],
    }
    return book, data


class ExampleLocatorTest(unittest.TestCase):
    def test_valid_snapshot(self):
        book, data = _case()
        check_evidence(book, "demo", copy.deepcopy(data))

    def test_mismatches_raise_value_error(self):
        book, data = _case()
        mutations = [
            ("ordinal", lambda d: d["candidates"][0].update(ordinal=1)),
            ("rejected_ordinal", lambda d: d["rejected"][0].update(ordinal=2)),
            ("measure", lambda d: d["candidates"][0]["measure"].update(value="43")),
            ("measure_conditions", lambda d: d["candidates"][0]["measure"].update(conditions=[])),
            ("conditions", lambda d: d["candidates"][0]["conditions"].append("未知")),
            ("rejected_reason", lambda d: d["rejected"][0].update(reason="缺少定位")),
            ("nested_atom_shape", lambda d: d["rejected"][0]["atom"].update(extra="x")),
        ]
        for name, mutate in mutations:
            with self.subTest(name=name):
                bad = copy.deepcopy(data)
                mutate(bad)
                with self.assertRaises(ValueError):
                    check_evidence(book, "demo", bad)


if __name__ == "__main__":
    unittest.main()
