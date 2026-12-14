from types import SimpleNamespace
from unittest import TestCase, mock

from scripts.b20 import t02


class B20T02EntriesTest(TestCase):
    def test_candidates_keep_measurement_relations_and_skipped_trace(self):
        evidence = [
            {"relation": "supports", "evidence": {"evidence_id": "e1", "quote": "引文一"}},
            {"relation": "qualifies", "evidence": {"evidence_id": "e2", "quote": "引文二"}},
            {"relation": "refutes", "evidence": {"evidence_id": "e3", "quote": "引文三"}},
        ]
        selected = {
            "id": "c1", "note_paths": ["知识/k1.md", "知识/k2.md"],
            "payload": {
                "atom": {
                    "concept_ids": ["k1", "k2"],
                    "qualifiers": ["原有限定"],
                    "measurement": {
                        "value_status": "known", "value": "12", "unit": "kg",
                        "conditions": ["常温", "干燥"],
                    },
                    "content": "结论一",
                },
                "evidence": evidence,
            },
        }
        skipped = {
            "id": "c2", "note_paths": ["知识/k3.md"],
            "payload": {
                "atom": {
                    "concept_ids": ["k3"], "qualifiers": [], "measurement": None,
                    "content": "结论二",
                },
                "evidence": [{"relation": "supports",
                              "evidence": {"evidence_id": "e4", "quote": "引文四"}}],
            },
        }
        data = SimpleNamespace(
            report={"reviewed_note_files": [
                {"path": f"知识/k{n}.md", "sha256": f"h{n}"} for n in (1, 2, 3)]},
            candidate={"atoms": [selected, skipped]}, bindings={"c1": "u1", "c2": "u2"},
            sample={"u1": True},
        )
        trace, entries = {"c1": {}, "c2": {}}, []

        t02._candidates(data, trace, entries)

        self.assertEqual(entries, [{
            "side": "candidate", "unit_id": "u1", "id": "c1", "claim": "结论一",
            "qualifiers": [
                "原有限定", "12 kg", "常温", "干燥",
                "第 2 段引文为限定依据", "第 3 段引文为反证依据",
            ],
            "quotes": ["引文一", "引文二", "引文三"],
        }])
        self.assertEqual(trace["c2"], {
            "unit_id": "u2", "evidence_ids": ["e4"],
            "concept_ids": ["k3"], "note_sha256": ["h3"],
        })

    def test_reference_touching_sample_but_not_complete_is_skipped(self):
        supports = [{"quote": "甲", "page": 1}, {"quote": "乙", "page": 2}]
        ref = {
            "id": "r1", "claim": "跨节结论", "priority": "high",
            "conditions": [], "units": [], "exceptions": [], "unknowns": [],
            "supports": supports,
        }
        item = dict(ref, kind="atom", effective_claim="跨节结论",
                    classification="high", physical_page=7)
        data = SimpleNamespace(
            book={"items": [item]},
            reference={"atoms": [ref], "source": {"source_id": "src-1"}},
            pages=[1, 2], units=["u1", "u2"], sample={"u1": True},
        )
        trace, entries = {"r1": {}}, []

        with mock.patch.object(
            t02.sources, "reference_locations", return_value=(["u1", "u2"], [])
        ) as locate:
            t02._references(data, trace, entries)

        self.assertEqual(entries, [])
        self.assertEqual(trace["r1"], {
            "page": 7, "intersecting_units": ["u1", "u2"], "containing_units": [],
        })
        locate.assert_called_once_with(supports, "src-1", data.pages, data.units)
