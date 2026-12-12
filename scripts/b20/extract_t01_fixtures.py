#!/usr/bin/env python3
"""Run the pinned B20-T01 L1 replay in a disposable private directory."""

import argparse
from collections import Counter
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import stat
import subprocess
import tempfile
import time


REPO = Path(__file__).resolve().parents[2]
ASSETS = REPO / 'doc/validation/assets/B20-T01'
PROJECT = Path('/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project')
RUN = '210dde0b-2f51-4012-8ed5-d2ed64325b9b'
PROJECT_ID = '01ea1009-537f-4dfa-8235-50e72c8a3a51'
COMPILE = PROJECT / '.noetome-compile/compile.sqlite'
CORPUS = PROJECT / '.noetome-corpus/corpus.sqlite'
TABLES = ('runs', 'sources', 'pages', 'units', 'attempts', 'batches', 'concepts',
          'atoms', 'atom_concepts', 'evidence', 'issues')
EXTRA_COUNTS = {'runs': 1, 'sources': 1, 'atom_concepts': 413}
KINDS = {'atoms': 'atom_id', 'concepts': 'concept_id', 'evidence': 'evidence_id'}
TEST = 'production_compile::replay_tests::b20_t01_replay_frozen_samples'


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(data):
    return json.dumps(data, ensure_ascii=False, separators=(',', ':'), sort_keys=True).encode()


def original(path):
    require(path.resolve(strict=True) == path and path.is_file(), 'unexpected original path')
    return path


def pinned(path, expected, limit):
    with original(path).open('rb') as stream:
        data = stream.read(limit + 1)
    require(len(data) <= limit and digest(data) == expected, f'bad size or SHA: {path.name}')
    return data


def private_directory(root):
    require(root.parent == Path('/tmp') and root.name.startswith('noetome-b20-')
            and root.resolve(strict=True) == root and root.is_dir() and root.stat().st_uid == os.getuid()
            and stat.S_IMODE(root.stat().st_mode) == 0o700 and not any(root.iterdir()),
            'expected an empty private /tmp directory')


def readonly(path):
    for suffix in ('-wal', '-journal'):
        sidecar = Path(str(path) + suffix)
        require(not sidecar.is_symlink() and (not sidecar.exists() or sidecar.stat().st_size == 0),
                'immutable snapshot would ignore pending changes')
    database = sqlite3.connect(original(path).as_uri() + '?mode=ro&immutable=1', uri=True)
    database.row_factory = sqlite3.Row
    database.execute('PRAGMA query_only=ON')
    database.execute('PRAGMA temp_store=MEMORY')
    return closing(database)


def snapshot(manifest):
    files = {}
    for name, path in [('compile', COMPILE), ('corpus', CORPUS), ('project', PROJECT / 'project.sqlite')]:
        info = original(path).stat()
        with path.open('rb') as stream:
            fingerprint = hashlib.sha256()
            for chunk in iter(lambda: stream.read(1 << 20), b''):
                fingerprint.update(chunk)
        require(fingerprint.hexdigest() == manifest['paths'][name + '_db_sha256'], name + ' file SHA')
        files[name] = (info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns, fingerprint.hexdigest())
        with readonly(path) as database:
            table = 'project_metadata' if name == 'project' else 'metadata'
            require(database.execute(f'SELECT project_id FROM {table}').fetchone()[0] == PROJECT_ID,
                    name + ' project identity')
    tables = {}
    with readonly(COMPILE) as database:
        run = database.execute('SELECT status,stage,ir_revision,config_sha256 FROM runs WHERE run_id=?', (RUN,)).fetchone()
        require(tuple(run) == ('needs_review', 'finished', 100, manifest['run']['config_sha256']), 'run identity')
        for table in TABLES:
            rows = database.execute(f'SELECT * FROM {table} WHERE run_id=? ORDER BY rowid', (RUN,))
            records = [tuple(row) for row in rows]
            require(len(records) == manifest['run'].get(table, EXTRA_COUNTS.get(table)), table + ' count')
            tables[table] = digest(encoded(records))
    return files, tables


def frozen_cases(manifest, freeze, database):
    require(manifest['run']['run_id'] == freeze['universe']['run_id'] == RUN, 'run id')
    history = {row['unit_id']: row for row in manifest['attempt_index']}
    rows = database.execute('''SELECT a.*,u.ordinal,u.page_number,u.status,i.code FROM attempts a
        JOIN units u USING(run_id,unit_id) LEFT JOIN issues i ON i.run_id=a.run_id AND i.scope='unit:'||a.unit_id
        WHERE a.run_id=? ORDER BY u.page_number,u.ordinal''', (RUN,)).fetchall()
    require(len(rows) == len(history) == len({row['unit_id'] for row in rows}) == 125, 'unit census')
    chosen = {}
    pages = set()
    for row in rows:
        unit = row['unit_id']
        pin = history[unit]
        require(row['attempt_no'] == 1 and row['page_number'] == pin['page'] and row['code'] == pin['failure_code']
                and all(row[key] == pin[key] for key in ('request_id', 'state', 'ordinal', 'request_sha256',
                                                          'receipt_sha256', 'response_sha256')), unit + ' attempt')
        if row['state'] == 'failed':
            require(row['status'] == 'failed' and row['code'], unit + ' failure')
        else:
            require(row['state'] == 'accepted' and row['status'] == 'confirmed' and row['code'] is None, unit)
            if pin['page'] in pages:
                continue
            pages.add(pin['page'])
        chosen[unit] = pin
    cases = freeze['sample']['failed'] + freeze['sample']['controls']
    require(pages == set(range(34, 57)) and len(chosen) == len(cases) == 48
            and set(chosen) == {case['unit_id'] for case in cases}
            and len({case['request_id'] for case in cases}) == 48, 'not the exact frozen sample')
    return [(case, chosen[case['unit_id']]) for case in cases]


def extract_attempt(root, case, pin):
    request = case['request_id']
    require(case['observed_state'] == pin['state'] and case['observed_failure_code'] == pin['failure_code']
            and case['persisted_request_sha256'] == pin['request_sha256']
            and all(case[key] == pin[key] for key in ('request_id', 'unit_id', 'page', 'ordinal',
                                                       'response_sha256', 'response_bytes')), request + ' freeze')
    source = COMPILE.parent / 'runs' / RUN / 'attempts' / request
    target = root / request
    target.mkdir()
    for filename, key, limit in [('request-body.json', 'request_sha256', 256 * 1024),
                                 ('receipt.json', 'receipt_sha256', 65536)]:
        data = pinned(source / filename, pin[key], limit)
        (target / filename).write_bytes(data)
    data = pinned(source / 'response.bin', pin['response_sha256'], 1024 * 1024)
    require(len(data) == pin['response_bytes'], request + ' response length')
    (target / 'response.bin').write_bytes(data)
    if case['stratum'] != 'S2':
        return None
    response = json.loads(data)
    choice = response['choices'][0]
    message = choice['message']
    content = message['content']
    require(choice['finish_reason'] == 'length' and response['usage']['completion_tokens'] == 8192, request)
    try:
        json.loads(content)
    except json.JSONDecodeError:
        pass
    else:
        raise ValueError(request + ' unexpected intact JSON')
    if message['reasoning_content'] != content:
        require(case['page'] == 45 and content.startswith('{') and len(content) == 175
                and len(content.encode()) == 217, request + ' truncated JSON')
    usage = response['usage']
    reasoning = usage['completion_tokens_details']['reasoning_tokens'] if 'completion_tokens_details' in usage else None
    return reasoning, content == message['reasoning_content']


def extract(root, manifest, freeze):
    private_directory(root)
    source = manifest['source']
    source_id = source['source_id']
    pdf = CORPUS.parent / source_id / 'raw.pdf'
    (root / 'source.pdf').write_bytes(pinned(pdf, source['content_sha256'], source['byte_length']))
    with readonly(COMPILE) as compiled, readonly(CORPUS) as corpus:
        scope = compiled.execute('SELECT scope_json FROM sources WHERE run_id=? AND source_id=?',
                                 (RUN, source_id)).fetchone()[0].encode()
        require(digest(scope) == manifest['run']['scope_sha256'], 'scope hash')
        (root / 'scope.json').write_bytes(scope)
        index = {'scope_sha256': digest(scope), 'pages': [], 'cases': []}
        for page in manifest['page_fingerprints']['pages']:
            number, sha = page['page_number'], page['page_sha256']
            args = (source_id, number, sha)
            revisions = corpus.execute('''SELECT page_json FROM page_revisions
                WHERE source_id=? AND page_number=? AND page_sha256=?''', args).fetchall()
            require(len(revisions) == 1 and digest(revisions[0][0].encode()) == sha, f'page {number} revision')
            raw = revisions[0][0].encode()
            units = compiled.execute('''SELECT units_json FROM pages WHERE run_id=? AND source_id=?
                AND page_number=? AND page_sha256=?''', (RUN, *args)).fetchone()[0].encode()
            rows = compiled.execute('''SELECT unit_json,unit_sha256 FROM units WHERE run_id=? AND source_id=?
                AND page_number=? ORDER BY ordinal''', (RUN, source_id, number)).fetchall()
            require(all(digest(record.encode()) == pin for record, pin in rows)
                    and units == ('[' + ','.join(record for record, _ in rows) + ']').encode(), f'page {number} units')
            (root / f'{number}.page').write_bytes(raw)
            (root / f'{number}.units').write_bytes(units)
            index['pages'].append({'number': number, 'page_sha256': sha, 'units_sha256': digest(units)})
        truncated = Counter()
        for case, pin in frozen_cases(manifest, freeze, compiled):
            result = extract_attempt(root, case, pin)
            if result is not None:
                truncated[result] += 1
            index['cases'].append(dict(pin, stratum=case['stratum']))
        require(truncated == {(8192, True): 5, (8116, False): 1, (None, True): 3}, 'S2 reasoning breakdown')
        print('S2 length=9 completion_8192=9 reasoning=5/1/3 content_equals_reasoning=8 JSON_prefix=175chars/217bytes')
        (root / 'index.json').write_bytes(encoded(index))
        print('B20_INDEX', digest(encoded(index)), flush=True)


def candidates(database, run, request, kind):
    result = {}
    rows = database.execute(f'SELECT * FROM {kind} WHERE run_id=? AND request_id=?', (run, request))
    for row in rows:
        local = row['local_id']
        item = json.loads(row['json'])
        identity = KINDS[kind]
        require(local and local not in result and item[identity] == row[identity]
                and digest(row['json'].encode()) == row['sha256'], request + ' ' + kind)
        if kind == 'atoms':
            require(digest(row['measurement_json'].encode()) == row['measurement_sha256'], 'measurement SHA')
            item['measurement'] = json.loads(row['measurement_json'])
        result[local] = item
    return result


def compare_control(old, new, case):
    request = case['request_id']
    mapping = {}
    for kind, identity in KINDS.items():
        left, right = old[kind], new[kind]
        size = case['observed_' + kind]
        require(left.keys() == right.keys() and len(left) == size, request + ' local IDs: ' + kind)
        mapping[kind] = {right[key][identity]: left[key][identity] for key in left}
        require(len(mapping[kind]) == len(set(mapping[kind].values())) == size, request + ' persistent IDs: ' + kind)
    for kind, identity in KINDS.items():
        for local, actual in new[kind].items():
            actual[identity] = mapping[kind][actual[identity]]
            if kind == 'atoms':
                actual['concept_ids'] = [mapping['concepts'][key] for key in actual['concept_ids']]
                for link in actual['evidence_links']:
                    link['evidence_id'] = mapping['evidence'][link['evidence_id']]
            require(encoded(actual) == encoded(old[kind][local]), request + ' candidate mismatch: ' + kind)


def reconcile(root, freeze):
    totals = Counter()
    isolated = original(root / 'project/.noetome-compile/compile.sqlite')
    with readonly(COMPILE) as old, closing(sqlite3.connect(isolated.as_uri() + '?mode=ro', uri=True)) as new:
        new.row_factory = sqlite3.Row
        runs = new.execute('SELECT run_id,ir_revision FROM runs').fetchall()
        require(len(runs) == 1 and runs[0]['ir_revision'] == 24, 'isolated IR')
        run = runs[0]['run_id']
        require(new.execute('SELECT count(*) FROM attempts').fetchone()[0] == 48, 'isolated attempts')
        for case in freeze['sample']['failed']:
            if case['stratum'] != 'S5':
                continue
            request = case['request_id']
            atoms = candidates(new, run, request, 'atoms')
            require(len(atoms) == 4 and sum('[H+][OH−]/[H2O]' in atom['content'] for atom in atoms.values()) == 1,
                    'S5 missing persisted formula')
            print('R7 isolated commit: 4 atoms, 1 with the concentration product')
        for case in freeze['sample']['controls']:
            request = case['request_id']
            before = {kind: candidates(old, RUN, request, kind) for kind in KINDS}
            after = {kind: candidates(new, run, request, kind) for kind in KINDS}
            compare_control(before, after, case)
            totals.update({kind: len(after[kind]) for kind in KINDS})
    require(totals == {'atoms': 102, 'concepts': 102, 'evidence': 138}, 'S6 mapped totals')
    print('R2 matched 23 controls by request_id + local_id:', dict(totals))


def main():
    argparse.ArgumentParser(description=__doc__).parse_args()
    start = time.monotonic()
    manifest = json.loads(pinned(ASSETS / 'freeze-manifest.json',
        'c8d6b70bd8be4bbe2d8b64a2edff4ec8a909a01fe4a6a035c36019f73d357c04', 2_000_000))
    freeze = json.loads(pinned(ASSETS / 'retest-freeze.json',
        '5dd61a92bd9a375834d66a77e45bd70b7808bacec12572c4cc27cc35890187f4', 256_000))
    before = snapshot(manifest)
    try:
        with tempfile.TemporaryDirectory(prefix='noetome-b20-', dir='/tmp') as directory:
            root = Path(directory)
            extract(root, manifest, freeze)
            environment = {key: os.environ[key] for key in ('PATH', 'HOME', 'CARGO_HOME', 'RUSTUP_HOME', 'LANG')
                           if key in os.environ}
            environment.update(B20_T01_FIXTURES=directory, RUSTUP_NO_UPDATE_CHECK='1')
            subprocess.run(['cargo', 'test', '--offline', '--locked', '-j1', '-p', 'noetome-cli', '--lib', TEST,
                            '--', '--ignored', '--exact', '--test-threads=1', '--nocapture'],
                           cwd=REPO, env=environment, check=True,
                           timeout=45 * 60 - (time.monotonic() - start))
            reconcile(root, freeze)
            size = sum(path.stat().st_size for path in root.rglob('*') if path.is_file())
            require(size < 200_000_000, 'fixture disk limit')
    finally:
        require(before == snapshot(manifest), 'R8 database drift')
        print('R8 unchanged:', json.dumps(before[1], sort_keys=True))
    elapsed = time.monotonic() - start
    require(elapsed < 45 * 60, 'L1 time limit')
    print(f'L1 48/48 R1-R8 passed; {size} bytes before cleanup; {elapsed:.1f}s')


if __name__ == '__main__':
    main()
