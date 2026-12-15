"""Check the unsigned public receipt without opening private pages or any blind key."""
import json
import unittest

from scripts.b20 import t02, t02_desk, t02_packet, t02_sources
from scripts.b20.extract_t01_fixtures import digest, encoded


class DeskReceiptTests(unittest.TestCase):
    def test_text_free_desk_matches_trace_and_prior_named_material(self):
        raw = t02_desk.RECEIPT.read_bytes()
        receipt = json.loads(raw)
        history = json.loads(t02.TRACE.read_bytes())
        prior = json.loads(t02.TRACE.with_name("named-review-receipt.json").read_bytes())
        _, _, book, status = t02_sources.public_inputs()
        items = [i for i in book["items"] if i["kind"] == "atom"]
        links = [cid for i in items for cid in i["candidate_ids"]]
        counts = dict(pages=len({u["page"] for u in history["units"].values()}),
                      references=len(items), passages=sum(len(i["supports"]) for i in items),
                      necessary_gaps=len(history["historical_ai"]["necessary_gaps"]),
                      unmapped=sum(not i["candidate_ids"] for i in items), linked_candidates=len(set(links)),
                      candidate_links=len(links),
                      evidence_displays=sum(len(history["candidates"][cid]["evidence_ids"]) for cid in links),
                      errata=[i["id"] for i in items if i["errata"]])
        self.assertEqual(counts["evidence_displays"], prior["candidate_evidence_occurrences"])
        self.assertEqual(counts["candidate_links"], prior["candidate_link_occurrences"])
        binding = {key: prior[key] for key in ("workbook_id", "workbook_sha256", "reference_sha256",
                                               "errata_sha256", "trace_sha256")}
        binding["source_sha256"] = history["historical_ai"]["source_sha256"]
        self.assertEqual(binding["workbook_sha256"], status["workbook"]["sha256"])
        self.assertEqual(binding["trace_sha256"], digest(t02.TRACE.read_bytes()))
        doc = receipt["document"]
        self.assertEqual(set(doc), {"bytes", "filename", "sha256"})
        self.assertEqual(doc["filename"], t02_desk.FILE_NAME)
        self.assertTrue(0 < doc["bytes"] <= t02_packet.LIMIT)
        self.assertRegex(doc["sha256"], r"^[a-f0-9]{64}$")
        expected = dict(schema_version=1, kind="unsigned_named_text_desk", blind=False, binding=binding,
                        counts=counts, document=doc, run_id=history["historical_ai"]["run_id"],
                        human_signed=0, gate_passed=False, scientific_pass_claim=False, new_run="not_run")
        self.assertEqual(raw, encoded(expected) + b"\n")
