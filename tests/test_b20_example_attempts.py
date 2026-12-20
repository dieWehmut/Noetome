import copy
import unittest

from scripts.b20.chapter_attempts import check_attempts


KEY = "sample"
BOOK = {
    "sources": [{"id": name, "pages": [[], []]} for name in ("alpha", "beta")],
    "candidates": [{"source": "alpha", "page": 1} for _ in range(3)]
    + [{"source": "beta", "page": 1}],
    "failures": [
        {"source": "alpha", "page": 2, "line": 1, "reason": "虚拟失败原因甲"},
        {"source": "beta", "page": 2, "line": 1, "reason": "虚拟失败原因乙"},
    ],
}


def confirmed(run, page, raw_count):
    unit = f"{run}-{page}"
    return (
        dict(run=run, page=page, unit=unit, status="confirmed"),
        dict(run=run, page=page, unit=unit, request=unit, state="confirmed",
             raw_count=raw_count, receipt=None, simulated=True),
    )


def failed(run, page, line, reason):
    unit = f"{run}-{page}-{line}"
    return (
        dict(run=run, page=page, line=line, unit=unit, status="failed"),
        dict(run=run, page=page, line=line, unit=unit, request=unit,
             state="failed", reason=reason, raw_count=None, receipt=None,
             simulated=True),
    )


ROWS = [
    confirmed("sample-alpha", 1, 3),
    confirmed("sample-beta", 1, 1),
    failed("sample-alpha", 2, 1, "虚拟失败原因甲"),
    failed("sample-beta", 2, 1, "虚拟失败原因乙"),
]
DATA = {"units": [unit for unit, _ in ROWS], "attempts": [attempt for _, attempt in ROWS]}


class CheckAttemptsTests(unittest.TestCase):
    def assert_rejected(self, mutate):
        data = copy.deepcopy(DATA)
        mutate(data)
        with self.assertRaises(ValueError):
            check_attempts(copy.deepcopy(BOOK), KEY, data)

    def assert_cases_rejected(self, *cases):
        for label, mutate in cases:
            with self.subTest(label):
                self.assert_rejected(mutate)

    def test_valid_two_source_example_with_line_zero_and_failures(self):
        self.assertIsNone(
            check_attempts(copy.deepcopy(BOOK), KEY, copy.deepcopy(DATA))
        )

    def test_rejects_invalid_simulated_flag(self):
        self.assert_cases_rejected(
            ("false", lambda d: d["attempts"][0].update(simulated=False)),
            ("missing", lambda d: d["attempts"][2].pop("simulated")),
            ("non_boolean", lambda d: d["attempts"][3].update(simulated=1)),
        )

    def test_rejects_added_deleted_or_duplicated_units(self):
        added, _ = confirmed("sample-alpha", 2, 1)
        self.assert_cases_rejected(
            ("added", lambda d: d["units"].append(copy.deepcopy(added))),
            ("deleted", lambda d: d["units"].pop(0)),
            ("duplicated", lambda d: d["units"].append(copy.deepcopy(d["units"][1]))),
        )

    def test_rejects_added_deleted_or_duplicated_attempts(self):
        _, added = confirmed("sample-alpha", 2, 1)
        self.assert_cases_rejected(
            ("added", lambda d: d["attempts"].append(copy.deepcopy(added))),
            ("deleted", lambda d: d["attempts"].pop(0)),
            ("duplicated", lambda d: d["attempts"].append(copy.deepcopy(d["attempts"][0]))),
        )

    def test_rejects_forged_failure_reasons(self):
        def swap_reasons(data):
            attempts = data["attempts"]
            attempts[2]["reason"], attempts[3]["reason"] = (
                attempts[3]["reason"],
                attempts[2]["reason"],
            )

        self.assert_cases_rejected(
            ("changed", lambda d: d["attempts"][2].update(reason="伪造的失败原因")),
            ("swapped", swap_reasons),
        )

    def test_rejects_bool_used_as_int(self):
        cases = [
            ("units", 1, "page"),
            ("attempts", 1, "page"),
            ("attempts", 1, "raw_count"),
            ("units", 3, "line"),
            ("attempts", 3, "line"),
        ]
        for section, index, field in cases:
            with self.subTest(section=section, index=index, field=field):
                self.assert_rejected(
                    lambda d, s=section, i=index, f=field: d[s][i].update({f: True})
                )

    def test_rejects_forged_receipts(self):
        self.assert_cases_rejected(
            ("confirmed", lambda d: d["attempts"][0].update(receipt={"id": "伪造回执"})),
            ("failed", lambda d: d["attempts"][2].update(receipt="receipt-1")),
        )

    def test_rejects_line_zero_undercount(self):
        self.assert_rejected(lambda d: d["attempts"][0].update(raw_count=2))


if __name__ == "__main__":
    unittest.main()
