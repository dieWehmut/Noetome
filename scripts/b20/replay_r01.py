"""Read-only B19 five-page replay through production receipt accounting, IR and export."""
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
from uuid import UUID

if __package__:
    from . import extract_t01_fixtures as shared
else:
    import extract_t01_fixtures as shared


PROJECT = Path('/mnt/d/Noetome/.artifacts/b19-t03/ui/projects/b19-t03-53352a9-live-b-20261210-2152')
RUN = 'aeedb009-610b-41fc-b73c-7fbf6e133965'
COMPILE = PROJECT / '.noetome-compile/compile.sqlite'
CORPUS = PROJECT / '.noetome-corpus/corpus.sqlite'
PINS = {COMPILE: 'a774decf20ed5bb8679910680820fffd3d2aec5b7a629b4b3e7515e123626cf6',
        CORPUS: '9f05870dd5e72975685e8e1b238fe3898d593c36aa3a4a0feba73d2107e6d264'}
TEST = 'production_compile::r01_replay::five_pages'
require = shared.require


def verify_originals():
    for path, pin in PINS.items():
        with shared.original(path).open('rb') as stream:
            digest = hashlib.sha256()
            for chunk in iter(lambda: stream.read(1024 * 1024), b''):
                digest.update(chunk)
            require(digest.hexdigest() == pin, 'original database SHA: ' + path.name)


def extract(root):
    shared.private_directory(root)
    with shared.readonly(COMPILE) as original, shared.readonly(CORPUS) as corpus:
        scope, pin = original.execute('SELECT scope_json,scope_sha256 FROM sources WHERE run_id=?', (RUN,)).fetchone()
        require(shared.digest(scope.encode()) == pin and pin == '3e4fa8492bf7465305a72e2c4e3b0905268d8c41791e65aa78ddea7772c010de', 'scope')
        source = json.loads(scope)
        source_id = source['source_id']
        staged = root / 'corpus'
        (staged / source_id).mkdir(parents=True)
        pdf = shared.pinned(CORPUS.parent / source_id / 'raw.pdf', source['source_sha256'], source['byte_length'])
        (staged / source_id / 'raw.pdf').write_bytes(pdf)
        pages = list(original.execute('SELECT page_number,page_sha256,units_json FROM pages WHERE run_id=? AND source_id=? ORDER BY page_number', (RUN, source_id)))
        require([row[0] for row in pages] == list(range(34, 39)), 'selected pages')
        with sqlite3.connect(staged / 'corpus.sqlite') as target:
            target.executescript('''PRAGMA application_id=1313817424; PRAGMA user_version=1;
                CREATE TABLE metadata(singleton INTEGER PRIMARY KEY, project_id TEXT, schema_version INTEGER);
                CREATE TABLE sources(source_id TEXT PRIMARY KEY, display_name TEXT, content_sha256 TEXT,
                  byte_length INTEGER, status TEXT, page_count INTEGER, created_at TEXT, error_code TEXT, error_message TEXT);
                CREATE TABLE pages(source_id TEXT, page_number INTEGER, status TEXT, page_json TEXT,
                  page_sha256 TEXT, PRIMARY KEY(source_id,page_number));''')
            target.execute('''INSERT INTO sources VALUES(?,?,?,?, 'needs_review',?, '2026-12-12T00:00:00Z',NULL,NULL)''',
                           (source_id, source['display_name'], source['source_sha256'], len(pdf), source['physical_pages']))
            for number, sha, units in pages:
                args = (source_id, number, sha)
                page = corpus.execute('SELECT page_json FROM page_revisions WHERE source_id=? AND page_number=? AND page_sha256=?', args).fetchone()[0]
                require(shared.digest(page.encode()) == sha, 'page SHA')
                target.execute('INSERT INTO pages VALUES(?,?,?,?,?)', (source_id, number, json.loads(page)['status'], page, sha))
                unit, unit_sha = original.execute('SELECT unit_json,unit_sha256 FROM units WHERE run_id=? AND source_id=? AND page_number=? AND ordinal=0', (RUN, source_id, number)).fetchone()
                require(units == '[' + unit + ']' and shared.digest(unit.encode()) == unit_sha, 'unit identity')
                (root / f'{number}.unit').write_text(unit, encoding='utf8')
        target.close()
        attempts = [dict(row) for row in original.execute('''SELECT a.request_id,a.unit_id,a.attempt_no,a.state,
            a.request_sha256,a.receipt_sha256,a.response_sha256,u.page_number FROM attempts a JOIN units u USING(run_id,unit_id)
            WHERE a.run_id=? ORDER BY u.page_number,a.attempt_no''', (RUN,))]
        require([(item['page_number'], item['attempt_no'], item['state']) for item in attempts] == [
            (34, 1, 'accepted'), (35, 1, 'accepted'), (36, 1, 'failed'), (36, 2, 'accepted'),
            (37, 1, 'accepted'), (38, 1, 'accepted')], 'attempt history')
        for item in attempts:
            request = item['request_id']
            require(str(UUID(request)) == request, 'request UUID')
            directory = COMPILE.parent / 'runs' / RUN / 'attempts' / request
            (root / request).mkdir()
            for name, field, limit in [('request-body.json', 'request_sha256', 256 << 10),
                                       ('receipt.json', 'receipt_sha256', 65536), ('response.bin', 'response_sha256', 1 << 20)]:
                if item[field] is None:
                    require(item['state'] == 'failed' and not (directory / name).exists(), 'unexpected receipt')
                    continue
                data = shared.pinned(directory / name, item[field], limit)
                (root / request / name).write_bytes(data)
        (root / 'index.json').write_bytes(shared.encoded({'scope': source, 'attempts': attempts}))
        return attempts


def check_rows(rows, attempts, root):
    require(len(rows) == 46, 'expected 46 decisions')
    rejected = Counter()
    for item in attempts:
        request = item['request_id']
        subset = [row for row in rows if row['request_id'] == request]
        if item['state'] == 'failed':
            require(not subset, 'missing receipt cannot produce candidates')
            continue
        response = json.loads((root / request / 'response.bin').read_bytes())
        unit = json.loads((root / f"{item['page_number']}.unit").read_bytes())
        content = json.loads(response['choices'][0]['message']['content'])
        require(content['request_id'] == request and len(content['atoms']) == len(subset), 'request denominator')
        accepted = 0
        for ordinal, row in enumerate(subset, 1):
            require(row['original_ordinal'] == ordinal and row['original_count'] == len(subset)
                    and row['schema_version'] == 1 and row['semantic_status'] == 'unverified'
                    and all(row[key] == unit[key] for key in ('source_id', 'source_sha256', 'page_sha256', 'page_number', 'unit_id'))
                    and all(row[key] == item[key] for key in ('unit_id', 'page_number', 'attempt_no', 'request_sha256', 'response_sha256')), 'binding')
            if row['disposition'] == 'accepted':
                accepted += 1
                require(row['local_id'] == f'compact-atom-{accepted}' and row['atom_id'] and row['rejection'] is None
                        and row['evidence_location'] == 'located', 'accepted mapping')
            else:
                failure = row['rejection']
                evidence = content['atoms'][ordinal - 1]['evidence'][failure['evidence_ordinal'] - 1]
                require(row['disposition'] == 'rejected' and row['atom_id'] is None and row['local_id'] is None and row['evidence_location'] == 'invalid'
                        and failure['code'] == 'COMPILE_EVIDENCE' and failure['reason']
                        and 1 <= failure['evidence_ordinal'] <= len(content['atoms'][ordinal - 1]['evidence'])
                        and all(failure[key] == evidence[key] for key in ('first', 'last')), 'rejection provenance')
                rejected[row['page_number']] += 1
    require(rejected == {36: 2, 38: 3}, 'rejection pages')
    require(len({row['atom_id'] for row in rows if row['disposition'] == 'accepted'}) == 41, 'accepted denominator')


def reconcile(root, attempts):
    rows = [json.loads(line) for line in (root / 'vault/.noetome-index/dispositions.ndjson').read_bytes().splitlines()]
    check_rows(rows, attempts, root)
    with shared.readonly(COMPILE) as old, shared.readonly(root / 'project/.noetome-compile/compile.sqlite') as new:
        run = new.execute('SELECT run_id FROM runs').fetchone()[0]
        require(all(row['run_id'] == run for row in rows), 'new run binding')
        for item in attempts:
            request = item['request_id']
            before = {kind: shared.candidates(old, RUN, request, kind) for kind in shared.KINDS}
            after = {kind: shared.candidates(new, run, request, kind) for kind in shared.KINDS}
            actual = {row['local_id']: row['atom_id'] for row in rows if row['request_id'] == request and row['atom_id']}
            require(actual == {key: atom['atom_id'] for key, atom in after['atoms'].items()}, 'export mapping')
            if actual:
                response = json.loads((root / request / 'response.bin').read_bytes())
                atoms = json.loads(response['choices'][0]['message']['content'])['atoms']
                for row in rows:
                    if row['request_id'] == request and row['atom_id']:
                        raw = atoms[row['original_ordinal'] - 1]
                        saved = after['atoms'][row['local_id']]
                        require(raw['content'] == saved['content'] and raw['kind'] == saved['kind'], 'raw atom ordinal')
            shared.compare_control(before, after, dict(item, **{'observed_' + key: len(values) for key, values in before.items()}))


def main():
    verify_originals()
    try:
        with tempfile.TemporaryDirectory(prefix='noetome-b20-r01-', dir='/tmp') as directory:
            root = Path(directory)
            attempts = extract(root)
            environment = {key: os.environ[key] for key in ('PATH', 'HOME', 'CARGO_HOME', 'RUSTUP_HOME', 'LANG') if key in os.environ}
            environment.update(B20_R01_FIXTURES=directory, RUSTUP_NO_UPDATE_CHECK='1')
            subprocess.run(['cargo', 'test', '--offline', '--locked', '-j1', '-p', 'noetome-cli', '--lib', TEST,
                            '--', '--ignored', '--exact', '--test-threads=1'], cwd=shared.REPO, env=environment, check=True)
            reconcile(root, attempts)
    finally:
        verify_originals()
    print(f'{RUN}: 46=41+5; rejected 36:2, 38:3; 1 missing receipt; IR and export matched; original databases unchanged')


if __name__ == '__main__':
    main()
