"""Check the chapter reader's text-free receipt without opening any private files."""

import json
import unittest

from scripts.b20 import t02, t02_reader, t02_sources
from scripts.b20.extract_t01_fixtures import digest


class PublicReaderTests(unittest.TestCase):
    def test_receipt_keeps_the_unsigned_baseline_and_all_pages(self):
        receipt = json.loads(t02_reader.RECEIPT.read_bytes())
        raw = t02.TRACE.read_bytes()
        trace = json.loads(raw)
        self.assertEqual(receipt["trace_sha256"], digest(raw))
        self.assertEqual(receipt["run_id"], trace["historical_ai"]["run_id"])
        self.assertEqual(receipt["source_sha256"], trace["historical_ai"]["source_sha256"])
        self.assertEqual(set(receipt["page_bytes"]), {str(p) for p in range(34, 57)})
        self.assertEqual(sum(receipt["page_bytes"].values()), 77563)
        self.assertEqual(receipt["new_run"], "not_run")
        self.assertEqual(receipt["human_signed"], 0)
        self.assertIs(receipt["gate_passed"], False)
        self.assertIs(receipt["scientific_pass_claim"], False)
        # Independently derived from a per-byte mask on the original frozen pages.
        self.assertEqual(receipt["coverage_sha256"],
                         "674923f546c3bc46fc4e473f72f5fb07117299d1e6f50893816cb73d9ad538a6")

    def test_frozen_sample_union_for_every_necessary_gap(self):
        _, _, book, _ = t02_sources.public_inputs()
        trace = json.loads(t02.TRACE.read_bytes())
        gaps = trace["historical_ai"]["necessary_gaps"]
        summary = json.loads(t02_reader.RECEIPT.read_bytes())["coverage"]
        self.assertEqual(set(summary["by_gap"]), set(gaps))
        self.assertEqual(summary["all"]["references"], 173)
        self.assertEqual(summary["all"]["passages"], 176)
        self.assertEqual(summary["necessary_gaps"]["sampled"], {"full": 4, "partial": 7, "none": 3})
        for item in book["items"]:
            rid = item["id"]
            if rid not in gaps:
                continue
            with self.subTest(rid=rid):
                # An entire quote may fit the union but no single sampled unit.
                self.assertFalse(trace["references"][rid]["containing_units"])
                totals = {"bytes": 0, "accepted": 0, "failed": 0, "sampled": 0}
                for span in item["supports"]:
                    positions = set(range(span["utf8_start"], span["utf8_end"]))
                    totals["bytes"] += len(positions)
                    seen = {key: set() for key in ("accepted", "failed", "sampled")}
                    for unit in trace["units"].values():
                        if unit["page"] == span["physical_page"]:
                            overlap = positions.intersection(range(unit["start_byte"], unit["end_byte"]))
                            seen[unit["state"]].update(overlap)
                            if unit["frozen_stratum"]:
                                seen["sampled"].update(overlap)
                    for key, offsets in seen.items():
                        totals[key] += len(offsets)
                observed = summary["by_gap"][rid]
                self.assertEqual(totals, {k: observed[k] for k in totals})
                self.assertLessEqual(observed["supported"], observed["accepted"])
                if not item["candidate_ids"]:
                    self.assertEqual(observed["supported"], 0)
