from copy import deepcopy
import unittest

from scripts.b20.t02_trace import build_trace


class TestBuildTrace(unittest.TestCase):
    def inputs(self):
        report = {
            "expected_results": [
                {
                    "id": "a",
                    "covered": False,
                    "review": {
                        "id": "a",
                        "checks": {"claim": "fail"},
                        "candidate_ids": ["c"],
                    },
                }
            ],
            "inventory_results": [],
            "candidate_results": [
                {"id": "c", "review": {"id": "c", "checks": {"support": "fail"}}},
                {"id": "u", "review": {"id": "u", "checks": {"claim": "pass"}}},
            ],
            "metrics": {
                "recall": {"failed_ids": ["a"]},
                "accuracy": {"failed_ids": ["c"]},
            },
        }
        workbook = {
            "items": [
                {
                    "kind": "atom",
                    "id": "a",
                    "candidate_ids": ["c"],
                    "classification": "necessary",
                    "item_sha256": "x",
                    "ai_checks": {"claim": "fail"},
                }
            ]
        }

        return report, workbook

    def test_candidate_trace(self):
        trace = build_trace(*self.inputs())
        candidate = trace["candidates"]["c"]

        self.assertEqual(candidate["inherited"], {"atom:a": ["claim"]})
        self.assertEqual(candidate["failed_metrics"], ["accuracy"])
        self.assertEqual(candidate["failed_checks"], ["support"])
        self.assertEqual(trace["candidates"]["u"]["references"], [])

    def test_mismatched_pairs_and_duplicate_ids_cannot_shift_failures(self):
        for group in ("expected_results", "candidate_results", "items"):
            report, workbook = self.inputs()
            records = (workbook if group == "items" else report)[group]
            records.append(deepcopy(records[0]))
            with self.subTest(duplicate=group), self.assertRaises(ValueError):
                build_trace(report, workbook)
        for group in ("expected_results", "candidate_results"):
            report, workbook = self.inputs()
            report[group][0]["review"]["id"] = "other"
            with self.subTest(wrong_review=group), self.assertRaises(ValueError):
                build_trace(report, workbook)
        for edits in ({"candidate_ids": []}, {"ai_checks": {"claim": "pass"}}, {"kind": "visual"}):
            report, workbook = self.inputs()
            workbook["items"][0].update(edits)
            with self.subTest(changed=edits), self.assertRaises(ValueError):
                build_trace(report, workbook)

    def test_invalid_candidate_targets_even_when_both_records_agree(self):
        for ids in (["absent"], ["c", "c"]):
            report, workbook = self.inputs()
            report["expected_results"][0]["review"]["candidate_ids"] = ids
            workbook["items"][0]["candidate_ids"] = ids
            with self.subTest(links=ids), self.assertRaises(ValueError):
                build_trace(report, workbook)
            report, workbook = self.inputs()
            report["metrics"]["accuracy"]["failed_ids"] = ids
            with self.subTest(failed=ids), self.assertRaises(ValueError):
                build_trace(report, workbook)

    def test_inventory_and_unmapped_reference_can_share_a_local_name(self):
        report, workbook = self.inputs()
        review = report["expected_results"][0]["review"]
        report["inventory_results"].append({"id": "a", "kind": "visual", "review": deepcopy(review)})
        workbook["items"].append(dict(workbook["items"][0], kind="visual"))
        review["candidate_ids"] = []
        workbook["items"][0]["candidate_ids"] = []
        trace = build_trace(report, workbook)
        self.assertEqual(trace["references"]["a"]["candidate_ids"], [])
        self.assertFalse(trace["references"]["a"]["covered"])
        candidate = trace["candidates"]["c"]
        self.assertEqual(candidate["references"], [])
        self.assertEqual(candidate["inventory"], ["visual:a"])
        self.assertEqual(candidate["inherited"], {"visual:a": ["claim"]})


if __name__ == "__main__":
    unittest.main()
