from collections import Counter


def _require(value, kind, name):
    if type(value) is not kind:
        suffix = "，不能是 bool" if kind is int else ""
        raise ValueError(f"{name} 必须是 {kind.__name__}{suffix}")
    return value


def _fields(value, name, *specs):
    value = _require(value, dict, name)
    return tuple(_require(value.get(k), t, f"{name}.{k}") for k, t in specs)


def _strict_equal(actual, expected, path):
    if type(actual) is not type(expected):
        raise ValueError(f"{path} 类型不符")
    if type(expected) is list:
        if len(actual) != len(expected):
            raise ValueError(f"{path} 数量不符")
        for index, item in enumerate(expected):
            _strict_equal(actual[index], item, f"{path}[{index}]")
    elif type(expected) is dict:
        if len(actual) != len(expected) or set(actual) != set(expected):
            raise ValueError(f"{path} 字段不符")
        for field, value in expected.items():
            _strict_equal(actual[field], value, f"{path}.{field}")
    elif type(expected) not in (type(None), bool, int, str):
        raise ValueError(f"{path} 期望值类型无效")
    elif actual != expected:
        raise ValueError(f"{path} 值不符")


def _pair(run, page, unit_id, status, line=None, reason=None, count=None):
    base = {"run": run, "page": page}
    if line is not None:
        base["line"] = line
    unit = {**base, "unit": unit_id, "status": status}
    attempt = {**base, "unit": unit_id, "request": unit_id, "state": status}
    if reason is not None:
        attempt["reason"] = reason
    return unit, {**attempt, "raw_count": count, "receipt": None, "simulated": True}


def check_attempts(book: dict, key: str, data: dict) -> None:
    _require(book, dict, "book")
    _require(key, str, "key")
    _require(data, dict, "data")
    sources = _require(book.get("sources"), list, "book.sources")
    candidates = _require(book.get("candidates"), list, "book.candidates")
    failures = _require(book.get("failures"), list, "book.failures")

    counts = Counter(
        _fields(row, f"book.candidates[{idx}]", ("source", str), ("page", int))
        for idx, row in enumerate(candidates)
    )
    rows = []
    for idx, row in enumerate(sources):
        source, pages = _fields(row, f"book.sources[{idx}]", ("id", str), ("pages", list))
        run = f"{key}-{source}"
        for page in range(1, len(pages) + 1):
            count = counts[source, page]
            if count:
                rows.append(_pair(run, page, f"{run}-{page}", "confirmed", count=count))
    for idx, row in enumerate(failures):
        source, page, line, reason = _fields(
            row, f"book.failures[{idx}]",
            ("source", str), ("page", int), ("line", int), ("reason", str),
        )
        run = f"{key}-{source}"
        unit_id = f"{run}-{page}-{line}"
        rows.append(_pair(run, page, unit_id, "failed", line=line, reason=reason))

    attempts = _require(data.get("attempts"), list, "data.attempts")
    units = _require(data.get("units"), list, "data.units")
    _strict_equal(attempts, [attempt for _, attempt in rows], "data.attempts")
    _strict_equal(units, [unit for unit, _ in rows], "data.units")
