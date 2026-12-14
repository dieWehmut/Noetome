"""Exact citation windows for the frozen, already validated chapter snapshot."""
from collections import Counter, defaultdict

from .extract_t01_fixtures import digest, require


LAYERS = ("accepted", "failed", "sampled", "supported")


def citation_counts(passages):
    """Count each cited range independently, including repeated citations."""
    require(passages, "reference without a passage")
    totals = dict.fromkeys(("bytes", *LAYERS), 0)
    for passage in passages:
        cursor, end = passage["start_byte"], passage["end_byte"]
        require(type(cursor) is type(end) is int and 0 <= cursor < end, "invalid passage range")
        totals["bytes"] += end - cursor
        for part in passage["parts"]:
            start, stop = part["start_byte"], part["end_byte"]
            require(type(start) is type(stop) is int and start == cursor < stop <= end,
                    "discontinuous coverage")
            for key in LAYERS:
                require(type(part[key]) is bool, "invalid coverage flag")
                if part[key]:
                    totals[key] += stop - cursor
            cursor = stop
        require(cursor == end, "incomplete coverage")
    return totals


def _bounds(page, start, end):
    require(type(start) is type(end) is int and 0 <= start < end <= len(page), "invalid byte range")
    # The page is valid UTF-8. A boundary may never be on a continuation byte.
    for pos in (start, end):
        require(pos == len(page) or page[pos] & 0xC0 != 0x80, "split UTF-8 code point")


def partition(page, start, end, windows):
    """Sweep clipped endpoints. Count active windows to retain overlapping evidence."""
    require(isinstance(page, bytes) and len(windows) <= 4096, "invalid page or too many windows")
    page.decode("utf-8")
    _bounds(page, start, end)
    events = defaultdict(Counter)
    for kind, left, right in windows:
        require(kind in LAYERS, "invalid range type")
        _bounds(page, left, right)
        left, right = max(left, start), min(right, end)
        if left < right:
            events[left][kind] += 1
            events[right][kind] -= 1
    active = Counter()
    previous = None
    cursor, parts = start, []
    for offset in sorted(events.keys() | {end}):
        if cursor < offset:
            flags = {k: active[k] > 0 for k in LAYERS}
            if flags == previous:
                parts[-1]["end_byte"] = offset
            else:
                parts.append(dict(start_byte=cursor, end_byte=offset, **flags))
            previous = flags
        active.update(events[offset])
        cursor = offset
    return parts


def _page(pages, number):
    require(type(number) is int and number in pages, "unknown page")
    return pages[number]


def _check(pages, number, start, end, sha):
    page = _page(pages, number)
    _bounds(page, start, end)
    require(digest(page[start:end]) == sha, "excerpt digest mismatch")
    return page


def coverage(data, trace):
    """Use the same pinned IR and bidirectional reference mapping as t02.materials."""
    units = defaultdict(list)
    for item in trace["units"].values():
        number, state = item["page"], item["state"]
        start, end = item["start_byte"], item["end_byte"]
        _bounds(_page(data.pages, number), start, end)
        require(state in ("accepted", "failed"), "invalid attempt state")
        units[number].append((state, start, end))
        if item["frozen_stratum"]:
            units[number].append(("sampled", start, end))

    candidates = {}
    for item in data.candidate["atoms"]:
        cid = item["id"]
        require(cid not in candidates, "duplicate candidate")
        support = candidates[cid] = defaultdict(list)
        for edge in item["payload"]["evidence"]:
            if edge["relation"] != "supports":
                continue
            ev = edge["evidence"]
            number, start, end = ev["page_number"], ev["start_byte"], ev["end_byte"]
            _check(data.pages, number, start, end, ev["excerpt_sha256"])
            support[number].append(("supported", start, end))

    result = {}
    for item in data.reference["atoms"]:
        rid = item["id"]
        require(rid not in result and rid in trace["references"] and item["supports"], "invalid reference")
        linked = trace["references"][rid]["candidate_ids"]
        require(len(linked) == len(set(linked)) and set(linked) <= candidates.keys(), "invalid candidate links")
        rows = result[rid] = []
        for span in item["supports"]:
            number = span["physical_page"]
            start, end = span["utf8_start"], span["utf8_end"]
            page = _check(data.pages, number, start, end, span["quote_sha256"])
            windows = units[number].copy()
            for cid in linked:
                windows.extend(candidates[cid].get(number, ()))
            rows.append(dict(page=number, start_byte=start, end_byte=end,
                             quote_sha256=span["quote_sha256"], parts=partition(page, start, end, windows)))
    require(result.keys() == trace["references"].keys(), "missing reference")
    return result
