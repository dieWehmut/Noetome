"""Scan only knowledge Markdown, never a whole Vault or its separate source index."""
import argparse
import json
import re
from pathlib import Path


PATTERNS = {
    "source_headings": r"^## +.*\.pdf\b",
    "physical_pages": r"物理页|第\s*[0-9]+\s*页",
    "pdf_links": r"\.pdf#page=",
    "source_links": r"查看原文|查看原页",
    "blocks": r"(?<!\S)\^nt-",
    "technical": r"\.pdf\b|\.md\b|#page=|\^nt-|\[\^|<!--|%%|<[^>]+>|[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}",
    "labels": r"^\s*(?:[-*] +)?(?:限定条件|测量条件|数值)\s*[:：]",
}


def scan(text):
    return {k: len(re.findall(pattern, text, re.M | re.I)) for k, pattern in PATTERNS.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("notes", nargs="+", type=Path)
    bad = False
    for path in parser.parse_args().notes:
        counts = scan(path.read_text(encoding="utf-8-sig"))
        print(json.dumps(counts, sort_keys=True))
        bad |= any(counts.values())
    return int(bad)


if __name__ == "__main__":
    raise SystemExit(main())
