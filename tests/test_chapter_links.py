import unittest

from scripts.b20.chapter_links import inspect_links


class InspectLinksTests(unittest.TestCase):
    def test_valid_links_and_shared_block_ids_across_notes(self):
        notes = {
            "甲.md": "第一段中文正文 ^blk-1\n[[乙|看乙]] [[丙]]",
            "乙.md": "第二段中文正文 ^blk-1\n[[甲.md#^blk-1|回甲]]",
            "丙.md": "[[甲#^blk-1|再回甲]]\n[[乙.md]]",
        }

        result = inspect_links(notes)

        self.assertEqual(result["links"], 5)
        self.assertEqual(result["blocks"], 2)
        self.assertEqual(
            sorted(result["edges"]),
            sorted([
                ("甲.md", 2, "乙.md", ""),
                ("甲.md", 2, "丙.md", ""),
                ("乙.md", 2, "甲.md", "blk-1"),
                ("丙.md", 1, "甲.md", "blk-1"),
                ("丙.md", 2, "乙.md", ""),
            ]),
        )

    def test_rejects_invalid_links_and_blocks(self):
        cases = [
            ("unclosed", {"甲.md": "[[甲.md"}),
            ("mismatched", {"甲.md": "[[甲.md|说明]"}),
            ("multiline_brackets", {"甲.md": "[[甲.md\n]]"}),
            ("multiline_alias", {"甲.md": "[[甲.md|说\n明]]"}),
            ("directory_escape", {"甲.md": "[[../甲.md]]"}),
            ("duplicate_block", {"甲.md": "第一段 ^dup-1\n第二段 ^dup-1"}),
            ("missing_target", {"甲.md": "[[不存在]]"}),
            ("case_ambiguous", {"Alpha.md": "[[ALPHA]]", "alpha.md": "正文"}),
        ]
        for label, notes in cases:
            with self.subTest(label=label):
                with self.assertRaises(ValueError):
                    inspect_links(notes)

    def test_rejects_complementary_invalid_links_and_blocks(self):
        cases = [
            (
                "missing_block_in_target",
                {
                    "甲.md": "第一段 ^blk-1",
                    "乙.md": "第二段",
                    "丙.md": "[[乙#^blk-1]]",
                },
            ),
            (
                "duplicate_block_in_second_note",
                {
                    "甲.md": "第一段 ^blk-1",
                    "乙.md": "第二段 ^blk-1\n第三段 ^blk-1",
                },
            ),
            ("empty_link_anchor", {"甲.md": "第一段 ^blk-1\n[[甲#^]]"}),
            ("empty_block_anchor", {"甲.md": "第一段 ^"}),
            ("backslash_directory_escape", {"甲.md": "[[..\\甲.md]]"}),
            ("extra_closing_bracket", {"甲.md": "[[甲.md]]]"}),
            ("nested_brackets", {"甲.md": "[[甲[[乙]]"}),
            ("empty_alias", {"甲.md": "第一段 ^blk-1\n[[甲#^blk-1|]]"}),
            (
                "dot_md_target_ambiguous",
                {
                    "甲.md": "第一段",
                    "甲.md.md": "第二段",
                    "乙.md": "[[甲.md]]",
                },
            ),
        ]
        for label, notes in cases:
            with self.subTest(label=label):
                with self.assertRaises(ValueError):
                    inspect_links(notes)


if __name__ == "__main__":
    unittest.main()
