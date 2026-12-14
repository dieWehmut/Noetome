"""Synthetic source-binding failures. No archived material is read by these cases."""
import unittest
from copy import deepcopy

from scripts.b20 import t02_sources as source
from scripts.b20.extract_t01_fixtures import digest


class TextBindingTests(unittest.TestCase):
    def setUp(self):
        self.page = "题\nΔT = 4 K。\n例外".encode()
        self.text = "ΔT = 4 K。"
        self.start = len("题\n".encode())
        self.end = self.start + len(self.text.encode())
        self.unit = dict(unit_id="u", page_number=37, source_id="actual", source_sha256="sha",
                         page_sha256="page", start_byte=self.start, end_byte=self.end, text=self.text)
        self.evidence = dict(self.unit, quote=self.text, excerpt_sha256=digest(self.text.encode()),
                             request_id="request", evidence_id="e")
        del self.evidence["text"]
        self.support = dict(physical_page=37, page_text_sha256=digest(self.page),
                            source_id="reference", page_sha256="other-revision", quote=self.text,
                            quote_sha256=digest(self.text.encode()), utf8_start=self.start, utf8_end=self.end)

    def test_page_revision_may_differ_but_text_and_source_must_match(self):
        def locate(support):
            return source.reference_locations([support], "reference", {37: self.page}, {"u": self.unit})
        self.assertEqual(locate(self.support), (["u"], ["u"]))
        for attr, wrong in [("source_id", "actual"), ("page_text_sha256", "page"),
                            ("quote_sha256", "x"), ("utf8_end", self.end - 1),
                            ("utf8_start", -1), ("utf8_start", False), ("quote", "ΔT = 4 K")]:
            with self.subTest(attr=attr), self.assertRaises(ValueError):
                locate(dict(self.support, **{attr: wrong}))

    def test_focus_inside_unit_does_not_shorten_multi_span_support(self):
        extra = deepcopy(self.support)
        extra.update(quote="例外", utf8_start=self.end + 1, utf8_end=len(self.page),
                     quote_sha256=digest("例外".encode()))
        self.assertEqual(source.reference_locations([self.support, extra], "reference",
                                                    {37: self.page}, {"u": self.unit}), (["u"], []))
        # A matching focus may help navigation but cannot replace its full context.
        large = dict(self.support, focus=self.support, utf8_start=0, utf8_end=len(self.page),
                     quote=self.page.decode(), quote_sha256=digest(self.page))
        self.assertEqual(source.reference_locations([large], "reference", {37: self.page},
                                                    {"u": self.unit}), (["u"], []))

    def test_wrong_identity_window_and_overlapping_occurrence_fail(self):
        source.check_evidence(self.evidence, self.unit, "request")
        for attr, wrong in [("source_id", "reference"), ("source_sha256", "other"),
                            ("page_number", 38), ("page_sha256", "other"), ("unit_id", "other"),
                            ("start_byte", self.start - 1), ("end_byte", self.end + 1),
                            ("excerpt_sha256", "other"), ("request_id", "other")]:
            with self.subTest(attr=attr), self.assertRaises(ValueError):
                source.check_evidence(dict(self.evidence, **{attr: wrong}), self.unit, "request")
        unit = dict(self.unit, text="aaa", start_byte=0, end_byte=3)
        overlap = dict(self.evidence, start_byte=0, end_byte=2, quote="aa", excerpt_sha256=digest(b"aa"))
        with self.assertRaises(ValueError):
            source.check_evidence(overlap, unit, "request")
        with self.assertRaises(ValueError):
            source.check_evidence(dict(overlap, start_byte=1, end_byte=3), unit, "request")

    def test_only_the_pinned_pending_workbook_is_a_baseline(self):
        _, _, book, status = source.public_inputs()
        self.assertEqual(source.pending_counts(book, status)["effective_text_denominator"], 0)
        for fields in [{"status": "signed", "reviewer": "someone"}, {"signature_slot": "x"}]:
            modified = deepcopy(book)
            modified["items"][0]["human_review"].update(fields)
            with self.assertRaises(ValueError):
                source.pending_counts(modified, status)
        modified = deepcopy(book)
        modified["items"][0]["classification"] = "altered"
        with self.assertRaises(ValueError):
            source.pending_counts(modified, status)
        with self.assertRaises(ValueError):
            source.pending_counts(book, dict(status, pending_frozen_ids=status["pending_frozen_ids"][1:]))
        refs = status["pending_item_refs"]
        altered = dict(book, items=[dict(book["items"][0], item_sha256="0" * 64)] + book["items"][1:])
        for case, (changed_book, changed_status) in enumerate([
                (altered, status), (book, dict(status, pending_item_refs=refs[1:])),
                (book, dict(status, pending_item_refs=refs[:-1] + refs[:1])),
                (book, dict(status, signed_item_refs=refs[:1]))]):
            with self.subTest(case=case), self.assertRaises(ValueError):
                source.pending_counts(changed_book, changed_status)
