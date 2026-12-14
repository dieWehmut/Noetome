"""B20-T02 blind review packet: a pure function with no file I/O and no persistence.

make_packet(units, entries, labels=None) -> (index, sheets, key)

index  = [{"unit_id", "page", "review"}] ordered by sha256(unit_id)
sheets = [{"unit_id", "page", "text", "rows"}] in the same order; every row is
         {"label", "claim", "qualifiers", "quotes", "review"} ordered by label
key    = {"side:id": label}, sealed apart from the public packet

Every input error raises ValueError. No human judgement is made or stored here.
"""
import hashlib
import re
import secrets

SIDES = ("reference", "candidate")
DECISIONS = ("支持", "部分", "不支持")
OMISSIONS = ("有遗漏", "未发现遗漏", "待核")
_LABEL = re.compile(r"[0-9a-f]{24}")
_MAX_LABEL_DRAWS = 64


def _require(condition, message):
    if not condition:
        raise ValueError(message)


def _text(value, message):
    _require(isinstance(value, str) and bool(value.strip()), message)
    return value


def _text_list(value, message):
    _require(isinstance(value, list), message)
    for item in value:
        _text(item, message)
    return list(value)


def _blank_review(options):
    return {"reviewer": "", "signature": "", "decided_at_utc": "", "comment": "",
            "options": list(options), "decision": ""}


def _checked_units(units):
    _require(isinstance(units, dict), "units must be an object")
    checked = {}
    for unit_id, unit in units.items():
        _text(unit_id, "unit key must be nonempty text")
        _require(isinstance(unit, dict), "unit must be an object")
        _require(type(unit.get("page")) is int, "unit page must be an integer")
        _require(unit["page"] > 0, "unit page must be positive")
        _require(isinstance(unit.get("text"), str), "unit text must be a string")
        _require(unit["text"].strip(), "unit text must be nonempty")
        checked[unit_id] = (unit["page"], unit["text"])
    return checked


def _checked_entries(entries, units):
    _require(isinstance(entries, list), "entries must be an array")
    checked, seen = [], set()
    for entry in entries:
        _require(isinstance(entry, dict), "entry must be an object")
        unit_id = _text(entry.get("unit_id"), "entry unit_id must be nonempty text")
        _require(unit_id in units, "entry unit_id is not a packet unit")
        side = entry.get("side")
        _require(isinstance(side, str) and side in SIDES, "entry side must be reference or candidate")
        name = side + ":" + _text(entry.get("id"), "entry id must be nonempty text")
        _require(name not in seen, "duplicate side and id")
        seen.add(name)
        claim = _text(entry.get("claim"), "entry claim must be nonempty text")
        qualifiers = _text_list(entry.get("qualifiers"), "entry qualifiers must be a list of nonempty text")
        quotes = _text_list(entry.get("quotes"), "entry quotes must be a list of nonempty text")
        _require(quotes, "entry quotes must not be empty")
        text = units[unit_id][1]
        for quote in quotes:
            # str.count misses overlapping duplicates.
            _require(0 <= text.find(quote) == text.rfind(quote), "quote must occur exactly once in its own unit")
        checked.append((name, unit_id, claim, qualifiers, quotes))
    return checked


def _fresh_labels(names):
    key, used = {}, set()
    for name in names:
        for attempt in range(_MAX_LABEL_DRAWS):
            label = secrets.token_hex(12)
            if label not in used:
                key[name] = label
                used.add(label)
                break
        else:
            raise ValueError("label source did not yield a unique label")
    return key


def _sealed_labels(names, labels):
    _require(isinstance(labels, dict) and set(labels) == set(names), "sealed labels must match side:id exactly")
    key, used = {}, set()
    for name in names:
        label = labels[name]
        _require(isinstance(label, str) and _LABEL.fullmatch(label) is not None,
                 "sealed label must be 24 lowercase hex digits")
        _require(label not in used, "sealed labels must be unique")
        key[name] = label
        used.add(label)
    return key


def make_packet(units, entries, labels=None):
    """Build the blind packet. Only whitelisted fields are copied into the public output."""
    checked_units = _checked_units(units)
    checked_entries = _checked_entries(entries, checked_units)
    names = [entry[0] for entry in checked_entries]
    key = _fresh_labels(names) if labels is None else _sealed_labels(names, labels)
    rows = {unit_id: [] for unit_id in checked_units}
    for name, unit_id, claim, qualifiers, quotes in checked_entries:
        rows[unit_id].append({"label": key[name], "claim": claim, "qualifiers": qualifiers,
                             "quotes": quotes, "review": _blank_review(DECISIONS)})
    index, sheets = [], []
    for unit_id in sorted(checked_units, key=lambda name: hashlib.sha256(name.encode()).hexdigest()):
        page, text = checked_units[unit_id]
        index.append({"unit_id": unit_id, "page": page, "review": _blank_review(OMISSIONS)})
        sheets.append({"unit_id": unit_id, "page": page, "text": text,
                       "rows": sorted(rows[unit_id], key=lambda row: row["label"])})
    return index, sheets, key
