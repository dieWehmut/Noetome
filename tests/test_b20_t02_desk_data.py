"""Synthetic contract checks for the B20-T02 review-desk projection; no real material is read."""

from copy import deepcopy
import hashlib
import json
import re
from types import SimpleNamespace
import unittest

from scripts.b20 import t02, t02_coverage, t02_desk_data, t02_sources


PAGE_TEXT = {
    34: "甲酶降低能垒。辅酶A在25 °C下参与。终点ABC",
    35: "乙条件：pH 7.0 时产率稳定。无引用句。",
    36: "无参考的整页原文：丙丁戊。",
}
PAGES = {number: text.encode("utf-8") for number, text in PAGE_TEXT.items()}
SOURCE_ID = "synthetic-source"
SOURCE_SHA = hashlib.sha256(b"synthetic source").hexdigest()
REFERENCE_SHA = hashlib.sha256(b"synthetic reference").hexdigest()
ERRATA_SHA = hashlib.sha256(b"synthetic errata").hexdigest()
HEX64 = re.compile(r"[0-9a-f]{64}")


def _sha(data):
    return hashlib.sha256(data).hexdigest()


def _encoded(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True).encode()


def _span(page, quote):
    raw = PAGES[page]
    needle = quote.encode("utf-8")
    start = raw.find(needle)
    assert start >= 0 and raw.find(needle, start + 1) < 0, quote
    end = start + len(needle)
    return {"page": page, "start": start, "end": end, "quote": quote,
            "sha256": _sha(raw[start:end])}


def _support(span):
    return {"physical_page": span["page"], "utf8_start": span["start"],
            "utf8_end": span["end"], "quote": span["quote"],
            "quote_sha256": span["sha256"], "source_id": SOURCE_ID,
            "page_text_sha256": _sha(PAGES[span["page"]]),
            "page_sha256": _sha(("page-json-%s" % span["page"]).encode())}


def _evidence(span, relation, identity):
    return {"relation": relation,
            "evidence": {"evidence_id": identity, "page_number": span["page"],
                         "page_sha256": _sha(("page-%s" % span["page"]).encode()),
                         "start_byte": span["start"], "end_byte": span["end"],
                         "quote": span["quote"], "excerpt_sha256": span["sha256"],
                         "source_id": SOURCE_ID}}


def _fixture():
    alpha = _span(34, "甲酶降低能垒。")
    coa = _span(34, "辅酶A在25 °C下参与。")
    beta = _span(35, "pH 7.0 时产率稳定。")
    coa_word = _span(34, "辅酶A")
    end_word = _span(34, "终点ABC")
    condition = _span(34, "25 °C")

    def item(identity, *, page, classification, claim, effective=None, errata=None,
             supports=(), candidate_ids=(), conditions=(), units=(), exceptions=(),
             unknowns=()):
        row = {
            "id": identity,
            "kind": "atom",
            "workbook_ref": "SENTINEL-WORKBOOK-REF-" + identity,
            "reference_summary": "SENTINEL-SUMMARY-" + identity,
            "claim": claim,
            "effective_claim": claim if effective is None else effective,
            "errata": errata,
            "physical_page": page,
            "classification": classification,
            "conditions": list(conditions),
            "units": list(units),
            "exceptions": list(exceptions),
            "unknowns": list(unknowns),
            "candidate_ids": list(candidate_ids),
            "supports": [_support(span) for span in supports],
            "ai_checks": {"claim": "pass", "support": "fail"},
            "ai_evaluation": {"note": "SENTINEL-AI"},
            "candidate_flags": ["SENTINEL-FLAG"],
            "defect_tags": ["SENTINEL-DEFECT"],
            "defect_evidence": [{"note": "SENTINEL-DEFECT-EVIDENCE"}],
            "reference_status": "SENTINEL-REFERENCE-STATUS",
            "human_review": {"status": "pending", "reviewer": "SENTINEL-REVIEWER"},
        }
        body = {key: value for key, value in row.items() if key != "human_review"}
        row["item_sha256"] = _sha(_encoded(body))
        return row

    items = [
        item("A001", page=34, classification="critical", claim="甲酶降低能垒。",
             supports=[alpha], candidate_ids=["C1", "C2"], conditions=["体外"],
             units=["kJ/mol"], exceptions=["低温例外"], unknowns=["长期未知"]),
        item("A002", page=34, classification="necessary", claim="辅酶A在25 °C下参与。",
             supports=[coa, beta], candidate_ids=["C2"], conditions=["25 °C"], units=["%"]),
        item("A003", page=35, classification="necessary", claim="乙条件：pH 7.0 时产率稳定。",
             supports=[beta], candidate_ids=[], conditions=["pH 7.0"],
             unknowns=["长期稳定性"]),
        item("A162", page=34, classification="necessary",
             claim="旧主张：酶不改变化学平衡。",
             effective="酶降低能垒并保持化学平衡。",
             errata={"corrected_claim": "酶降低能垒并保持化学平衡。", "errata_version": 1,
                     "kind": "atom", "priority": "necessary",
                     "reason": "原主张缺少催化机理限定。", "support_physical_page": 34,
                     "support_quote_sha256": alpha["sha256"]},
             supports=[alpha], candidate_ids=["C3"], conditions=["水溶液"], units=["kJ/mol"]),
        {"id": "V001", "kind": "visual", "physical_page": 36, "classification": "necessary",
         "claim": "SENTINEL-VISUAL", "effective_claim": "SENTINEL-VISUAL",
         "conditions": [], "units": [], "exceptions": [], "unknowns": [], "candidate_ids": [],
         "item_sha256": _sha(b"synthetic visual"), "supports": [],
         "human_review": {"status": "pending", "reviewer": "SENTINEL-REVIEWER"}},
    ]

    reference = {"source": {"source_id": SOURCE_ID, "content_sha256": SOURCE_SHA},
                 "atoms": []}
    for row in items:
        if row["kind"] != "atom":
            continue
        reference["atoms"].append({
            "id": row["id"], "claim": row["effective_claim"], "priority": row["classification"],
            "conditions": list(row["conditions"]), "units": list(row["units"]),
            "exceptions": list(row["exceptions"]), "unknowns": list(row["unknowns"]),
            "supports": deepcopy(row["supports"]), "reference_summary": "SENTINEL-REFSUM",
        })

    def candidate(identity, claim, qualifiers, measurement, failed, metrics, evidence):
        return {
            "id": identity,
            "note_paths": ["知识/SENTINEL-NOTE.md"],
            "payload": {
                "atom": {"content": claim, "qualifiers": list(qualifiers),
                         "measurement": measurement, "concept_ids": ["SENTINEL-CONCEPT"],
                         "symbols": ["SENTINEL-SYMBOL"]},
                "evidence": evidence,
            },
        }

    candidate_atoms = [
        candidate("C1", "甲酶降低能垒。", ["候选限定一"],
                  {"value_status": "known", "value": "12", "unit": "kJ/mol",
                   "conditions": ["25 °C"]},
                  [], [],
                  [_evidence(alpha, "supports", "SENTINEL-E1"),
                   _evidence(coa_word, "qualifies", "SENTINEL-E2"),
                   _evidence(end_word, "refutes", "SENTINEL-E3")]),
        candidate("C2", "辅酶A参与反应。", [], None, ["claim"],
                  ["accuracy", "claim_fidelity"],
                  [_evidence(coa, "supports", "SENTINEL-E4"),
                   _evidence(condition, "qualifies", "SENTINEL-E5")]),
        candidate("C3", "酶与平衡的关系。", ["候选限定三"],
                  {"value_status": "known", "value": "7.0", "unit": "pH",
                   "conditions": ["水溶液"]},
                  ["units"], ["units_fidelity"],
                  [_evidence(coa_word, "qualifies", "SENTINEL-E6"),
                   _evidence(end_word, "refutes", "SENTINEL-E7")]),
        candidate("C_UNLINKED", "未关联候选。", [], None, [], [],
                  [_evidence(alpha, "supports", "SENTINEL-E8")]),
    ]

    units = {
        "u1": {"request_id": "SENTINEL-REQUEST-1", "page": 34, "ordinal": 1,
               "state": "accepted", "failure_code": None, "start_byte": 0, "end_byte": 21,
               "page_sha256": _sha(b"page-34"), "text_sha256": _sha(PAGES[34]),
               "frozen_stratum": "S6"},
        "u2": {"request_id": "SENTINEL-REQUEST-2", "page": 34, "ordinal": 2,
               "state": "failed", "failure_code": "timeout", "start_byte": 21, "end_byte": 49,
               "page_sha256": _sha(b"page-34"), "text_sha256": _sha(PAGES[34]),
               "frozen_stratum": None},
        "u3": {"request_id": "SENTINEL-REQUEST-3", "page": 35, "ordinal": 1,
               "state": "accepted", "failure_code": None, "start_byte": 0, "end_byte": 37,
               "page_sha256": _sha(b"page-35"), "text_sha256": _sha(PAGES[35]),
               "frozen_stratum": "S1"},
        "u4": {"request_id": "SENTINEL-REQUEST-4", "page": 36, "ordinal": 1,
               "state": "accepted", "failure_code": None, "start_byte": 0, "end_byte": 39,
               "page_sha256": _sha(b"page-36"), "text_sha256": _sha(PAGES[36]),
               "frozen_stratum": None},
        "u5": {"request_id": "SENTINEL-REQUEST-5", "page": 34, "ordinal": 3,
               "state": "accepted", "failure_code": None, "start_byte": 27, "end_byte": 58,
               "page_sha256": _sha(b"page-34"), "text_sha256": _sha(PAGES[34]),
               "frozen_stratum": None},
    }

    covered = {"A001": True, "A002": False, "A003": False, "A162": False}
    failed = {"A001": [], "A002": ["support"], "A003": ["claim"], "A162": ["claim", "units"]}
    trace_refs = {}
    for row in items:
        if row["kind"] != "atom":
            continue
        rid = row["id"]
        trace_refs[rid] = {
            "classification": row["classification"], "item_sha256": row["item_sha256"],
            "candidate_ids": list(row["candidate_ids"]), "covered": covered[rid],
            "failed_checks": list(failed[rid]), "page": row["physical_page"],
            "intersecting_units": [], "containing_units": [],
        }

    references_by_candidate = {"C1": ["A001"], "C2": ["A001", "A002"], "C3": ["A162"],
                               "C_UNLINKED": []}
    checks = {"C1": ([], []), "C2": (["claim"], ["accuracy", "claim_fidelity"]),
              "C3": (["units"], ["units_fidelity"]), "C_UNLINKED": ([], [])}
    trace_candidates = {}
    for atom in candidate_atoms:
        cid = atom["id"]
        own, metrics = checks[cid]
        trace_candidates[cid] = {"references": list(references_by_candidate[cid]),
                                 "inventory": [], "failed_checks": list(own),
                                 "failed_metrics": list(metrics), "inherited": {},
                                 "unit_id": "u1"}

    metrics = {"necessary_recall": {"failed_ids": ["A002", "A162"]}}
    trace = {
        "schema_version": 1, "status": "blocked", "gate_passed": False,
        "human_gold_claim": False, "scientific_pass_claim": False,
        "fixed_inputs_sha256": {"synthetic": _sha(b"fixed")},
        "historical_inputs_sha256": {
            "reference_sha256": REFERENCE_SHA, "errata_sha256": ERRATA_SHA,
            "candidate_sha256": _sha(b"synthetic candidate"),
            "merged_review_sha256": _sha(b"synthetic review"),
            "report_sha256": _sha(b"synthetic report"),
        },
        "historical_ai": {
            "run_id": "00000000-0000-4000-8000-000000000000",
            "reference_atoms": 4, "candidate_atoms": 4, "units": 5, "attempts": 5,
            "necessary_gaps": ["A002", "A162"], "source_sha256": SOURCE_SHA,
            "metrics": metrics,
        },
        "human_gold": {"pending_items": 4},
        "blind_rehearsal": {},
        "new_run": {"status": "not_run"},
        "blocking": [],
        "units": units, "references": trace_refs, "candidates": trace_candidates,
    }

    book = {"workbook_id": "synthetic-workbook-id", "reference_sha256": REFERENCE_SHA,
            "errata_sha256": ERRATA_SHA, "items": items,
            "annotator": "SENTINEL-ANNOTATOR"}
    # t02.materials only accepts a workbook whose signoff status matches the frozen pin.
    status = {"workbook": {"sha256": t02_sources.PINS["review-workbook.json"], "item_count": 4},
              "status": "pending_human_signatures"}

    data_units = {}
    for uid, row in units.items():
        data_units[uid] = {
            "unit_id": uid, "page_number": row["page"], "page_sha256": row["page_sha256"],
            "source_sha256": SOURCE_SHA, "source_id": SOURCE_ID,
            "start_byte": row["start_byte"], "end_byte": row["end_byte"],
            "text": PAGES[row["page"]][row["start_byte"]:row["end_byte"]].decode("utf-8"),
        }

    data = SimpleNamespace(
        manifest={"source": {"source_id": SOURCE_ID, "content_sha256": SOURCE_SHA},
                  "reference": {"sha256": REFERENCE_SHA}, "errata": {"sha256": ERRATA_SHA}},
        freeze={"sample": {}}, book=book, status=status, reference=reference,
        candidate={"atoms": candidate_atoms},
        report={"reviewed_note_files": [], "metrics": metrics},
        sample={}, pages=dict(PAGES), units=data_units,
        bindings={atom["id"]: "u1" for atom in candidate_atoms},
    )
    trace_sha = _sha(t02.trace_bytes(trace))
    return data, trace, trace_sha


class DeskDataTests(unittest.TestCase):
    def test_projection_binds_inputs_and_keeps_only_protocol_fields(self):
        data, trace, trace_sha = _fixture()
        desk = t02_desk_data.project(data, trace, trace_sha)

        self.assertEqual(set(desk), {"binding", "pages", "items", "candidates"})
        self.assertEqual(desk["binding"], {
            "workbook_id": data.book["workbook_id"],
            "workbook_sha256": data.status["workbook"]["sha256"],
            "reference_sha256": data.book["reference_sha256"],
            "errata_sha256": data.book["errata_sha256"],
            "trace_sha256": trace_sha,
            "source_sha256": trace["historical_ai"]["source_sha256"],
        })
        for key, value in desk["binding"].items():
            if key.endswith("_sha256"):
                self.assertTrue(HEX64.fullmatch(value), key)
        self.assertEqual(json.loads(json.dumps(desk["pages"], ensure_ascii=False)),
                         {str(number): text for number, text in PAGE_TEXT.items()})

        by_id = {row["id"]: row for row in desk["items"]}
        self.assertEqual(set(by_id), {"A001", "A002", "A003", "A162"})
        self.assertEqual(len(desk["items"]), 4)
        expected_keys = {
            "id", "item_sha256", "page", "classification", "gap", "covered",
            "failed_checks", "claim", "original_claim", "errata_reason", "conditions",
            "units", "exceptions", "unknowns", "passages", "candidate_ids",
        }
        for row in desk["items"]:
            self.assertEqual(set(row), expected_keys)
            self.assertIs(type(row["page"]), int)
            self.assertIs(type(row["gap"]), bool)
            self.assertIs(type(row["covered"]), bool)
            self.assertTrue(HEX64.fullmatch(row["item_sha256"]))
            for name in ("conditions", "units", "exceptions", "unknowns",
                         "failed_checks", "candidate_ids"):
                self.assertIs(type(row[name]), list)
                self.assertTrue(all(type(value) is str for value in row[name]))

        book = {entry["id"]: entry for entry in data.book["items"]}
        self.assertEqual(by_id["A001"]["item_sha256"], book["A001"]["item_sha256"])
        self.assertEqual(by_id["A001"]["page"], 34)
        self.assertEqual(by_id["A001"]["classification"], "critical")
        self.assertIs(by_id["A001"]["gap"], False)
        self.assertIs(by_id["A001"]["covered"], True)
        self.assertEqual(by_id["A001"]["failed_checks"], [])
        self.assertEqual(by_id["A001"]["claim"], "甲酶降低能垒。")
        self.assertEqual(by_id["A001"]["conditions"], ["体外"])
        self.assertEqual(by_id["A001"]["units"], ["kJ/mol"])
        self.assertEqual(by_id["A001"]["exceptions"], ["低温例外"])
        self.assertEqual(by_id["A001"]["unknowns"], ["长期未知"])
        self.assertEqual(by_id["A001"]["candidate_ids"], ["C1", "C2"])
        self.assertEqual({identity: row["gap"] for identity, row in by_id.items()},
                         {"A001": False, "A002": True, "A003": False, "A162": True})
        self.assertEqual({identity: row["covered"] for identity, row in by_id.items()},
                         {"A001": True, "A002": False, "A003": False, "A162": False})
        self.assertEqual({identity: row["failed_checks"] for identity, row in by_id.items()},
                         {"A001": [], "A002": ["support"], "A003": ["claim"],
                          "A162": ["claim", "units"]})

    def test_a162_errata_keeps_original_claim_reason_and_effective_claim(self):
        data, trace, trace_sha = _fixture()
        desk = t02_desk_data.project(data, trace, trace_sha)
        by_id = {row["id"]: row for row in desk["items"]}
        self.assertEqual([row["id"] for row in desk["items"]
                          if row["original_claim"] is not None], ["A162"])

        a162 = by_id["A162"]
        self.assertEqual(a162["claim"], "酶降低能垒并保持化学平衡。")
        self.assertEqual(a162["original_claim"], "旧主张：酶不改变化学平衡。")
        self.assertEqual(a162["errata_reason"], "原主张缺少催化机理限定。")
        book = {entry["id"]: entry for entry in data.book["items"]}
        for identity, row in by_id.items():
            self.assertEqual(row["claim"], book[identity]["effective_claim"])
        for identity in ("A001", "A002", "A003"):
            self.assertIsNone(by_id[identity]["original_claim"])
            self.assertIsNone(by_id[identity]["errata_reason"])

    def test_passages_use_real_coverage_and_utf8_byte_ranges(self):
        data, trace, trace_sha = _fixture()
        spans = t02_coverage.coverage(data, trace)
        desk = t02_desk_data.project(data, trace, trace_sha)
        by_id = {row["id"]: row for row in desk["items"]}
        self.assertEqual(set(spans), set(by_id))

        for rid, rows in spans.items():
            expected = [{
                "page": row["page"], "start": row["start_byte"], "end": row["end_byte"],
                "quote": PAGES[row["page"]][row["start_byte"]:row["end_byte"]].decode("utf-8"),
                "sha256": row["quote_sha256"],
            } for row in rows]
            self.assertEqual(by_id[rid]["passages"], expected)
            for passage in by_id[rid]["passages"]:
                self.assertEqual(set(passage),
                                 {"page", "start", "end", "quote", "sha256"})
                raw = PAGES[passage["page"]]
                self.assertEqual(raw[passage["start"]:passage["end"]].decode("utf-8"),
                                 passage["quote"])
                self.assertEqual(_sha(raw[passage["start"]:passage["end"]]),
                                 passage["sha256"])
                self.assertTrue(HEX64.fullmatch(passage["sha256"]))

        a002 = by_id["A002"]
        self.assertEqual([p["page"] for p in a002["passages"]], [34, 35])
        first = a002["passages"][0]
        self.assertNotEqual(first["start"], PAGE_TEXT[first["page"]].index(first["quote"]))
        self.assertEqual(first["end"] - first["start"], len(first["quote"].encode("utf-8")))
        self.assertTrue(any(byte >= 0x80 for byte in first["quote"].encode("utf-8")))
        self.assertTrue(any(len(row["parts"]) > 1 for row in spans["A002"]))

    def test_unmapped_reference_and_only_linked_candidates_are_projected(self):
        data, trace, trace_sha = _fixture()
        desk = t02_desk_data.project(data, trace, trace_sha)
        by_id = {row["id"]: row for row in desk["items"]}
        self.assertEqual(by_id["A003"]["candidate_ids"], [])
        self.assertIs(by_id["A003"]["covered"], False)
        self.assertEqual(by_id["A003"]["failed_checks"], ["claim"])

        linked = {cid for row in desk["items"] for cid in row["candidate_ids"]}
        self.assertEqual(linked, {"C1", "C2", "C3"})
        self.assertEqual(set(desk["candidates"]), linked)
        self.assertNotIn("C_UNLINKED", desk["candidates"])

    def test_candidate_projection_keeps_relations_measurement_and_failures(self):
        data, trace, trace_sha = _fixture()
        desk = t02_desk_data.project(data, trace, trace_sha)
        candidates = desk["candidates"]
        for row in candidates.values():
            self.assertEqual(set(row), {"claim", "qualifiers", "measurement",
                                        "failed_checks", "failed_metrics", "evidence"})
            for evidence in row["evidence"]:
                self.assertEqual(set(evidence),
                                 {"page", "start", "end", "quote", "sha256", "relation"})

        c1 = candidates["C1"]
        self.assertEqual(c1["claim"], "甲酶降低能垒。")
        self.assertEqual(c1["qualifiers"], ["候选限定一"])
        self.assertEqual(c1["measurement"],
                         {"value": "12", "unit": "kJ/mol", "conditions": ["25 °C"]})
        self.assertEqual(c1["failed_checks"], [])
        self.assertEqual(c1["failed_metrics"], [])
        self.assertEqual([e["relation"] for e in c1["evidence"]],
                         ["supports", "qualifies", "refutes"])
        for evidence in c1["evidence"]:
            raw = PAGES[evidence["page"]]
            self.assertEqual(raw[evidence["start"]:evidence["end"]].decode("utf-8"),
                             evidence["quote"])
            self.assertEqual(_sha(raw[evidence["start"]:evidence["end"]]), evidence["sha256"])

        c2 = candidates["C2"]
        self.assertIsNone(c2["measurement"])
        self.assertEqual(c2["failed_checks"], ["claim"])
        self.assertEqual(c2["failed_metrics"], ["accuracy", "claim_fidelity"])
        self.assertEqual([e["relation"] for e in c2["evidence"]], ["supports", "qualifies"])

        c3 = candidates["C3"]
        self.assertEqual(c3["qualifiers"], ["候选限定三"])
        self.assertEqual(c3["measurement"],
                         {"value": "7.0", "unit": "pH", "conditions": ["水溶液"]})
        self.assertEqual([e["relation"] for e in c3["evidence"]], ["qualifies", "refutes"])
        self.assertEqual(c3["failed_metrics"], ["units_fidelity"])

    def test_revision_digest_and_text_digest_are_not_interchangeable(self):
        data, trace, sha = _fixture()
        ev = data.candidate["atoms"][0]["payload"]["evidence"][1]["evidence"]
        self.assertNotEqual(ev["page_sha256"], _sha(PAGES[34]))
        self.assertEqual(ev["page_sha256"], trace["units"]["u1"]["page_sha256"])
        t02_desk_data.project(data, trace, sha)
        ev["page_sha256"] = _sha(PAGES[34])
        with self.assertRaisesRegex(ValueError, "page revision"):
            t02_desk_data.project(data, trace, sha)

    def test_rejects_edit_to_item_or_reverse_link(self):
        data, trace, sha = _fixture()
        data.book["items"][0]["conditions"].append("another condition")
        with self.assertRaisesRegex(ValueError, "item digest"):
            t02_desk_data.project(data, trace, sha)
        data, trace, sha = _fixture()
        trace["candidates"]["C2"]["references"].pop()
        with self.assertRaisesRegex(ValueError, "reciprocal"):
            t02_desk_data.project(data, trace, sha)

    def test_out_of_bounds_and_misaligned_ranges_are_rejected(self):
        data, trace, trace_sha = _fixture()

        def reference(broken, rid):
            return next(atom for atom in broken.reference["atoms"] if atom["id"] == rid)

        def evidence(broken, cid, index):
            atom = next(atom for atom in broken.candidate["atoms"] if atom["id"] == cid)
            return atom["payload"]["evidence"][index]["evidence"]

        def rejected(name, mutate):
            broken = deepcopy(data)
            copied = deepcopy(trace)
            mutate(broken, copied)
            with self.subTest(case=name), self.assertRaises(ValueError):
                t02_desk_data.project(broken, copied, trace_sha)

        def reference_end_beyond_page(broken, copied):
            reference(broken, "A001")["supports"][0]["utf8_end"] = len(PAGES[34]) + 1

        def reference_split_codepoint(broken, copied):
            reference(broken, "A001")["supports"][0]["utf8_start"] += 1

        def reference_digest_mismatch(broken, copied):
            reference(broken, "A001")["supports"][0]["quote_sha256"] = "0" * 64

        def qualifier_page_unknown(broken, copied):
            evidence(broken, "C1", 1)["page_number"] = 999

        def qualifier_end_beyond_page(broken, copied):
            evidence(broken, "C1", 1)["end_byte"] = len(PAGES[34]) + 1

        def refute_split_codepoint(broken, copied):
            evidence(broken, "C1", 2)["start_byte"] += 1

        def qualifier_digest_mismatch(broken, copied):
            evidence(broken, "C1", 1)["excerpt_sha256"] = "0" * 64

        def qualifier_quote_mismatch(broken, copied):
            evidence(broken, "C1", 1)["quote"] = "不存在的文字"

        def unit_beyond_page(broken, copied):
            copied["units"]["u1"]["end_byte"] = len(PAGES[34]) + 1

        cases = [
            ("reference_end_beyond_page", reference_end_beyond_page),
            ("reference_split_codepoint", reference_split_codepoint),
            ("reference_digest_mismatch", reference_digest_mismatch),
            ("qualifier_page_unknown", qualifier_page_unknown),
            ("qualifier_end_beyond_page", qualifier_end_beyond_page),
            ("refute_split_codepoint", refute_split_codepoint),
            ("qualifier_digest_mismatch", qualifier_digest_mismatch),
            ("qualifier_quote_mismatch", qualifier_quote_mismatch),
            ("unit_beyond_page", unit_beyond_page),
        ]
        for name, mutate in cases:
            rejected(name, mutate)

    def test_non_atom_items_and_unrelated_fields_are_not_exported(self):
        data, trace, trace_sha = _fixture()
        desk = t02_desk_data.project(data, trace, trace_sha)
        dumped = json.dumps(desk, ensure_ascii=False)
        self.assertNotIn("SENTINEL", dumped)
        for token in ("human_review", "ai_checks", "workbook_ref", "reference_summary",
                      "defect_tags", "note_paths", "concept_ids", "evidence_id"):
            self.assertNotIn(token, dumped)
        self.assertNotIn("V001", dumped)


if __name__ == "__main__":
    unittest.main()
