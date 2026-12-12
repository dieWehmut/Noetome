#!/usr/bin/env python3
"""Extract B20-T01 replay fixtures from an existing Noetome compile run.

Read-only against the original project. Writes only to --out (outside the
repository) because the fixtures contain textbook text and model responses.
"""
import argparse, hashlib, json, os, sqlite3
from pathlib import Path


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def blob(value):
    return hashlib.sha256(value).hexdigest() if value is not None else None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--project", required=True)
    ap.add_argument("--run", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()
    project = Path(args.project)
    run = args.run
    out = Path(args.out).resolve()
    repo = Path(__file__).resolve().parents[2]
    if out == repo or repo in out.parents:
        raise SystemExit("--out must be outside the Git repository: fixtures contain textbook text")
    out.mkdir(parents=True, exist_ok=True)
    compile_db = sqlite3.connect(project / ".noetome-compile" / "compile.sqlite")
    compile_db.row_factory = sqlite3.Row
    corpus_db = sqlite3.connect(project / ".noetome-corpus" / "corpus.sqlite")
    corpus_db.row_factory = sqlite3.Row
    attempts_dir = project / ".noetome-compile" / "runs" / run / "attempts"

    rows = list(compile_db.execute(
        "select a.request_id,a.unit_id,a.attempt_no,a.state,u.page_number,u.ordinal,u.unit_json,"
        "u.unit_sha256,u.source_id from attempts a join units u "
        "on a.run_id=u.run_id and a.unit_id=u.unit_id where a.run_id=? order by u.page_number,u.ordinal",
        (run,),
    ))
    issues = {}
    for row in compile_db.execute(
        "select scope,code,json from issues where run_id=? and scope like 'unit:%'", (run,)
    ):
        unit_id = row["scope"].split(":", 1)[1]
        issues[unit_id] = {"code": row["code"], "issue": json.loads(row["json"])}

    cases = []
    for row in rows:
        unit_id = row["unit_id"]
        if row["state"] != "failed":
            continue
        req_dir = attempts_dir / row["request_id"]
        receipt = json.loads((req_dir / "receipt.json").read_text())
        unit = json.loads(row["unit_json"])
        page = corpus_db.execute(
            "select page_json,page_sha256 from page_revisions where source_id=? and page_number=? and page_sha256=?",
            (row["source_id"], row["page_number"], unit["page_sha256"]),
        ).fetchone()
        if page is None:
            raise SystemExit(f"missing exact page revision for unit {unit_id}")
        if page["page_sha256"] != unit["page_sha256"]:
            raise SystemExit(f"page revision hash differs from unit page for unit {unit_id}")
        case_dir = out / unit_id
        case_dir.mkdir(exist_ok=True)
        (case_dir / "unit.json").write_text(json.dumps(unit, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        (case_dir / "page.json").write_text(json.dumps(json.loads(page["page_json"]), ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        request_body = req_dir / "request-body.json"
        response = req_dir / "response.bin"
        if not request_body.is_file() or not response.is_file():
            raise SystemExit(f"incomplete attempt files for unit {unit_id}")
        request_bytes = request_body.read_bytes()
        response_bytes = response.read_bytes()
        if sha(request_body) != receipt.get("request_sha256"):
            raise SystemExit(f"request hash differs from receipt for unit {unit_id}")
        if sha(response) != receipt.get("response_sha256"):
            raise SystemExit(f"response hash differs from receipt for unit {unit_id}")
        (case_dir / "request-body.json").write_bytes(request_bytes)
        (case_dir / "response.bin").write_bytes(response_bytes)
        (case_dir / "receipt.json").write_bytes((req_dir / "receipt.json").read_bytes())
        issue = issues.get(unit_id, {})
        case = {
            "unit_id": unit_id,
            "request_id": row["request_id"],
            "attempt_no": row["attempt_no"],
            "page_number": row["page_number"],
            "ordinal": row["ordinal"],
            "unit_sha256": row["unit_sha256"],
            "page_sha256": page["page_sha256"],
            "request_sha256": receipt.get("request_sha256"),
            "response_sha256": receipt.get("response_sha256"),
            "response_bytes": receipt.get("response_bytes"),
            "receipt_complete": receipt.get("complete"),
            "receipt_failure_code": receipt.get("failure_code"),
            "failure_code": issue.get("code"),
            "failure_message": issue.get("issue", {}).get("detail", {}).get("message"),
            "has_response": response.exists(),
        }
        (case_dir / "case.json").write_text(json.dumps(case, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        case["files"] = {name: sha(case_dir / name) for name in sorted(os.listdir(case_dir))}
        cases.append(case)

    manifest = {
        "schema_version": 1,
        "run_id": run,
        "source": {"project": str(project), "compile_sha256": sha(project / ".noetome-compile" / "compile.sqlite"),
                   "corpus_sha256": sha(project / ".noetome-corpus" / "corpus.sqlite")},
        "counts": {"attempts": len(rows), "failed_units": len(cases)},
        "cases": cases,
        "attempts": [
            {"request_id": r["request_id"], "unit_id": r["unit_id"], "state": r["state"],
             "receipt_failure_code": json.loads((attempts_dir / r["request_id"] / "receipt.json").read_text()).get("failure_code"),
             "failure_code": issues.get(r["unit_id"], {}).get("code")}
            for r in rows
        ],
    }
    (out / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(json.dumps({"out": str(out), "counts": manifest["counts"], "cases": len(cases)}))


if __name__ == "__main__":
    main()
