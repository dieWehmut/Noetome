"""Inspect cross-note links and block ids in offline draft notes."""

import re

_BLOCK_LINE = re.compile(r" \^(\S*)\Z")
_BLOCK_ID = re.compile(r"[A-Za-z0-9-]+\Z")


def _parse_link(inner: str, notes: dict[str, str]) -> tuple[str, str]:
    parts = inner.split("|")
    if len(parts) > 2:
        raise ValueError("invalid link alias")
    if len(parts) == 2 and (not parts[1] or "#" in parts[1] or "^" in parts[1]):
        raise ValueError("invalid link alias")
    body = parts[0]
    if "#" in body:
        target, anchor = body.split("#", 1)
        if not anchor.startswith("^") or not _BLOCK_ID.fullmatch(anchor[1:]):
            raise ValueError("invalid block anchor")
        block = anchor[1:]
    else:
        target, block = body, ""
    if not target.strip() or "/" in target or "\\" in target or target in (".", ".."):
        raise ValueError("empty or escaping link target")
    if "^" in target:
        raise ValueError("invalid link target")
    matches = [name for name in (target, target + ".md") if name in notes]
    if len(matches) != 1:
        raise ValueError("missing or ambiguous link target")
    return matches[0], block


def _line_links(line: str) -> list[str]:
    links, index = [], 0
    while index < len(line):
        if line.startswith("[[", index):
            end = line.find("]]", index + 2)
            if end < 0 or any(c in line[index + 2 : end] for c in "[]"):
                raise ValueError("malformed link brackets")
            links.append(line[index + 2 : end])
            index = end + 2
        elif line[index] in "[]":
            raise ValueError("malformed link brackets")
        else:
            index += 1
    return links


def inspect_links(notes: dict[str, str]) -> dict:
    if not isinstance(notes, dict):
        raise ValueError("notes must be a dict")
    for name, text in notes.items():
        if (
            not isinstance(name, str) or not isinstance(text, str)
            or not name.endswith(".md") or "/" in name or "\\" in name
        ):
            raise ValueError("invalid note name or text")
    if len({name.casefold() for name in notes}) != len(notes):
        raise ValueError("case-ambiguous note names")

    blocks = {}
    for name, text in notes.items():
        blocks[name] = set()
        for line in text.splitlines():
            match = _BLOCK_LINE.search(line)
            if match is None:
                continue
            block = match.group(1)
            if not _BLOCK_ID.fullmatch(block) or block in blocks[name]:
                raise ValueError("invalid or duplicate block id")
            blocks[name].add(block)

    edges = []
    for source, text in notes.items():
        for number, line in enumerate(text.splitlines(), 1):
            for inner in _line_links(line):
                target, block = _parse_link(inner, notes)
                if block and block not in blocks[target]:
                    raise ValueError("missing block target")
                edges.append((source, number, target, block))
    return {"links": len(edges), "blocks": sum(map(len, blocks.values())), "edges": edges}
