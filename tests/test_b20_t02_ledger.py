"""Verify the text-free crosswalk from public frozen IDs. No corpus or model access."""
from collections import Counter
import json
import re
import unittest
from uuid import UUID

from scripts.b20 import t02, t02_sources


class LedgerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.manifest, cls.freeze, cls.book, cls.status = t02_sources.public_inputs()
        cls.raw = t02.TRACE.read_bytes()
        cls.ledger = json.loads(cls.raw)
        cls.old = cls.ledger["historical_ai"]
        cls.units = cls.ledger["units"]
        cls.refs = cls.ledger["references"]
        cls.candidates = cls.ledger["candidates"]
        cls.sample = {case["unit_id"]: case for cases in cls.freeze["sample"].values() for case in cases}

    def test_unsigned_and_stopped_are_not_new_results(self):
        self.assertEqual(t02.trace_bytes(self.ledger), self.raw)
        self.assertEqual(self.ledger["fixed_inputs_sha256"], t02_sources.PINS)
        self.assertEqual(self.ledger["status"], "blocked")
        for flag in ("gate_passed", "human_gold_claim", "scientific_pass_claim"):
            self.assertIs(self.ledger[flag], False)
        self.assertIn("product_stop_after_request_127", self.ledger["blocking"])
        self.assertEqual(self.ledger["human_gold"], t02_sources.pending_counts(self.book, self.status))
        self.assertEqual(self.ledger["human_gold"]["pending_items"], 269)
        self.assertEqual(self.ledger["human_gold"]["pending_text"], 173)
        self.assertEqual(self.ledger["human_gold"]["effective_text_denominator"], 0)
        self.assertIsNone(self.ledger["human_gold"]["current_defects"])
        self.assertEqual(self.ledger["new_run"], {
            "status": "not_run", "run_id": None, "source_commit": None, "program_sha256": None,
            "cumulative_budget_receipt": None, "attempts": 0, "units_evaluated": 0, "tokens_spent": 0,
            "candidate_denominator": None, "metrics": None,
        })
        self.assertEqual(self.old["run_id"], self.manifest["run"]["run_id"])
        self.assertEqual(self.old["source_sha256"], self.manifest["source"]["content_sha256"])
        self.assertEqual(self.ledger["historical_inputs_sha256"], {
            k: self.manifest[k]["sha256"] for k in ("reference", "errata", "candidate", "merged_review", "report")
        })
        self.assertEqual([self.old[k] for k in ("reference_atoms", "candidate_atoms", "units", "attempts")],
                         [173, 413, 125, 125])

    def test_every_frozen_attempt_and_control_is_in_its_original_stratum(self):
        self.assertEqual(len(self.units), 125)
        self.assertEqual(len({u["request_id"] for u in self.units.values()}), 125)
        self.assertEqual(Counter(u["frozen_stratum"] for u in self.units.values()),
                         {None: 77, "S1": 13, "S2": 9, "S3": 1, "S4": 1, "S5": 1, "S6": 23})
        counts = Counter(c["unit_id"] for c in self.candidates.values())
        page_sha = {p["page_number"]: p["page_sha256"] for p in self.manifest["page_fingerprints"]["pages"]}
        self.assertLessEqual(set(counts), set(self.units))
        for record in self.manifest["attempt_index"]:
            uid = record["unit_id"]
            unit = self.units[uid]
            for key in ("request_id", "page", "ordinal", "state", "failure_code"):
                self.assertEqual(unit[key], record[key])
            self.assertEqual(unit["page_sha256"], page_sha[record["page"]])
            self.assertLess(unit["start_byte"], unit["end_byte"])
            self.assertEqual(bool(counts[uid]), record["state"] == "accepted")
            if uid in self.sample:
                self.assertEqual(unit["frozen_stratum"], self.sample[uid]["stratum"])
                self.assertEqual(counts[uid], self.sample[uid]["observed_atoms"])
            else:
                self.assertIsNone(unit["frozen_stratum"])
        self.assertEqual(len(counts), 100)
        self.assertEqual(sum(counts[uid] for uid in self.sample), 102)
        self.assertEqual(self.ledger["blind_rehearsal"], {
            "source": "historical_ai", "units": 48, "signed_units": 0, "units_without_candidates": 25,
            "units_without_rows": 20, "candidate_rows": 102, "reference_rows": 6,
            "reference_rule": "all_complete_supports_inside_one_frozen_unit",
        })

    def test_reciprocal_links_and_item_hashes_include_unmapped_rows(self):
        self.assertEqual(len(self.refs), 173)
        self.assertEqual(len(self.candidates), 413)
        relations = {"references": set(), "inventory": set()}
        for item in self.book["items"]:
            identity, candidates = item["id"], item["candidate_ids"]
            if item["kind"] == "atom":
                row = self.refs[identity]
                self.assertEqual(row["candidate_ids"], candidates)
                self.assertEqual(row["item_sha256"], item["item_sha256"])
                self.assertEqual(row["classification"], item["classification"])
                self.assertEqual(set(row["failed_checks"]), {k for k, v in item["ai_checks"].items() if v == "fail"})
                self.assertLessEqual(set(row["containing_units"]), set(row["intersecting_units"]))
                self.assertLessEqual(set(row["intersecting_units"]), set(self.units))
                relations["references"].update((cid, identity) for cid in candidates)
            else:
                relations["inventory"].update((cid, item["kind"] + ":" + identity) for cid in candidates)
        for key, pairs in relations.items():
            actual = [(cid, name) for cid, c in self.candidates.items() for name in c[key]]
            self.assertEqual(len(actual), len(pairs))
            self.assertEqual(set(actual), pairs)
        self.assertEqual(sum(bool(c["references"]) for c in self.candidates.values()), 223)
        self.assertEqual(sum(not c["references"] and not c["inventory"] for c in self.candidates.values()), 159)
        self.assertEqual(sum(not row["candidate_ids"] for row in self.refs.values()), 34)
        self.assertEqual(sum(not row["covered"] and not row["failed_checks"] for row in self.refs.values()), 29)
        self.assertEqual({key for key, row in self.refs.items() if set(row["containing_units"]) & self.sample.keys()},
                         {"A025", "A038", "A052", "A088", "A094", "A099"})

    def test_exact_failure_sets_and_distinct_direct_checks(self):
        metrics = self.old["metrics"]
        self.assertEqual(set(metrics), set(t02.BASELINE))
        for key, (numerator, denom) in t02.BASELINE.items():
            metric = metrics[key]
            self.assertEqual((metric["numerator"], metric["denominator"]), (numerator, denom))
            self.assertEqual(metric["unknown_ids"], [])
            if key.endswith("recall"):
                missing = {rid for rid, row in self.refs.items() if not row["covered"]
                           and key in ("recall", row["classification"] + "_recall")}
            else:
                missing = {cid for cid, row in self.candidates.items() if key in row["failed_metrics"]}
            self.assertEqual(len(missing), denom - numerator)
            self.assertEqual(metric["failed_ids"], sorted(missing))
        self.assertEqual(self.old["necessary_gaps"], metrics["necessary_recall"]["failed_ids"])
        self.assertEqual(len(self.old["necessary_gaps"]), 14)
        self.assertEqual(Counter(k for c in self.candidates.values() for k in c["failed_checks"]),
                         {"support": 10, "claim": 4, "symbols": 4, "details": 2, "units": 1})
        support = [self.candidates[cid] for cid in metrics["evidence_support"]["failed_ids"]]
        self.assertEqual(len(support), 103)
        other = [row for row in support if "support" not in row["failed_checks"]]
        self.assertEqual(len(other), 93)
        self.assertEqual(sum(any(row["inherited"].values()) for row in other), 91)
        self.assertTrue(all(row["failed_checks"] or any(row["inherited"].values()) for row in support))

    def test_only_ids_and_hashes_identify_native_payloads(self):
        evidence, concepts = [], []
        for cid, row in self.candidates.items():
            self.assertEqual(str(UUID(cid)), cid)
            evidence.extend(row["evidence_ids"])
            concepts.extend(row["concept_ids"])
            self.assertEqual((len(row["note_sha256"]), len(row["concept_ids"])), (1, 1))
            for digest in row["note_sha256"]:
                self.assertIsNotNone(re.fullmatch("[0-9a-f]{64}", digest))
        for ids, count in [(evidence, 678), (concepts, 413)]:
            self.assertEqual(len(ids), count)
            self.assertEqual(len(set(map(UUID, ids))), count)
        for token in ('"quote":', '"text":', '"claim":', '"content":', '"label":', '"path":',
                      'candidate:', 'reference:', '.artifacts', '/mnt/', '/home/', 'noetome-block'):
            self.assertFalse(token.encode() in self.raw, token)

    def test_candidate_failed_sets_metrics_and_coverage_are_recomputed(self):
        own_fields = ("claim", "conditions", "units", "symbols", "details",
                      "note_presence", "support", "localization")
        inherited = {}
        for item in self.book["items"]:
            failed = [k for k, v in item["ai_checks"].items() if v == "fail"]
            if failed:
                label = item["kind"] + ":" + item["id"]
                for cid in item["candidate_ids"]:
                    inherited.setdefault(cid, {})[label] = failed
        for cid, row in self.candidates.items():
            own = set(row["failed_checks"])
            self.assertLessEqual(own, set(own_fields), cid)
            self.assertEqual(len(row["failed_checks"]), len(own), cid)
            want = inherited.get(cid, {})
            actual = row["inherited"]
            self.assertEqual(set(actual), set(want), cid)
            self.assertTrue(all(actual.values()), cid)
            self.assertEqual({k: sorted(v) for k, v in actual.items()},
                             {k: sorted(v) for k, v in want.items()}, cid)
            merged = own | {field for fields in actual.values() for field in fields}
            metrics = set()
            for field in merged:
                if field in ("claim", "conditions", "units", "symbols", "details"):
                    metrics.update((field + "_fidelity", "accuracy"))
                elif field == "note_presence":
                    metrics.update(("note_presence", "accuracy"))
                elif field == "support":
                    metrics.add("evidence_support")
                elif field == "localization":
                    metrics.add("localization")
            if "accuracy" in metrics:
                metrics.add("evidence_support")
            self.assertEqual(set(row["failed_metrics"]), metrics, cid)
            self.assertEqual(len(row["failed_metrics"]), len(metrics), cid)
        for rid, row in self.refs.items():
            mapped = row["candidate_ids"]
            covered = not row["failed_checks"] and bool(mapped) and all(
                not self.candidates[cid]["failed_metrics"] for cid in mapped)
            self.assertEqual(row["covered"], covered, rid)


if __name__ == "__main__":
    unittest.main()
