"""Offline reader structure and exact UTF-8 reconstruction on synthetic input."""

from copy import deepcopy
from hashlib import sha256
from html.parser import HTMLParser
import unittest

from scripts.b20 import t02_reading
from scripts.b20.t02_coverage import partition


class Document(HTMLParser):
    def __init__(self, raw):
        super().__init__()
        self.ids, self.links, self.tags, self.classes = [], [], set(), set()
        self.regions = {"page-text": [], "passage": []}
        self.collect = None
        self.feed(raw.decode("utf-8"))
        self.close()

    def handle_starttag(self, tag, attrs):
        self.tags.add(tag)
        props = dict(attrs)
        if "id" in props:
            self.ids.append(props["id"])
        if "href" in props:
            self.links.append(props["href"])
        if tag == "meta" and props.get("http-equiv") == "Content-Security-Policy":
            self.policy = props["content"]
        classes = props.get("class", "").split()
        self.classes.update(classes)
        for name in self.regions:
            if name in classes:
                self.collect = name
                self.regions[name].append("")

    def handle_data(self, data):
        if self.collect:
            self.regions[self.collect][-1] += data

    def handle_endtag(self, tag):
        if tag == "div":
            self.collect = None


class ReadingTests(unittest.TestCase):
    def setUp(self):
        self.attack = '<script src="https://invalid.example">&</script>'
        self.pages = {8: b"no references", 6: ("\n甲<&>\r\n" + self.attack).encode(), 7: b"a word"}
        self.items = [dict(id="R1", physical_page=6, classification="necessary",
                           effective_claim=self.attack, conditions=[self.attack],
                           units=["mg"], exceptions=[], unknowns=["missing"])]
        row = dict(candidate_ids=[self.attack], covered=False, failed_checks=["units", self.attack])
        self.trace = {"historical_ai": {"necessary_gaps": ["R1"]}, "references": {"R1": row}}
        self.spans = {"R1": []}
        for page, start in ((7, 2), (6, 0)):
            raw = self.pages[page]
            windows = [("failed", start, start + 1), ("sampled", start, len(raw)),
                       ("supported", start + 1, len(raw))]
            self.spans["R1"].append(dict(page=page, start_byte=start, end_byte=len(raw),
                                         quote_sha256=sha256(raw[start:]).hexdigest(),
                                         parts=partition(raw, start, len(raw), windows)))

    def render(self):
        return t02_reading.render(self.pages, self.items, self.trace, self.spans)

    def test_distinct_source_pages_and_each_passage_in_original_order(self):
        before = deepcopy((self.pages, self.items, self.trace, self.spans))
        first = self.render()
        self.assertEqual(first, self.render())
        self.assertEqual(before, (self.pages, self.items, self.trace, self.spans))
        doc = Document(first)
        self.assertEqual(doc.regions["page-text"], [self.pages[n].decode() for n in (6, 7, 8)])
        self.assertEqual(doc.regions["passage"], ["word", self.pages[6].decode()])
        self.assertTrue({"supported", "sampled", "failed"} <= doc.classes)
        self.assertIn("必要缺口", first.decode())
        self.assertIn("待核", first.decode())

    def test_only_resolvable_local_links_and_no_active_content(self):
        doc = Document(self.render())
        self.assertIn("default-src 'none'", doc.policy)
        self.assertFalse({"script", "iframe", "form", "img", "link", "base"} & doc.tags)
        self.assertEqual(len(doc.ids), len(set(doc.ids)))
        self.assertTrue({"#page-6", "#page-7", "#page-8", "#R1"} <= set(doc.links))
        self.assertFalse(set(doc.links) - {"#" + key for key in doc.ids})

    def test_duplicate_anchor_or_dangling_gap_fails(self):
        self.items.append(self.items[0])
        with self.assertRaises(ValueError):
            self.render()
        self.items.pop()
        self.trace["historical_ai"]["necessary_gaps"] = ["R2"]
        with self.assertRaises(ValueError):
            self.render()
