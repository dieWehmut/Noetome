"""Synthetic partition and coverage tests for B20-T02; no archived inputs are read."""
from copy import deepcopy
import hashlib
from types import SimpleNamespace
import unittest

from scripts.b20 import t02_coverage


PAGES = {7: "甲abcdef".encode(), 8: "子xyz".encode()}


def _sha(data):
    return hashlib.sha256(data).hexdigest()


def _segment(start, end, *, accepted=False, failed=False, sampled=False, supported=False):
    return {
        "start_byte": start,
        "end_byte": end,
        "accepted": accepted,
        "failed": failed,
        "sampled": sampled,
        "supported": supported,
    }


def _support(page, start, end):
    return {
        "physical_page": page,
        "utf8_start": start,
        "utf8_end": end,
        "quote_sha256": _sha(PAGES[page][start:end]),
    }


def _evidence(relation, page, start, end):
    return {
        "relation": relation,
        "evidence": {
            "page_number": page,
            "start_byte": start,
            "end_byte": end,
            "excerpt_sha256": _sha(PAGES[page][start:end]),
        },
    }


def _sample():
    candidate = [
        {
            "id": "c1",
            "payload": {
                "evidence": [
                    _evidence("supports", 8, 5, 6),
                    _evidence("supports", 7, 3, 7),
                    _evidence("supports", 7, 7, 9),
                    _evidence("qualifies", 7, 0, 3),
                    _evidence("refutes", 8, 0, 3),
                ]
            },
        },
        {
            "id": "c2",
            "payload": {
                "evidence": [
                    _evidence("supports", 7, 0, 3),
                    _evidence("supports", 8, 4, 5),
                ]
            },
        },
    ]
    data = SimpleNamespace(
        pages=dict(PAGES),
        reference={
            "atoms": [
                {"id": "r1", "supports": [_support(8, 0, 6), _support(7, 0, 9)]},
                {"id": "r2", "supports": [_support(7, 3, 8)]},
            ]
        },
        candidate={"atoms": candidate},
    )
    trace = {
        "units": {
            "u1": {"page": 7, "state": "accepted", "start_byte": 0, "end_byte": 4,
                   "frozen_stratum": "S6"},
            "u2": {"page": 7, "state": "failed", "start_byte": 3, "end_byte": 7,
                   "frozen_stratum": None},
            "u3": {"page": 7, "state": "accepted", "start_byte": 7, "end_byte": 9,
                   "frozen_stratum": None},
            "u4": {"page": 8, "state": "failed", "start_byte": 0, "end_byte": 3,
                   "frozen_stratum": "S1"},
            "u5": {"page": 8, "state": "accepted", "start_byte": 4, "end_byte": 6,
                   "frozen_stratum": None},
        },
        "references": {"r1": {"candidate_ids": ["c1"]}, "r2": {"candidate_ids": []}},
    }
    return data, trace


class PartitionTests(unittest.TestCase):
    def test_partition_clips_merges_and_keeps_gaps(self):
        result = t02_coverage.partition(b"0123456789", 2, 9, [
            ("sampled", 8, 9),
            ("supported", 7, 10),
            ("accepted", 6, 8),
            ("failed", 6, 8),
            ("sampled", 9, 10),
            ("accepted", 4, 5),
            ("accepted", 0, 4),
            ("failed", 0, 2),
            ("failed", 6, 8),
            ("accepted", 2, 3),
        ])

        self.assertEqual(result, [
            _segment(2, 5, accepted=True),
            _segment(5, 6),
            _segment(6, 7, accepted=True, failed=True),
            _segment(7, 8, accepted=True, failed=True, supported=True),
            _segment(8, 9, sampled=True, supported=True),
        ])
        for segment in result:
            self.assertEqual(set(segment), {
                "start_byte", "end_byte", "accepted", "failed", "sampled", "supported",
            })
            self.assertIs(type(segment["start_byte"]), int)
            self.assertIs(type(segment["end_byte"]), int)
            for key in ("accepted", "failed", "sampled", "supported"):
                self.assertIs(type(segment[key]), bool)

    def test_partition_returns_uncovered_selection(self):
        self.assertEqual(
            t02_coverage.partition(b"abcdef", 0, 4, []),
            [_segment(0, 4)],
        )
        self.assertEqual(
            t02_coverage.partition(
                b"abcdef", 1, 4, [("accepted", 0, 1), ("failed", 4, 6)]
            ),
            [_segment(1, 4)],
        )

    def test_partition_handles_multibyte_boundaries(self):
        page = "甲A乙".encode()
        self.assertEqual(
            t02_coverage.partition(page, 0, len(page), [
                ("failed", 4, 7),
                ("accepted", 3, 4),
                ("accepted", 0, 3),
            ]),
            [_segment(0, 4, accepted=True), _segment(4, 7, failed=True)],
        )
        for start, end in [(1, 7), (0, 2), (0, 5), (5, 7)]:
            with self.subTest(start=start, end=end), self.assertRaises(ValueError):
                t02_coverage.partition(page, start, end, [])
        for window in [
            ("accepted", 0, 2),
            ("accepted", 1, 3),
            ("accepted", 4, 6),
            ("accepted", 5, 7),
        ]:
            with self.subTest(window=window), self.assertRaises(ValueError):
                t02_coverage.partition(page, 0, len(page), [window])

    def test_partition_rejects_invalid_utf8(self):
        for page, start, end in [
            (b"\xff", 0, 1),
            (b"a\xe4\xbd", 0, 3),
            (b"ab\xff", 0, 2),
        ]:
            with self.subTest(page=page), self.assertRaises(ValueError):
                t02_coverage.partition(page, start, end, [])

    def test_partition_rejects_bad_bounds_and_kinds(self):
        for bounds in [
            (True, 4), (False, 4), (0, True), ("1", 4), (1.0, 4), (1, "4"), (1, 4.0),
            (-1, 4), (1, -2), (0, 7), (7, 8), (2, 2), (4, 2),
        ]:
            with self.subTest(bounds=bounds), self.assertRaises(ValueError):
                t02_coverage.partition(b"abcdef", *bounds, [])
        for window in [
            ("supports", 0, 2),
            ("unknown", 0, 2),
            ("accepted", True, 2),
            ("accepted", False, 2),
            ("accepted", 0, True),
            ("accepted", 0.0, 2),
            ("accepted", 0, "2"),
            ("accepted", -1, 2),
            ("accepted", 0, -2),
            ("accepted", 0, 7),
            ("accepted", 2, 2),
            ("accepted", 4, 2),
        ]:
            with self.subTest(window=window), self.assertRaises(ValueError):
                t02_coverage.partition(b"abcdef", 1, 5, [window])

    def test_partition_enforces_window_limit(self):
        windows = [("accepted", 0, 2)] * 4096
        self.assertEqual(
            t02_coverage.partition(b"ab", 0, 2, windows),
            [_segment(0, 2, accepted=True)],
        )
        with self.assertRaises(ValueError):
            t02_coverage.partition(b"ab", 0, 2, windows + [("failed", 0, 2)])


class CoverageTests(unittest.TestCase):
    def test_coverage_reports_cross_page_parts_in_original_order(self):
        data, trace = _sample()
        self.assertEqual(t02_coverage.coverage(data, trace), {
            "r1": [
                {
                    "page": 8,
                    "start_byte": 0,
                    "end_byte": 6,
                    "quote_sha256": _sha(PAGES[8]),
                    "parts": [
                        _segment(0, 3, failed=True, sampled=True),
                        _segment(3, 4),
                        _segment(4, 5, accepted=True),
                        _segment(5, 6, accepted=True, supported=True),
                    ],
                },
                {
                    "page": 7,
                    "start_byte": 0,
                    "end_byte": 9,
                    "quote_sha256": _sha(PAGES[7]),
                    "parts": [
                        _segment(0, 3, accepted=True, sampled=True),
                        _segment(3, 4, accepted=True, failed=True, sampled=True,
                                 supported=True),
                        _segment(4, 7, failed=True, supported=True),
                        _segment(7, 9, accepted=True, supported=True),
                    ],
                },
            ],
            "r2": [
                {
                    "page": 7,
                    "start_byte": 3,
                    "end_byte": 8,
                    "quote_sha256": _sha(PAGES[7][3:8]),
                    "parts": [
                        _segment(3, 4, accepted=True, failed=True, sampled=True),
                        _segment(4, 7, failed=True),
                        _segment(7, 8, accepted=True),
                    ],
                },
            ],
        })

    def test_coverage_rejects_bad_reference_bindings(self):
        def digest_mismatch(data, trace):
            data.reference["atoms"][0]["supports"][0]["quote_sha256"] = "0" * 64

        def split_codepoint(data, trace):
            support = data.reference["atoms"][1]["supports"][0]
            support.update(utf8_start=1, quote_sha256=_sha(PAGES[7][1:8]))

        def out_of_bounds(data, trace):
            support = data.reference["atoms"][1]["supports"][0]
            support.update(utf8_end=10, quote_sha256=_sha(PAGES[7][3:10]))

        def missing_page(data, trace):
            data.reference["atoms"][1]["supports"][0]["physical_page"] = 99

        for name, mutate in [
            ("digest", digest_mismatch),
            ("split", split_codepoint),
            ("bounds", out_of_bounds),
            ("page", missing_page),
        ]:
            data, trace = _sample()
            mutate(data, trace)
            with self.subTest(name=name), self.assertRaises(ValueError):
                t02_coverage.coverage(data, trace)

    def test_coverage_rejects_bad_used_evidence_bindings(self):
        def digest_mismatch(data, trace):
            evidence = data.candidate["atoms"][0]["payload"]["evidence"][0]["evidence"]
            evidence["excerpt_sha256"] = "0" * 64

        def split_codepoint(data, trace):
            evidence = data.candidate["atoms"][0]["payload"]["evidence"][0]["evidence"]
            evidence.update(start_byte=1, end_byte=3, excerpt_sha256=_sha(PAGES[8][1:3]))

        def out_of_bounds(data, trace):
            evidence = data.candidate["atoms"][0]["payload"]["evidence"][0]["evidence"]
            evidence.update(end_byte=99, excerpt_sha256=_sha(PAGES[8][5:99]))

        for name, mutate in [
            ("digest", digest_mismatch),
            ("split", split_codepoint),
            ("bounds", out_of_bounds),
        ]:
            data, trace = _sample()
            mutate(data, trace)
            with self.subTest(name=name), self.assertRaises(ValueError):
                t02_coverage.coverage(data, trace)

    def test_coverage_rejects_missing_or_duplicate_ids(self):
        def duplicate_reference(data, trace):
            data.reference["atoms"].append(deepcopy(data.reference["atoms"][1]))

        def duplicate_candidate(data, trace):
            data.candidate["atoms"].append(deepcopy(data.candidate["atoms"][1]))

        def unknown_candidate(data, trace):
            trace["references"]["r1"]["candidate_ids"] = ["c1", "missing-candidate"]

        def duplicate_candidate_link(data, trace):
            trace["references"]["r1"]["candidate_ids"] = ["c1", "c1"]

        def unknown_reference(data, trace):
            trace["references"]["missing-reference"] = {"candidate_ids": []}

        for name, mutate in [
            ("duplicate_reference", duplicate_reference),
            ("duplicate_candidate", duplicate_candidate),
            ("unknown_candidate", unknown_candidate),
            ("duplicate_candidate_link", duplicate_candidate_link),
            ("unknown_reference", unknown_reference),
        ]:
            data, trace = _sample()
            mutate(data, trace)
            with self.subTest(name=name), self.assertRaises(ValueError):
                t02_coverage.coverage(data, trace)


if __name__ == "__main__":
    unittest.main()
