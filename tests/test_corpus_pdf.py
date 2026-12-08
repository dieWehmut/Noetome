"""Independently authored PDF operators exercise the real resumable worker."""
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
WORKER = ROOT / "sidecars/corpus_pdf/worker.py"
spec = importlib.util.spec_from_file_location("corpus_pdf_worker", WORKER)
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


def author_pdf(path, pages, *, outline=False, padding=0):
    """Write explicit PDF objects/xref; expected values never come from parser.

    Each page is (content operators, extra page dictionary fields). Optional
    sparse padding gives a large file without allocating its entire contents.
    """
    objects = [b"", b"", b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
               b"<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 1 >>\nstream\n\x00\nendstream"]
    page_ids = []
    for content, extra in pages:
        page_id = len(objects) + 1
        page_ids.append(page_id)
        objects.extend([
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] "
            b"/Resources << /Font << /F1 3 0 R >> /XObject << /Im1 4 0 R >> >> "
            + f"/Contents {page_id + 1} 0 R ".encode() + extra + b" >>",
            b"<< /Length " + str(len(content)).encode() + b" >>\nstream\n" + content + b"\nendstream",
        ])
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R"
    if outline:
        oid = len(objects) + 1
        objects[0] += f" /Outlines {oid} 0 R".encode()
        objects.extend([
            f"<< /Type /Outlines /First {oid+1} 0 R /Last {oid+1} 0 R /Count 1 >>".encode(),
            f"<< /Title (Authored Chapter) /Parent {oid} 0 R /Dest [{page_ids[-1]} 0 R /Fit] >>".encode(),
        ])
    objects[0] += b" >>"
    objects[1] = b"<< /Type /Pages /Count " + str(len(pages)).encode() + b" /Kids ["
    objects[1] += b" ".join(f"{n} 0 R".encode() for n in page_ids) + b"] >>"
    with path.open("wb") as output:
        output.write(b"%PDF-1.7\n")
        if padding:
            output.seek(padding)
            output.write(b"\n")
        offsets = [0]
        for n, obj in enumerate(objects, 1):
            offsets.append(output.tell())
            output.write(f"{n} 0 obj\n".encode() + obj + b"\nendobj\n")
        xref = output.tell()
        output.write(f"xref\n0 {len(objects)+1}\n0000000000 65535 f \n".encode())
        for offset in offsets[1:]:
            output.write(f"{offset:010d} 00000 n \n".encode())
        output.write(f"trailer\n<< /Size {len(objects)+1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())


def text_page(text):
    return f"BT /F1 12 Tf 30 220 Td ({text}) Tj ET".encode(), b""


class CorpusPdfTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory(prefix="noetome-corpus-pdf-")
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.source = self.root / "selected 中文 café $().pdf"
        self.output = self.root / "output"

    def invoke(self, action, *args, expected=0, source=None):
        selected = source or self.source
        before = selected.stat()
        result = subprocess.run([sys.executable, "-B", "-X", "utf8", str(WORKER), action,
                                 "--input", str(selected), "--output-dir", str(self.output), *map(str, args)],
                                capture_output=True, timeout=60)
        self.assertEqual(result.returncode, expected, result.stderr.decode() + result.stdout.decode())
        after = selected.stat()
        self.assertEqual((before.st_size, before.st_mtime_ns), (after.st_size, after.st_mtime_ns))
        return [json.loads(line) for line in result.stdout.splitlines()]

    def page(self, number):
        return json.loads((self.output / "pages" / f"{number:06d}.json").read_bytes())

    def test_readable_text_source_protection_and_outline(self):
        author_pdf(self.source, [text_page("Alpha beta"), text_page("Second chapter")], outline=True)
        digest = hashlib.sha256(self.source.read_bytes()).hexdigest()
        self.invoke("preflight")
        report = json.loads((self.output / "preflight.json").read_bytes())
        self.assertEqual(report["status"], "ready")
        self.assertEqual(report["page_count"], 2)
        self.assertEqual(report["outline"], [{"level": 1, "title": "Authored Chapter", "page_number": 2}])
        self.assertEqual(report["text_sample"][0]["status"], "text_ready")
        events = self.invoke("pages", "--start-page", 1, "--end-page", 1)
        page = self.page(1)
        self.assertEqual(page["text"], "Alpha beta")
        self.assertEqual(page["status"], "text_ready")
        self.assertEqual(page["regions"][0]["ordinal"], 0)
        self.assertEqual(page["regions"][0]["kind"], "text")
        self.assertEqual((page["width_pt"], page["height_pt"]), (200, 300))
        self.assertEqual(events[-1]["processed_pages"], 1)
        self.assertEqual(hashlib.sha256(self.source.read_bytes()).hexdigest(), digest)

    def test_unlimited_file_and_page_inventory_and_late_range(self):
        author_pdf(self.source, [text_page(f"Page {n}") for n in range(1, 161)], padding=65 * 1024 * 1024)
        self.invoke("preflight")
        report = json.loads((self.output / "preflight.json").read_bytes())
        self.assertEqual(report["page_count"], 160)
        self.assertGreater(report["byte_length"], 64 * 1024 * 1024)
        self.assertIsNone(report["limits"]["max_file_bytes"])
        self.assertIsNone(report["limits"]["max_pages"])
        self.assertEqual(len(report["text_sample"]), 3)
        self.invoke("pages", "--start-page", 160)
        self.assertEqual(self.page(160)["text"], "Page 160")
        self.assertEqual(len(list((self.output / "pages").iterdir())), 1)

    def test_default_eight_page_batch_and_resumable_stable_outputs(self):
        author_pdf(self.source, [text_page(f"Page {n}") for n in range(1, 12)])
        events = self.invoke("pages")
        self.assertEqual(events[-1]["processed_pages"], 8)
        first = (self.output / "pages/000001.json").read_bytes()
        self.invoke("pages", "--start-page", 9)
        self.assertEqual(len(list((self.output / "pages").iterdir())), 11)
        self.assertEqual((self.output / "pages/000001.json").read_bytes(), first)
        original = (self.output / "pages/000009.json").read_bytes()
        self.invoke("pages", "--start-page", 9, "--end-page", 9)
        self.assertEqual((self.output / "pages/000009.json").read_bytes(), original)
        self.assertEqual(self.page(11)["text"], "Page 11")

    def test_blank_scan_and_mixed_visual_statuses(self):
        image = b"q 100 0 0 100 30 100 cm /Im1 Do Q"
        author_pdf(self.source, [(b"", b""), (image, b""), (text_page("Caption")[0] + b"\n" + image, b"")])
        self.invoke("pages")
        self.assertEqual([self.page(n)["status"] for n in (1, 2, 3)], ["blank", "needs_ocr", "needs_review"])
        self.assertEqual(self.page(2)["regions"][0]["kind"], "image")
        self.assertEqual(self.page(3)["text"], "Caption")

    def test_scan_with_only_page_number_still_requires_ocr(self):
        image = b"q 200 0 0 300 0 0 cm /Im1 Do Q"
        author_pdf(self.source, [(image + b"\n" + text_page("12")[0], b"")])
        self.invoke("pages")
        self.assertEqual(self.page(1)["status"], "needs_ocr")
        self.assertEqual(self.page(1)["text"], "12")
        self.assertIn("PDF_SPARSE_TEXT_LAYER", {i["code"] for i in self.page(1)["issues"]})

    def test_one_bad_page_does_not_abort_following_page(self):
        author_pdf(self.source, [text_page("Before"), (b"", b"/UserUnit 0"), text_page("After")])
        self.invoke("preflight")
        self.assertEqual(json.loads((self.output / "preflight.json").read_bytes())["page_count"], 3)
        events = self.invoke("pages")
        self.assertEqual([self.page(n)["status"] for n in (1, 2, 3)], ["text_ready", "failed", "text_ready"])
        self.assertEqual(self.page(2)["issues"][0]["code"], "PDF_PAGE_GEOMETRY")
        self.assertEqual(self.page(3)["text"], "After")
        self.assertEqual(events[-1]["counts"]["failed"], 1)

    def test_crop_rotation_and_userunit_have_authored_vector_coordinates(self):
        author_pdf(self.source, [(b"40 60 40 40 re S", f"/CropBox [20 30 180 270] /UserUnit 2 /Rotate {r}".encode())
                                 for r in (0, 90, 180, 270)])
        self.invoke("pages")
        # The PDF rectangle is [40,60,80,100] in bottom-left source coordinates.
        expected = [(40, 340, 120, 420), (60, 40, 140, 120),
                    (200, 60, 280, 140), (340, 200, 420, 280)]
        for number, bounds in enumerate(expected, 1):
            page = self.page(number)
            self.assertEqual(page["regions"][0]["bbox"], list(bounds))
            self.assertEqual((page["width_pt"], page["height_pt"]), (320, 480) if number % 2 else (480, 320))
            self.assertEqual(page["geometry"]["crop_box"], [20, 30, 180, 270])
            self.assertEqual(page["geometry"]["user_unit"], 2)
            self.assertEqual(page["status"], "needs_review")

    def test_columns_keep_segments_and_explicit_review(self):
        content = b"BT /F1 10 Tf 10 220 Td (Left) Tj 130 0 Td (Right) Tj ET"
        author_pdf(self.source, [(content, b"")])
        self.invoke("pages")
        page = self.page(1)
        self.assertEqual([r["text"] for r in page["regions"]], ["Left", "Right"])
        self.assertEqual(page["status"], "needs_review")
        self.assertIn("PDF_COMPLEX_LAYOUT", {i["code"] for i in page["issues"]})

    def test_unknown_unruled_table_preserves_v1_text_and_regions(self):
        content = (b"BT /F1 9 Tf 12 282 Td (7) Tj ET\n"
                   b"BT /F1 8 Tf 12 269 Td (Running) Tj 0 -10 Td (header) Tj ET\n"
                   b"BT /F1 11 Tf 84 280 Td (A stable anchor) Tj "
                   b"0 -12 Td (continues with) Tj 0 -12 Td (two more lines) Tj "
                   b"0 -12 Td (and stops here.) Tj ET")
        author_pdf(self.source, [(content, b"")])
        self.invoke("pages")
        page = self.page(1)
        expected = [("7", 12), ("A stable anchor", 84), ("Running", 12),
                    ("continues with", 84), ("header", 12), ("two more lines", 84),
                    ("and stops here.", 84)]
        self.assertEqual(page["text"], "\n".join(text for text, _ in expected))
        self.assertEqual([(r["text"], r["bbox"][0]) for r in page["regions"]], expected)
        self.assertEqual(page["status"], "needs_review")
        self.assertIn("PDF_COMPLEX_LAYOUT", {i["code"] for i in page["issues"]})

    def test_unknown_figure_preserves_v1_rotated_words(self):
        content = (b"45 95 110 120 re S\n"
                   b"BT /F1 10 Tf 0 1 -1 0 80 120 Tm (Upstream) Tj ET\n"
                   b"BT /F1 10 Tf 0 -1 1 0 120 180 Tm (Downstream) Tj ET\n"
                   b"BT /F1 11 Tf 30 244 Td (Plain body) Tj ET")
        author_pdf(self.source, [(content, b"")])
        self.invoke("pages")
        page = self.page(1)
        self.assertEqual(page["text"], "Plain body\nDownstream\nmaertspU")
        self.assertEqual([r["text"] for r in page["regions"] if r["kind"] == "text"],
                         ["Plain body", "Downstream", "maertspU"])
        self.assertEqual([r["bbox"] for r in page["regions"] if r["kind"] == "vector"],
                         [[45, 85, 155, 205]])
        self.assertEqual(page["status"], "needs_review")
        self.assertTrue({"PDF_TEXT_ORIENTATION", "PDF_VISUAL_CONTENT"}
                        <= {i["code"] for i in page["issues"]})

    def test_frozen_b19_real_header_regions_preserve_body_and_warnings(self):
        # Minimal verbatim text-region samples from the frozen source, not
        # parser-derived expectations for an independently authored PDF.
        cases = {
            37: ("PDF_ANNOTATIONS", "PDF_COMPLEX_LAYOUT", "PDF_VISUAL_CONTENT"),
            41: ("PDF_COMPLEX_LAYOUT", "PDF_FORMULA_TEXT", "PDF_TEXT_ENCODING",
                 "PDF_TEXT_ORIENTATION", "PDF_VISUAL_CONTENT"),
            45: ("PDF_ANNOTATIONS", "PDF_COMPLEX_LAYOUT", "PDF_FORMULA_TEXT", "PDF_VISUAL_CONTENT"),
            49: ("PDF_COMPLEX_LAYOUT", "PDF_FORMULA_TEXT", "PDF_TEXT_ENCODING",
                 "PDF_TEXT_ORIENTATION", "PDF_VISUAL_CONTENT"),
            53: ("PDF_ANNOTATIONS", "PDF_COMPLEX_LAYOUT", "PDF_VISUAL_CONTENT"),
        }
        samples = {
            37: [
                (0, "4", [36.0, 44.036899999999946, 41.00399999999999, 53.036899999999946]),
                (1, "are simple and elegant, whereas others are incredibly complicated. In any", [217.5, 43.98790000000008, 553.4840000000002, 54.98790000000008]),
                (2, "CHAPTER 1 Biochemistry:", [36.0, 57.76990000000001, 136.66879999999998, 65.7699]),
                (3, "case, these structures provide an essential framework for understanding", [217.5, 56.48390000000006, 553.4972, 67.48390000000006]),
                (4, "An Evolving Science", [36.0, 67.7699, 109.18880000000001, 75.7699]),
                (5, "function. We begin our exploration of the interplay between structure and", [217.5, 68.97990000000004, 553.5060000000002, 79.97990000000004]),
            ],
            41: [
                (0, "8", [36.0, 44.0369, 41.004, 53.0369]),
                (1, "2. Hydrogen Bonds . These interactions are largely ionic interactions, with", [217.5, 43.98790000000008, 553.5126000000001, 54.98790000000008]),
                (2, "CHAPTER 1 Biochemistry:", [36.0, 57.7699, 136.6688, 65.7699]),
                (3, "partial charges on nearby atoms attracting one another. Hydrogen bonds are", [217.5, 56.48390000000006, 553.5060000000001, 67.48390000000006]),
                (4, "An Evolving Science", [36.0, 67.7699, 109.1888, 75.7699]),
                (5, "responsible for specific base-pair formation in the DNA double helix. The", [217.5, 68.97990000000004, 553.4950000000002, 79.97990000000004]),
            ],
            45: [
                (0, "12", [36.0, 44.0369, 46.908, 53.0369]),
                (1, "usually assumed to be constant. Thus, a change in the entropy of the", [217.5, 43.98790000000008, 553.5104000000005, 54.98790000000008]),
                (2, "CHAPTER 1 Biochemistry:", [36.0, 57.7699, 136.6688, 65.7699]),
                (3, "surroundings is given by", [217.5, 56.48390000000006, 330.17299999999994, 67.48390000000006]),
                (4, "An Evolving Science", [36.0, 67.7699, 109.1888, 75.7699]),
                (5, "¢S", [316.236, 74.13890000000004, 330.679, 86.9869000000001]),
            ],
            49: [
                (0, "16", [36.0, 44.0369, 46.908, 53.0369]),
                (1, "W e can analyze the effect of the buffer in quantitative terms. The equi-", [232.49670000000003, 43.98790000000008, 553.5031000000001, 54.98790000000008]),
                (2, "CHAPTER 1 Biochemistry:", [36.0, 57.7699, 136.6688, 65.7699]),
                (3, "librium constant for the deprotonation of an acid is", [217.49599999999998, 56.48390000000006, 446.12220000000013, 67.48390000000006]),
                (4, "An Evolving Science", [36.0, 67.7699, 109.1888, 75.7699]),
                (5, "K 5 [H1][A2]y[HA]", [330.114, 73.33690000000001, 440.5445, 87.24090000000001]),
                (28, "Ac e", [110.55612509999997, 221.2562800999999, 137.1123532, 234.2649808]),
                (31, "Hp", [37.51220000000001, 231.543, 45.51220000000001, 241.87099999999998]),
            ],
            53: [
                (0, "20", [36.0, 44.0369, 46.908, 53.0369]),
                (1, "Environmental factors influence human biochemistry", [217.5, 43.718650000000025, 467.00755000000004, 53.968650000000025]),
                (2, "CHAPTER 1 Biochemistry:", [36.0, 57.7699, 136.6688, 65.7699]),
                (3, "Although our genetic makeup (and that of our microbiomes ) is an impor-", [217.5088, 60.33140000000003, 553.5258000000002, 71.33140000000003]),
                (4, "An Evolving Science", [36.0, 67.7699, 109.1888, 75.7699]),
                (5, "tant factor that contributes to disease susceptibility and to other traits,", [217.5, 72.82740000000001, 553.5104000000003, 83.82740000000001]),
            ],
        }
        for number, codes in cases.items():
            with self.subTest(page=number):
                flags = {code: code for code in codes}
                regions = [{"ordinal": ordinal, "kind": "text", "text": text, "bbox": bbox}
                           for ordinal, text, bbox in samples[number]]
                original = [dict(region) for region in regions]
                page = {
                    "status": "needs_review",
                    "text": "\n".join(region["text"] for region in regions),
                    "regions": regions,
                    "issues": [worker.issue(code, code) for code in codes],
                }
                corrected = worker._apply_b19_page_fix(
                    page, number, dict(worker._B19_GEOMETRY),
                    "needs_review", flags, page["text"], regions
                )
                expected = [text for ordinal, text, _ in samples[number]
                            if ordinal not in {0, 2, 4}]
                self.assertEqual(corrected, "\n".join(expected))
                removed_ordinals = {0, 2, 4}
                expected_regions = [
                    {**region, "text": "" if ordinal in removed_ordinals else region["text"]}
                    for ordinal, region in zip((item[0] for item in samples[number]), original)
                ]
                self.assertEqual(regions, expected_regions)
                for ordinal in removed_ordinals:
                    self.assertEqual(regions[ordinal]["text"], "")
                    self.assertEqual(regions[ordinal]["bbox"], original[ordinal]["bbox"])
                    self.assertIsNotNone(regions[ordinal]["bbox"])
                self.assertEqual([item["code"] for item in page["issues"]], list(codes))
                self.assertEqual(page["status"], "needs_review")
                if number == 49:
                    self.assertIn("Ac e\nHp", corrected)


    def test_frozen_b19_space_merge_predicate_is_exact(self):
        merge = worker._b19_space_merge
        self.assertTrue(merge("M embers of both", "Members of both"))
        self.assertTrue(merge("K ey metabolic", "Key metabolic"))
        self.assertTrue(merge("T he discovery", "The discovery"))
        # Only one space may disappear; glyphs and order are otherwise fixed.
        self.assertFalse(merge("K ey metabolic", "K ey metabolic"))
        self.assertFalse(merge("K ey metabolic", "Keymetabolic"))
        self.assertFalse(merge("K ey metabolic", "K ey metabolic "))
        self.assertFalse(merge("Members of both", "M embers of both"))
        self.assertFalse(merge("K ey metabolic", "K ey metabol ic"))
        self.assertTrue(merge("a b c", "ab c"))
        self.assertFalse(merge("ab c", "a bc"))

    def test_frozen_b19_upright_dropcap_merge_preserves_glyphs(self):
        # Faithful drop-cap artifact: a space glyph overlapped by the K initial,
        # then ey touching K (gap 0). A visual rect forces needs_review so the
        # frozen-page gate reaches the glyph witness, as on the real source.
        content = (b"45 95 110 120 re S\n"
                   b"BT /F1 12 Tf 30 220 Td (K) Tj ET\n"
                   b"BT /F1 12 Tf 30 220 Td ( ) Tj ET\n"
                   b"BT /F1 12 Tf 38.004 220 Td (ey metabolic) Tj ET\n"
                   b"BT /F1 12 Tf 30 200 Td (Body line stays.) Tj ET")
        author_pdf(self.source, [(content, b"")])
        self.invoke("pages")
        original = self.page(1)
        target = next(r for r in original["regions"] if r["text"] == "K ey metabolic")
        payload = self.source.read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        entry = (target["ordinal"], target["text"], tuple(target["bbox"]), "Key metabolic")
        rules = {1: (tuple(i["code"] for i in original["issues"]), (entry,))}

        def read_with(expected_digest, selected_rules):
            with (patch.object(worker, "_B19_SOURCE", (len(payload), expected_digest)),
                  patch.object(worker, "_B19_GEOMETRY", original["geometry"]),
                  patch.object(worker, "_B19_PAGES", selected_rules),
                  patch("sys.stdout", new=io.StringIO())):
                worker.run("pages", self.source, self.output, start=1, end=1)
            return self.page(1)

        revised = read_with(digest, rules)
        self.assertIn("Key metabolic", revised["text"].splitlines())
        self.assertNotIn("K ey metabolic", revised["text"].splitlines())
        merged = next(r for r in revised["regions"] if r["ordinal"] == target["ordinal"])
        self.assertEqual(merged["text"], "Key metabolic")
        self.assertEqual(merged["bbox"], target["bbox"])
        self.assertIn("Body line stays.", revised["text"].splitlines())
        # A divergent bbox fails closed and keeps the v1 parse untouched.
        bad = (entry[0], entry[1], (entry[2][0] + 2e-6, *entry[2][1:]), entry[3])
        self.assertEqual(read_with(digest, {1: (rules[1][0], (bad,))}), original)
        # A wrong source digest never applies the merge.
        wrong = ("0" if digest[0] != "0" else "1") + digest[1:]
        self.assertEqual(read_with(wrong, rules), original)

    def test_frozen_b19_merge_witness_rejects_real_space_and_gap(self):
        # A genuine inter-word gap (K at 30, ey at 42, gap 12 > 0.5) must NOT
        # merge: the words do not touch. A visual rect forces needs_review so
        # the gate genuinely reaches the witness instead of the status guard.
        content = (b"45 95 110 120 re S\n"
                   b"BT /F1 12 Tf 30 220 Td (K) Tj ET\n"
                   b"BT /F1 12 Tf 42 220 Td (ey metabolic) Tj ET\n"
                   b"BT /F1 12 Tf 30 200 Td (Body line stays.) Tj ET")
        author_pdf(self.source, [(content, b"")])
        self.invoke("pages")
        original = self.page(1)
        target = next(r for r in original["regions"] if r["text"] == "K ey metabolic")
        payload = self.source.read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        entry = (target["ordinal"], target["text"], tuple(target["bbox"]), "Key metabolic")
        rules = {1: (tuple(i["code"] for i in original["issues"]), (entry,))}
        with (patch.object(worker, "_B19_SOURCE", (len(payload), digest)),
              patch.object(worker, "_B19_GEOMETRY", original["geometry"]),
              patch.object(worker, "_B19_PAGES", rules),
              patch("sys.stdout", new=io.StringIO())):
            worker.run("pages", self.source, self.output, start=1, end=1)
        self.assertEqual(self.page(1), original)

    def test_frozen_b19_gate_requires_same_source_and_complete_page_evidence(self):
        table = (b"BT /F1 9 Tf 12 282 Td (7) Tj ET\n"
                 b"BT /F1 8 Tf 12 269 Td (Running) Tj 0 -10 Td (header) Tj ET\n"
                 b"BT /F1 11 Tf 84 280 Td (A stable anchor) Tj "
                 b"0 -12 Td (continues with) Tj 0 -12 Td (two more lines) Tj "
                 b"0 -12 Td (and stops here.) Tj ET")
        figure = (b"45 95 110 120 re S\n"
                  b"BT /F1 10 Tf 0 1 -1 0 80 120 Tm (Upstream) Tj ET\n"
                  b"BT /F1 10 Tf 0 -1 1 0 120 180 Tm (Downstream) Tj ET\n"
                  b"BT /F1 11 Tf 30 244 Td (Plain body) Tj ET")
        author_pdf(self.source, [(table, b""), (table, b""), (figure, b"")])
        self.invoke("pages")
        original = [self.page(n) for n in (1, 2, 3)]
        payload = self.source.read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        wrong_digest = ("0" if digest[0] != "0" else "1") + digest[1:]
        geometry = original[0]["geometry"]

        def mapped_entry(page, ordinal, old, new):
            region = page["regions"][ordinal]
            self.assertEqual((region["ordinal"], region["kind"], region["text"]), (ordinal, "text", old))
            return ordinal, old, region["bbox"], new

        def issue_codes(page):
            return tuple(i["code"] for i in page["issues"])

        header = tuple(mapped_entry(original[0], n, old, None)
                       for n, old in ((0, "7"), (2, "Running"), (4, "header")))
        btt = mapped_entry(original[2], 2, "maertspU", "Upstream")
        rules = {1: (issue_codes(original[0]), header), 3: (issue_codes(original[2]), (btt,))}

        def read_with(expected_digest, selected_rules, *, expected_geometry=geometry, start=1, end=3):
            with (patch.object(worker, "_B19_SOURCE", (len(payload), expected_digest)),
                  patch.object(worker, "_B19_GEOMETRY", expected_geometry),
                  patch.object(worker, "_B19_PAGES", selected_rules),
                  patch("sys.stdout", new=io.StringIO())):
                self.assertEqual(worker.run("pages", self.source, self.output, start, end), 0)
            return [self.page(n) for n in range(start, end + 1)]

        self.assertEqual(read_with(wrong_digest, rules), original)
        with patch.object(worker, "sha256", side_effect=AssertionError("disjoint range must not hash")):
            self.assertEqual(read_with(digest, rules, start=2, end=2), [original[1]])
        self.assertEqual(read_with(digest, rules, expected_geometry={**geometry, "width_pt": 200.00001}),
                         original)

        ordinal, old, bbox, new = header[-1]
        divergent = (ordinal, old, [bbox[0], bbox[1] + 2e-6, *bbox[2:]], new)
        clockwise = mapped_entry(original[2], 1, "Downstream", "maerts nwoD")
        incomplete = {
            1: (rules[1][0], (*header[:-1], divergent)),
            3: (rules[3][0], (btt, clockwise)),
        }
        self.assertEqual(read_with(digest, incomplete), original)

        revised = read_with(digest, rules)
        revised_flat_text = "A stable anchor\ncontinues with\ntwo more lines\nand stops here."
        omitted = {region["ordinal"] for region in original[0]["regions"]
                   if region["kind"] == "text" and region["text"] not in revised_flat_text.splitlines()}
        self.assertEqual(omitted, {entry[0] for entry in header})
        revised_regions = [{**region, "text": "" if region["ordinal"] in omitted else region["text"]}
                           for region in original[0]["regions"]]
        self.assertEqual(revised[0], {**original[0], "regions": revised_regions, "text":
                         "A stable anchor\ncontinues with\ntwo more lines\nand stops here."})
        for region in revised_regions:
            if region["ordinal"] in omitted:
                self.assertEqual(region["text"], "")
                self.assertIsNotNone(region["bbox"])
        self.assertEqual(revised[1], original[1])
        expected_regions = [{**r, "text": "Upstream"} if r["ordinal"] == btt[0] else r
                            for r in original[2]["regions"]]
        self.assertEqual(revised[2], {**original[2], "regions": expected_regions,
                         "text": "Plain body\nDownstream\nUpstream"})

    def test_standalone_heading_and_table_rows_are_not_regrouped(self):
        heading = (b"BT /F1 16 Tf 12 286 Td (Chapter title) Tj ET\n"
                   b"BT /F1 8 Tf 12 265 Td (Short subtitle) Tj ET\n"
                   b"BT /F1 11 Tf 84 244 Td (Body sentence) Tj 0 -11 Td (keeps its order.) Tj ET")
        left = b"BT /F1 8 Tf 12 277 Td (Label one) Tj 0 -11 Td (Label two) Tj"
        right = b"BT /F1 11 Tf 84 276 Td (Row one value) Tj 0 -11 Td (Row two value) Tj"
        continued = (left + b" 0 -11 Td (Label three) Tj ET\n"
                     + right + b" 0 -11 Td (Row three value) Tj ET")
        ruled = left + b" ET\n" + right + b" ET\n8 274 m 185 274 l S"
        author_pdf(self.source, [(heading, b""), (continued, b""), (ruled, b"")])
        self.invoke("pages")
        normal = self.page(1)
        self.assertEqual(normal["status"], "text_ready")
        self.assertEqual(normal["text"], "Chapter title\nShort subtitle\nBody sentence\nkeeps its order.")
        self.assertEqual([(r["text"], r["bbox"][0]) for r in normal["regions"]],
                         [("Chapter title", 12), ("Short subtitle", 12),
                          ("Body sentence", 84), ("keeps its order.", 84)])
        self.assertLess(normal["regions"][0]["bbox"][1], normal["regions"][2]["bbox"][1])
        for number, rows in ((2, ("one", "two", "three")), (3, ("one", "two"))):
            with self.subTest(page=number):
                table = self.page(number)
                expected = [(text, x) for row in rows
                            for text, x in ((f"Label {row}", 12), (f"Row {row} value", 84))]
                self.assertEqual([(r["text"], r["bbox"][0]) for r in table["regions"] if r["kind"] == "text"],
                                 expected)
                self.assertEqual(table["status"], "needs_review")
                self.assertIn("PDF_COMPLEX_LAYOUT", {i["code"] for i in table["issues"]})
        self.assertEqual([r["bbox"] for r in self.page(3)["regions"] if r["kind"] == "vector"],
                         [[8, 26, 185, 26]])

    def test_damaged_password_and_out_of_range_are_explicit(self):
        self.source.write_bytes(b"not a PDF")
        self.invoke("preflight", expected=2)
        self.assertEqual(json.loads((self.output / "preflight.json").read_bytes())["status"], "failed")
        self.invoke("preflight", expected=2, source=ROOT / "fixtures/pdf-text-v1/encrypted.pdf")
        report = json.loads((self.output / "preflight.json").read_bytes())
        self.assertTrue(report["password_required"])
        self.assertEqual(report["status"], "password_required")
        author_pdf(self.source, [text_page("Only")])
        events = self.invoke("pages", "--start-page", 2, expected=2)
        self.assertEqual(events[-1]["code"], "PDF_PAGE_RANGE")

    def test_atomic_limit_retains_prior_file_and_page_overflow_does_not_abort(self):
        path = self.root / "stable.json"
        path.write_bytes(b"previous\n")
        with self.assertRaisesRegex(worker.WorkerError, "16 MiB"):
            worker.atomic_json(path, {"text": "x" * 1000}, maximum=50)
        self.assertEqual(path.read_bytes(), b"previous\n")
        self.assertFalse(list(self.root.glob(".*.tmp")))
        author_pdf(self.source, [text_page("oversized"), text_page("After")])
        actual_extract = worker.extract_page
        def oversized(pdf, number, object_id, attrs):
            page = actual_extract(pdf, number, object_id, attrs)
            if number == 1:
                page["text"] = "x" * 10000
            return page
        with patch.object(worker, "MAX_PAGE_JSON_BYTES", 2048), patch.object(worker, "extract_page", side_effect=oversized), patch("sys.stdout", new=io.StringIO()):
            self.assertEqual(worker.run("pages", self.source, self.output), 0)
        self.assertEqual(self.page(1)["status"], "failed")
        self.assertEqual(self.page(1)["issues"][0]["code"], "PDF_PAGE_JSON_LIMIT")
        self.assertEqual(self.page(2)["text"], "After")

    def test_never_builds_all_pages_cache_or_reads_whole_input(self):
        import pdfplumber
        author_pdf(self.source, [text_page(f"Page {n}") for n in range(12)])
        original_open = Path.open
        read_sizes = []
        class GuardedFile:
            def __init__(self, wrapped): self.wrapped = wrapped
            def read(self, size=-1):
                self_test.assertGreaterEqual(size, 0, "whole-file read attempted")
                read_sizes.append(size)
                return self.wrapped.read(size)
            def __getattr__(self, name): return getattr(self.wrapped, name)
            def __enter__(self): return self
            def __exit__(self, *args): self.wrapped.close()
        self_test = self
        def guarded_open(path, *args, **kwargs):
            opened = original_open(path, *args, **kwargs)
            return GuardedFile(opened) if path == self.source else opened
        def no_all_pages(_):
            raise AssertionError("all-pages cache used")
        with patch.object(Path, "open", guarded_open), patch.object(pdfplumber.PDF, "pages", property(no_all_pages)), patch("sys.stdout", new=io.StringIO()):
            self.assertEqual(worker.run("pages", self.source, self.output, 2, 3), 0)
        self.assertTrue(read_sizes)
        self.assertEqual(self.page(3)["text"], "Page 2")

    def test_source_replacement_and_truncate_cannot_retarget_parsing(self):
        import pdfplumber
        real_pdf = pdfplumber.PDF
        for mutation in ("replace", "truncate"):
            with self.subTest(mutation=mutation):
                with tempfile.TemporaryDirectory(dir=self.root) as directory:
                    output = Path(directory)
                    author_pdf(self.source, [text_page("Page 0")])
                    original = self.source.read_bytes()
                    digest = hashlib.sha256(original).hexdigest()
                    def checked(_stream, _identity, _start, _end):
                        if mutation == "replace":
                            replacement = output / "replacement.pdf"
                            author_pdf(replacement, [text_page("Page 999")])
                            self.source.unlink()
                            replacement.replace(self.source)
                        else:
                            self.source.write_bytes(b"%PDF-truncated")
                        return True
                    parsed_bytes = []
                    def capture_pdf(stream, *args, **kwargs):
                        parsed_bytes.append(stream.read())
                        stream.seek(0)
                        return real_pdf(stream, *args, **kwargs)
                    with patch.object(worker, "_B19_SOURCE", (len(original), digest)), patch.object(worker, "_B19_PAGES", {1: ((), ())}), patch.object(worker, "_matches_b19_source", checked), patch.object(pdfplumber, "PDF", side_effect=capture_pdf) as parser, patch("sys.stdout", new=io.StringIO()):
                        self.assertEqual(worker.run("pages", self.source, output), 0)
                    parser.assert_called_once()
                    parsed_stream = parser.call_args.args[0]
                    self.assertNotEqual(Path(parsed_stream.name).resolve(), self.source.resolve())
                    self.assertTrue(parsed_stream.closed)
                    self.assertEqual(parsed_bytes, [original])
                    self.assertEqual((output / "pages/000001.json").is_file(), True)
                    self.assertEqual(list(output.glob(".source-*")), [])

    def test_snapshot_matches_bytes_across_source_in_place_rewrite(self):
        import pdfplumber
        real_pdf = pdfplumber.PDF
        author_pdf(self.source, [text_page("Page 0")])
        original = self.source.read_bytes()
        digest = hashlib.sha256(original).hexdigest()
        tampered = bytearray(original)
        position = original.index(b"Page 0")
        tampered[position:position + 6] = b"Page 9"
        def checked(_stream, _identity, _start, _end):
            with self.source.open("r+b") as changed:
                changed.write(tampered)
                changed.flush()
                os.fsync(changed.fileno())
            return True
        parsed_bytes = []
        def capture_pdf(stream, *args, **kwargs):
            parsed_bytes.append(stream.read())
            stream.seek(0)
            return real_pdf(stream, *args, **kwargs)
        with patch.object(worker, "_B19_SOURCE", (len(original), digest)), patch.object(worker, "_B19_PAGES", {1: ((), ())}), patch.object(worker, "_matches_b19_source", checked), patch.object(pdfplumber, "PDF", side_effect=capture_pdf), patch("sys.stdout", new=io.StringIO()):
            self.assertEqual(worker.run("pages", self.source, self.output), 0)
        self.assertEqual(parsed_bytes, [original])
        self.assertEqual(self.source.read_bytes(), bytes(tampered))


if __name__ == "__main__":
    unittest.main()
