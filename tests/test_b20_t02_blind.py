"""Offline synthetic tests for the B20-T02 blind review packet."""
import copy
import hashlib
import json
import re
import secrets
import unittest
from unittest import mock

from scripts.b20 import t02_blind

BLANK_REVIEW = {
    "reviewer": "",
    "signature": "",
    "decided_at_utc": "",
    "comment": "",
    "options": ["支持", "部分", "不支持"],
    "decision": "",
}
UNIT_REVIEW = {**BLANK_REVIEW, "options": ["有遗漏", "未发现遗漏", "待核"]}
LABEL = re.compile(r"[0-9a-f]{24}\Z")
SEALED = {"reference:R1": "1a" * 12, "candidate:C9": "2b" * 12, "candidate:C2": "3c" * 12}


class BlindPacketTests(unittest.TestCase):
    def setUp(self):
        self.units = {
            "u-alpha": {"page": 12, "text": "Enzymes accelerate reactions. Catalysis lowers the barrier."},
            "u-beta": {"page": 3, "text": "Membranes are fluid. Lipids move laterally."},
            "u-empty": {"page": 7, "text": "No claim was extracted from this page."},
        }
        self.entries = [
            {"unit_id": "u-alpha", "side": "reference", "id": "R1", "claim": "Enzymes accelerate reactions.",
             "qualifiers": ["in water"], "quotes": ["Enzymes accelerate reactions."]},
            {"unit_id": "u-alpha", "side": "candidate", "id": "C9", "claim": "Catalysis lowers the barrier.",
             "qualifiers": [], "quotes": ["Catalysis lowers the barrier.", "Enzymes accelerate reactions."]},
            {"unit_id": "u-beta", "side": "candidate", "id": "C2", "claim": "Lipids move laterally.",
             "qualifiers": [], "quotes": ["Lipids move laterally."]},
        ]

    def test_packet_is_json_and_only_exposes_whitelisted_fields(self):
        for unit in self.units.values():
            unit.update(source_sha256="SHA-MARKER", run_id="RUN-MARKER")
        for entry in self.entries:
            entry.update(run="RUN-MARKER", before="BEFORE-MARKER", after="AFTER-MARKER", error_code="ERR-MARKER")
        tokens = ["1a" * 12, "2b" * 12, "3c" * 12]
        with mock.patch.object(t02_blind.secrets, "token_hex", side_effect=tokens):
            index, sheets, key = t02_blind.make_packet(self.units, self.entries)
        public = json.dumps([index, sheets], ensure_ascii=False)
        for marker in ("SHA-MARKER", "RUN-MARKER", "BEFORE-MARKER", "AFTER-MARKER", "ERR-MARKER",
                       "R1", "C9", "C2", "reference", "candidate"):
            self.assertNotIn(marker, public)
        self.assertEqual([set(item) for item in index], [{"unit_id", "page", "review"}] * 3)
        self.assertEqual([set(sheet) for sheet in sheets], [{"unit_id", "page", "text", "rows"}] * 3)
        rows = [row for sheet in sheets for row in sheet["rows"]]
        self.assertEqual([set(row) for row in rows], [{"label", "claim", "qualifiers", "quotes", "review"}] * 3)
        self.assertEqual(key, SEALED)
        self.assertEqual(len(key), 3)
        self.assertIsInstance(json.dumps(key), str)

    def test_units_follow_sha256_order_not_page_or_name_order(self):
        index, sheets, _ = t02_blind.make_packet(self.units, self.entries)
        expected = sorted(self.units, key=lambda name: hashlib.sha256(name.encode()).hexdigest())
        self.assertEqual([item["unit_id"] for item in index], expected)
        self.assertEqual([sheet["unit_id"] for sheet in sheets], expected)
        self.assertEqual([item["page"] for item in index], [self.units[name]["page"] for name in expected])
        self.assertEqual([sheet["text"] for sheet in sheets], [self.units[name]["text"] for name in expected])
        self.assertNotEqual(expected, sorted(self.units))
        self.assertNotEqual(expected, sorted(self.units, key=lambda name: self.units[name]["page"]))

    def test_rows_follow_label_order_and_labels_come_from_token_hex(self):
        tokens = ["f" * 24, "0" * 24, "a" * 24]
        with mock.patch.object(t02_blind.secrets, "token_hex", side_effect=tokens) as draw:
            _, sheets, key = t02_blind.make_packet(self.units, self.entries)
        self.assertEqual(draw.call_args_list, [mock.call(12)] * 3)
        self.assertEqual(key, {"reference:R1": "f" * 24, "candidate:C9": "0" * 24, "candidate:C2": "a" * 24})
        alpha = next(sheet for sheet in sheets if sheet["unit_id"] == "u-alpha")
        self.assertEqual([row["label"] for row in alpha["rows"]], ["0" * 24, "f" * 24])
        self.assertEqual(alpha["rows"][0]["claim"], "Catalysis lowers the barrier.")
        self.assertEqual(alpha["rows"][0]["qualifiers"], [])
        self.assertEqual(alpha["rows"][0]["quotes"], ["Catalysis lowers the barrier.", "Enzymes accelerate reactions."])
        self.assertEqual(alpha["rows"][1]["claim"], "Enzymes accelerate reactions.")
        self.assertEqual(alpha["rows"][1]["qualifiers"], ["in water"])
        beta = next(sheet for sheet in sheets if sheet["unit_id"] == "u-beta")
        self.assertEqual([row["label"] for row in beta["rows"]], ["a" * 24])
        self.assertEqual(beta["rows"][0]["quotes"], ["Lipids move laterally."])

    def test_collision_redraws_until_labels_are_globally_unique(self):
        tokens = ["ab" * 12, "ab" * 12, "cd" * 12, "ef" * 12]
        with mock.patch.object(t02_blind.secrets, "token_hex", side_effect=tokens) as draw:
            _, _, key = t02_blind.make_packet(self.units, self.entries)
        self.assertEqual(draw.call_count, 4)
        self.assertEqual(len(key), 3)
        self.assertEqual(sorted(set(key.values())), sorted(key.values()))
        self.assertEqual(key["reference:R1"], "ab" * 12)

    def test_exhausted_label_source_fails_instead_of_looping(self):
        with mock.patch.object(t02_blind.secrets, "token_hex", return_value="ab" * 12) as draw:
            with self.assertRaisesRegex(ValueError, "unique label"):
                t02_blind.make_packet(self.units, self.entries)
        self.assertEqual(draw.call_count, 1 + t02_blind._MAX_LABEL_DRAWS)

    def test_fresh_labels_are_unique_hex_and_sealed_key_reproduces_the_packet(self):
        with mock.patch.object(t02_blind.secrets, "token_hex", wraps=secrets.token_hex) as draw:
            index, sheets, key = t02_blind.make_packet(self.units, self.entries)
        self.assertEqual(draw.call_args_list, [mock.call(12)] * 3)
        self.assertEqual(len(set(key.values())), 3)
        for label in key.values():
            self.assertRegex(label, LABEL)
        with mock.patch.object(t02_blind.secrets, "token_hex",
                               side_effect=AssertionError("sealed labels must not be redrawn")):
            again = t02_blind.make_packet(self.units, self.entries, labels=key)
            shuffled = t02_blind.make_packet(self.units, list(reversed(self.entries)), labels=key)
        self.assertEqual(again, (index, sheets, key))
        self.assertEqual(json.dumps(again, ensure_ascii=False), json.dumps((index, sheets, key), ensure_ascii=False))
        self.assertEqual(shuffled[:2], (index, sheets))
        self.assertEqual(shuffled[2], key)
        self.assertIsNot(again[2], key)

    def test_empty_units_are_kept(self):
        index, sheets, _ = t02_blind.make_packet(self.units, self.entries)
        empty = next(sheet for sheet in sheets if sheet["unit_id"] == "u-empty")
        self.assertEqual(empty, {"unit_id": "u-empty", "page": 7, "text": self.units["u-empty"]["text"],
                                 "rows": []})
        self.assertIn("u-empty", [item["unit_id"] for item in index])
        _, sheets, key = t02_blind.make_packet(self.units, [])
        self.assertEqual(key, {})
        self.assertEqual([row for sheet in sheets for row in sheet["rows"]], [])
        self.assertEqual(len(sheets), 3)
        self.assertEqual(t02_blind.make_packet(self.units, [], labels={})[2], {})
        self.assertEqual(t02_blind.make_packet({}, []), ([], [], {}))

    def test_every_review_is_an_independent_blank_form(self):
        index, sheets, _ = t02_blind.make_packet(self.units, self.entries)
        reviews = [item["review"] for item in index] + [row["review"] for sheet in sheets for row in sheet["rows"]]
        self.assertEqual(len(reviews), 6)
        self.assertEqual(reviews, [UNIT_REVIEW] * 3 + [BLANK_REVIEW] * 3)
        self.assertEqual(len({id(review) for review in reviews}), len(reviews))
        self.assertEqual(len({id(review["options"]) for review in reviews}), len(reviews))
        reviews[0]["reviewer"] = "someone"
        reviews[0]["options"].append("其它")
        self.assertEqual(reviews[1:], [UNIT_REVIEW] * 2 + [BLANK_REVIEW] * 3)

    def test_inputs_are_not_mutated_and_outputs_do_not_alias_inputs(self):
        before = copy.deepcopy((self.units, self.entries))
        index, sheets, key = t02_blind.make_packet(self.units, self.entries)
        self.assertEqual((self.units, self.entries), before)
        for sheet in sheets:
            sheet["text"] = "changed"
            for row in sheet["rows"]:
                row["qualifiers"].append("changed")
                row["quotes"].append("changed")
        index[0]["review"]["decision"] = "支持"
        key["reference:R1"] = "changed"
        self.assertEqual((self.units, self.entries), before)
        self.assertTrue(all(row["review"] == BLANK_REVIEW for sheet in sheets for row in sheet["rows"]))

    def test_quotes_must_be_unique_verbatim_hits_in_their_own_unit(self):
        def packet(text, quotes, unit_id="u-alpha"):
            units = {"u-alpha": {"page": 1, "text": text}, "u-beta": {"page": 2, "text": "abc"}}
            entry = {"unit_id": unit_id, "side": "reference", "id": "R1", "claim": "c", "qualifiers": [],
                     "quotes": quotes}
            return t02_blind.make_packet(units, [entry])

        rejected = {
            "overlapping": ("aaa", ["aa"], "exactly once"),
            "repeated": ("aXaXa", ["aX"], "exactly once"),
            "empty": ("abc", [""], "nonempty text"),
            "blank": ("a b", [" "], "nonempty text"),
            "absent": ("abc", ["abd"], "exactly once"),
            "trimmed would hit": ("is neutral here", ["neutral  "], "exactly once"),
            "normalized would hit": ("caf\u00e9", ["cafe\u0301"], "exactly once"),
            "other unit only": ("xyz", ["abc"], "exactly once"),
            "second quote absent": ("abc", ["abc", "cba"], "exactly once"),
            "no quotes": ("abc", [], "must not be empty"),
        }
        for name, (text, quotes, pattern) in rejected.items():
            with self.subTest(name):
                with self.assertRaisesRegex(ValueError, pattern):
                    packet(text, quotes)
        for text, quote in (("is  neutral here", " neutral "), ("pH 7.0\nH2O", "pH 7.0\nH2O"), ("A. B.", "B.")):
            with self.subTest(quote=quote):
                _, sheets, _ = packet(text, [quote])
                sheet = next(item for item in sheets if item["unit_id"] == "u-alpha")
                self.assertEqual(sheet["text"], text)
                self.assertEqual(sheet["rows"][0]["quotes"], [quote])
        _, sheets, _ = packet("xyz", ["abc"], "u-beta")
        self.assertEqual(next(item for item in sheets if item["unit_id"] == "u-beta")["rows"][0]["quotes"], ["abc"])

    def test_duplicate_side_and_id_is_rejected_but_same_id_on_both_sides_is_not(self):
        with self.assertRaisesRegex(ValueError, "duplicate side and id"):
            t02_blind.make_packet(self.units, self.entries + [copy.deepcopy(self.entries[0])])
        twin = dict(self.entries[0], side="candidate")
        _, _, key = t02_blind.make_packet(self.units, self.entries + [twin])
        self.assertEqual(set(key), set(SEALED) | {"candidate:R1"})

    def test_malformed_inputs_are_rejected(self):
        def bad_entry(**changes):
            entry = dict(copy.deepcopy(self.entries[0]), id="R2")
            entry.update(changes)
            return self.entries + [entry]

        def bad_unit(**changes):
            units = copy.deepcopy(self.units)
            units["u-alpha"].update(changes)
            return units

        cases = {
            "units not object": ([], self.entries, "units must be an object"),
            "unit not object": ({"u-alpha": "text"}, self.entries, "unit must be an object"),
            "unit id blank": ({" ": {"page": 1, "text": "x"}}, self.entries, "unit key must be nonempty text"),
            "unit id not text": ({7: {"page": 1, "text": "x"}}, self.entries, "unit key must be nonempty text"),
            "page text": (bad_unit(page="12"), self.entries, "unit page must be an integer"),
            "page bool": (bad_unit(page=True), self.entries, "unit page must be an integer"),
            "page float": (bad_unit(page=12.0), self.entries, "unit page must be an integer"),
            "page zero": (bad_unit(page=0), self.entries, "unit page must be positive"),
            "page negative": (bad_unit(page=-1), self.entries, "unit page must be positive"),
            "blank source": (bad_unit(text="  "), self.entries, "unit text must be nonempty"),
            "page missing": (bad_unit(page=None), self.entries, "unit page must be an integer"),
            "text missing": (bad_unit(text=None), self.entries, "unit text must be a string"),
            "text not text": (bad_unit(text=7), self.entries, "unit text must be a string"),
            "entries not array": (self.units, {}, "entries must be an array"),
            "entry not object": (self.units, ["x"], "entry must be an object"),
            "unknown unit": (self.units, bad_entry(unit_id="u-missing"), "entry unit_id is not a packet unit"),
            "entry unit id not text": (self.units, bad_entry(unit_id=7), "entry unit_id must be nonempty text"),
            "bad side": (self.units, bad_entry(side="gold"), "entry side must be reference or candidate"),
            "side missing": (self.units, bad_entry(side=None), "entry side must be reference or candidate"),
            "side not text": (self.units, bad_entry(side=["reference"]), "entry side must be reference or candidate"),
            "id blank": (self.units, bad_entry(id=""), "entry id must be nonempty text"),
            "id not text": (self.units, bad_entry(id=7), "entry id must be nonempty text"),
            "claim blank": (self.units, bad_entry(claim=" "), "entry claim must be nonempty text"),
            "claim missing": (self.units, bad_entry(claim=None), "entry claim must be nonempty text"),
            "qualifiers not array": (self.units, bad_entry(qualifiers="in water"),
                                     "entry qualifiers must be a list of nonempty text"),
            "qualifier not text": (self.units, bad_entry(qualifiers=[7]),
                                   "entry qualifiers must be a list of nonempty text"),
            "qualifier blank": (self.units, bad_entry(qualifiers=[" "]),
                                "entry qualifiers must be a list of nonempty text"),
            "quotes not array": (self.units, bad_entry(quotes="Enzymes accelerate reactions."),
                                 "entry quotes must be a list of nonempty text"),
            "quote not text": (self.units, bad_entry(quotes=[7]),
                               "entry quotes must be a list of nonempty text"),
        }
        for name, (units, entries, pattern) in cases.items():
            with self.subTest(name):
                with self.assertRaisesRegex(ValueError, pattern):
                    t02_blind.make_packet(units, entries)

    def test_sealed_labels_must_match_exactly(self):
        def sealed(**changes):
            labels = dict(SEALED)
            labels.update(changes)
            return labels

        mismatch = "sealed labels must match side:id exactly"
        malformed = "sealed label must be 24 lowercase hex digits"
        cases = {
            "not object": ([], mismatch),
            "empty": ({}, mismatch),
            "missing": ({name: label for name, label in SEALED.items() if name != "candidate:C2"}, mismatch),
            "extra": (sealed(**{"candidate:C3": "9" * 24}), mismatch),
            "duplicate": (sealed(**{"candidate:C2": SEALED["reference:R1"]}), "sealed labels must be unique"),
            "uppercase": (sealed(**{"reference:R1": SEALED["reference:R1"].upper()}), malformed),
            "short": (sealed(**{"reference:R1": "a" * 23}), malformed),
            "long": (sealed(**{"reference:R1": "a" * 25}), malformed),
            "non hex": (sealed(**{"reference:R1": "g" * 24}), malformed),
            "trailing newline": (sealed(**{"reference:R1": "a" * 24 + "\n"}), malformed),
            "not text": (sealed(**{"reference:R1": 1}), malformed),
        }
        for name, (labels, pattern) in cases.items():
            with self.subTest(name):
                with self.assertRaisesRegex(ValueError, pattern):
                    t02_blind.make_packet(self.units, self.entries, labels)
        _, sheets, key = t02_blind.make_packet(self.units, self.entries, labels=SEALED)
        self.assertEqual(key, SEALED)
        self.assertIsNot(key, SEALED)
        key["reference:R1"] = "changed"
        self.assertEqual(SEALED["reference:R1"], "1a" * 12)
        alpha = next(sheet for sheet in sheets if sheet["unit_id"] == "u-alpha")
        self.assertEqual([row["label"] for row in alpha["rows"]], [SEALED["reference:R1"], SEALED["candidate:C9"]])

    def test_packet_is_built_without_file_io(self):
        with mock.patch("builtins.open", side_effect=AssertionError("file I/O is forbidden")):
            index, sheets, key = t02_blind.make_packet(self.units, self.entries)
        self.assertEqual(len(key), 3)
        self.assertEqual(len(index), 3)
        self.assertEqual(len(sheets), 3)


if __name__ == "__main__":
    unittest.main()
