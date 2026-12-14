import copy
import json
import tempfile
import unittest
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import patch

from scripts.b20 import t02_sources as source


class ReviewPartsTest(unittest.TestCase):
    def setUp(self):
        tempdir = tempfile.TemporaryDirectory()
        self.addCleanup(tempdir.cleanup)
        self.repo = Path(tempdir.name)
        self.fingerprints = {
            "reference_sha256": "reference-sha",
            "errata_sha256": "errata-sha",
            "candidate_sha256": "candidate-sha",
        }
        part_rows = {
            1: {"expected": [{"id": "e1"}], "candidates": [{"id": "c1"}], "inventory": []},
            2: {"expected": [{"id": "e2"}], "candidates": [{"id": "c2"}], "inventory": [{"id": "i2"}]},
            3: {"expected": [{"id": "e3"}], "candidates": [{"id": "c3"}], "inventory": []},
            4: {"expected": [], "candidates": [], "inventory": []},
        }
        self.parts = {}
        self.pins = []
        self.listings = []
        for number in range(1, 5):
            rows = copy.deepcopy(part_rows[number])
            path = self.repo / "parts" / f"part-{number}.json"
            pin = {
                "part": number,
                "path": str(path),
                "sha256": f"sha-{number}",
                "bytes": 100 + number,
                "independent": True,
                "entries": {key: len(rows[key]) for key in ("expected", "candidates", "inventory")},
                "input_fingerprints": dict(self.fingerprints),
            }
            self.pins.append(pin)
            self.listings.append({
                "part": number,
                "reviewer": f"reviewer-{number}",
                "review_sha256": pin["sha256"],
            })
            self.parts[path] = {
                "part": number,
                "reviewer": f"reviewer-{number}",
                "independent": True,
                "input_fingerprints": dict(self.fingerprints),
                **rows,
            }
        self.manifest = {
            "reference": {"sha256": self.fingerprints["reference_sha256"]},
            "errata": {"sha256": self.fingerprints["errata_sha256"]},
            "candidate": {"sha256": self.fingerprints["candidate_sha256"]},
            "paths": {"repo_root": str(self.repo)},
            "review_parts": self.pins,
        }
        self.review = {
            "independent_parts": self.listings,
            **{
                key: [row for number in range(1, 5) for row in part_rows[number][key]]
                for key in ("expected", "candidates", "inventory")
            },
        }
        repo_patch = patch.object(source.t01, "REPO", self.repo)
        repo_patch.start()
        self.addCleanup(repo_patch.stop)

    @contextmanager
    def pinned_mock(self, parts=None):
        payloads = {
            path: json.dumps(part).encode()
            for path, part in (self.parts if parts is None else parts).items()
        }
        with patch.object(source, "pinned", side_effect=lambda path, _sha, _limit: payloads[path]) as mocked:
            yield mocked

    def test_valid_synthetic_parts_pass(self):
        with self.pinned_mock() as mocked:
            source._review_parts(self.manifest, self.review)
        self.assertEqual(mocked.call_count, 4)

    def test_duplicate_manifest_fields_and_reviewers_rejected_before_open(self):
        manifest = copy.deepcopy(self.manifest)
        review = copy.deepcopy(self.review)
        manifest["review_parts"][1] = copy.deepcopy(manifest["review_parts"][0])
        review["independent_parts"][1] = copy.deepcopy(review["independent_parts"][0])
        review.update(
            expected=[{"id": "e1"}, {"id": "e1"}, {"id": "e3"}],
            candidates=[{"id": "c1"}, {"id": "c1"}, {"id": "c3"}],
            inventory=[],
        )
        with self.pinned_mock() as mocked:
            with self.assertRaises(ValueError):
                source._review_parts(manifest, review)
        mocked.assert_not_called()

        manifest = copy.deepcopy(self.manifest)
        review = copy.deepcopy(self.review)
        manifest["review_parts"][1]["sha256"] = manifest["review_parts"][0]["sha256"]
        review["independent_parts"][1]["review_sha256"] = manifest["review_parts"][0]["sha256"]
        with self.pinned_mock() as mocked:
            with self.assertRaises(ValueError):
                source._review_parts(manifest, review)
        mocked.assert_not_called()

        manifest = copy.deepcopy(self.manifest)
        review = copy.deepcopy(self.review)
        parts = copy.deepcopy(self.parts)
        manifest["review_parts"][1]["part"] = 1
        review["independent_parts"][1]["part"] = 1
        parts[Path(manifest["review_parts"][1]["path"])]["part"] = 1
        with self.pinned_mock(parts) as mocked:
            with self.assertRaises(ValueError):
                source._review_parts(manifest, review)
        mocked.assert_not_called()

        manifest = copy.deepcopy(self.manifest)
        review = copy.deepcopy(self.review)
        parts = copy.deepcopy(self.parts)
        parts[Path(manifest["review_parts"][1]["path"])]["reviewer"] = "reviewer-1"
        review["independent_parts"][1]["reviewer"] = "reviewer-1"
        with self.pinned_mock(parts) as mocked:
            with self.assertRaises(ValueError):
                source._review_parts(manifest, review)
        mocked.assert_not_called()

    def test_non_integer_parts_and_non_independent_pins_rejected_before_open(self):
        for bad_part in (2.0, True):
            manifest = copy.deepcopy(self.manifest)
            review = copy.deepcopy(self.review)
            parts = copy.deepcopy(self.parts)
            path = Path(manifest["review_parts"][1]["path"])
            manifest["review_parts"][1]["part"] = bad_part
            review["independent_parts"][1]["part"] = bad_part
            parts[path]["part"] = bad_part
            with self.subTest(part=bad_part), self.pinned_mock(parts) as mocked:
                with self.assertRaises(ValueError):
                    source._review_parts(manifest, review)
            mocked.assert_not_called()
        for bad_independent in (False, 1):
            manifest = copy.deepcopy(self.manifest)
            manifest["review_parts"][0]["independent"] = bad_independent
            with self.subTest(independent=bad_independent), self.pinned_mock() as mocked:
                with self.assertRaises(ValueError):
                    source._review_parts(manifest, self.review)
            mocked.assert_not_called()

    def test_missing_or_duplicated_rows_rejected(self):
        missing = copy.deepcopy(self.review)
        missing["expected"].pop(0)
        duplicated = copy.deepcopy(self.review)
        duplicated["candidates"].append(copy.deepcopy(duplicated["candidates"][0]))
        parts = copy.deepcopy(self.parts)
        parts[Path(self.manifest["review_parts"][1]["path"])]["inventory"] = []
        for label, review, variant in (
            ("missing-row", missing, None),
            ("duplicate-row", duplicated, None),
            ("short-part", self.review, parts),
        ):
            with self.subTest(case=label), self.pinned_mock(variant):
                with self.assertRaises(ValueError):
                    source._review_parts(self.manifest, review)

    def test_misordered_parts_and_cross_group_rows_rejected(self):
        reordered = copy.deepcopy(self.review)
        reordered["independent_parts"][1], reordered["independent_parts"][2] = (
            reordered["independent_parts"][2],
            reordered["independent_parts"][1],
        )
        with self.pinned_mock():
            with self.assertRaises(ValueError):
                source._review_parts(self.manifest, reordered)

        swapped_groups = copy.deepcopy(self.review)
        swapped_groups["expected"], swapped_groups["candidates"] = (
            swapped_groups["candidates"],
            swapped_groups["expected"],
        )
        with self.pinned_mock():
            with self.assertRaises(ValueError):
                source._review_parts(self.manifest, swapped_groups)

    def test_three_way_part_binding_preserved(self):
        mutations = (
            ("part", 9),
            ("part", True),
            ("part", 1.0),
            ("reviewer", "someone-else"),
            ("independent", False),
            ("input_fingerprints", {}),
        )
        for field, value in mutations:
            parts = copy.deepcopy(self.parts)
            path = Path(self.manifest["review_parts"][0]["path"])
            parts[path][field] = value
            with self.subTest(field=field), self.pinned_mock(parts):
                with self.assertRaises(ValueError):
                    source._review_parts(self.manifest, self.review)
        for bad_number in (True, 1.0):
            review = copy.deepcopy(self.review)
            review["independent_parts"][0]["part"] = bad_number
            with self.subTest(listed=bad_number), self.pinned_mock(), self.assertRaises(ValueError):
                source._review_parts(self.manifest, review)


if __name__ == "__main__":
    unittest.main()
