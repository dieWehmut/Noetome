import json
import shutil
import subprocess
import unittest
from pathlib import Path

try:
    from .test_study_reader import READER, SHA, VALUE
except ImportError:
    from test_study_reader import READER, SHA, VALUE


ROOT = Path(__file__).resolve().parents[1]


class StudyReaderSessionTests(unittest.TestCase):
    def test_reader_session_hooks(self):
        node = shutil.which("node")
        if not node or not (ROOT / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        payload = json.dumps({"reader": READER, "value": VALUE, "sha": SHA}, ensure_ascii=False)
        proc = subprocess.run([
            node, "--experimental-strip-types", "--input-type=module", "-e", r"""
                import assert from 'node:assert/strict';
                import { readFileSync } from 'node:fs';
                import { registerHooks } from 'node:module';

                const { reader: READER, value: VALUE, sha: SHA } = JSON.parse(readFileSync(0, 'utf8'));

                import { act, createElement } from 'react';
                import { createRoot } from 'react-dom/client';
                import { renderToStaticMarkup } from 'react-dom/server';
                import { transformWithOxc } from 'vite';
                const components = new Map();
                for (const name of ['ReaderEvidence', 'ReaderPages', 'DraftReader']) {
                  const path = './apps/desktop/src/' + name + '.tsx';
                  const {code} = await transformWithOxc(readFileSync(path,'utf8'), path, {jsx:{runtime:'automatic'}});
                  components.set(new URL(path, import.meta.url).href, code);
                }
                registerHooks({
                  resolve(name, context, next) {
                    if (name === './workbenchTypes') return next(name + '.ts', context);
                    return next(['./ReaderEvidence','./ReaderPages'].includes(name) ? name + '.tsx' : name, context);
                  },
                  load(url, context, next) {
                    if (components.has(url) || url.endsWith('.css'))
                      return {format:'module', source:components.get(url) ?? '', shortCircuit:true};
                    return next(url, context);
                  },
                });
                const {default: Reader} = await import('./apps/desktop/src/DraftReader.tsx');
                const {default: Evidence} = await import('./apps/desktop/src/ReaderEvidence.tsx');
                const doc = structuredClone(READER);
                const block = doc.topics[0].groups[0].blocks[0];
                block.quantity = '0.12 mol/L';
                block.conditions = ['pH < 7 时，例外为 Ca²⁺', '仅限 25 °C'];
                for (const view of [createElement(Reader,{doc}),createElement(Evidence,{block,sources:doc.sources})]) {
                  const markup = renderToStaticMarkup(view);
                  assert.ok(markup.includes(block.quantity));
                  assert.ok(markup.includes('pH &lt; 7 时，例外为 Ca²⁺'));
                  assert.ok(markup.includes('仅限 25 °C'));
                }

                const { useStudyDraft } = await import('./apps/desktop/src/StudyDraftState.ts');
                const calls = [];
                let hook, readDeferred;
                let readCheckResult = {session: VALUE.session, manifest: SHA.manifest};
                const snapshot = {job: READER.job, session: VALUE.session, mode:'live_audit',
                  stage:'coordinate', revision: READER.revision, blocked:true, pause_revision:'0',
                  paused:true, trial_required:false, recheck_required:false, unsealed_response:false,
                  support_review:{completed:1,total:1}, budget:{request_overrun:true, pending_calls:0,
                    remaining_calls:0}, local_outline:{digest:SHA.digest,topics:1,concepts:1}};
                const snapshotBefore = JSON.stringify(snapshot);
                const sourcesBefore = JSON.stringify(READER.sources);
                const valueBefore = JSON.stringify(VALUE);

                async function invoke(command, args) {
                  assert.equal(command, 'compile_control');
                  calls.push(args);
                  switch (args.action.study_draft) {
                    case 'open':
                    case 'status':
                      return snapshot;
                    case 'read':
                      return readDeferred?.promise ?? VALUE;
                    case 'read_check':
                      return readCheckResult;
                    default:
                      throw Error('Unexpected operation: ' + args.action.study_draft);
                  }
                }

                globalThis.IS_REACT_ACT_ENVIRONMENT = true;
                const events = {addEventListener(){}, removeEventListener(){}};
                globalThis.window = {...events, __TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {},
                  setInterval(_, delay){ assert.equal(delay, 5000); return 1; }, clearInterval(){}};
                globalThis.document = {...events, hidden:false};
                const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                  ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
                function Probe({active}) { hook = useStudyDraft(active); return null; }
                const render = active => act(async () => { root.render(createElement(Probe, {active})); });
                const change = fn => act(async () => { await fn(); });
                await render(true);

                const main = String.raw`D:\离线 示例\主`;
                const overlap = String.raw`D:\离线 示例\同章`;
                const work = String.raw`D:\离线 示例\工作`;
                const output = VALUE.output;

                await change(() => hook.changePath('main', main));
                await change(() => hook.changePath('overlap', overlap));
                await change(() => hook.changePath('work', work));
                await change(() => hook.changePath('output', output));
                await change(() => hook.inspect('open'));
                assert.equal(hook.localReady, true);
                assert.equal(hook.reader, null);

                await change(() => hook.openReader());
                assert.deepEqual(hook.reader, READER);
                assert.deepEqual(calls.at(-1), {
                  project: main,
                  runId: snapshot.session,
                  action: { study_draft: 'read', output, parallel: [] },
                });

                let confirmed;
                await change(async () => { confirmed = await hook.confirmReader(); });
                assert.equal(confirmed, true);
                assert.deepEqual(calls.at(-1), {
                  project: main,
                  runId: snapshot.session,
                  action: { study_draft: 'read_check', manifest: SHA.manifest },
                });
                assert.deepEqual(hook.reader, READER);

                readCheckResult = { session: snapshot.session, manifest: 'f'.repeat(64) };
                await change(async () => { confirmed = await hook.confirmReader(); });
                assert.equal(confirmed, false);
                assert.equal(hook.reader, null);
                assert.equal(hook.stale, true);
                assert.match(hook.error, /重建映射/);
                assert.equal(hook.audit?.job, snapshot.job);
                assert.equal(hook.audit?.session, snapshot.session);
                assert.equal(hook.audit?.revision, snapshot.revision);
                assert.equal(hook.audit?.local_outline?.digest, SHA.digest);
                assert.equal(JSON.stringify(snapshot), snapshotBefore);
                assert.equal(JSON.stringify(READER.sources), sourcesBefore);

                readCheckResult = { session: snapshot.session, manifest: SHA.manifest };
                await change(() => hook.inspect('status'));
                assert.equal(hook.stale, false);
                assert.equal(hook.localReady, true);

                readDeferred = Promise.withResolvers();
                let pendingRead;
                await change(() => { pendingRead = hook.openReader(); });
                assert.equal(hook.busy, 'read');
                const readCalls = calls.length;

                await render(false);
                assert.equal(hook.reader, null);
                let inactiveConfirmed;
                await change(async () => { inactiveConfirmed = await hook.confirmReader(); });
                assert.equal(inactiveConfirmed, false);
                await change(() => hook.openReader());
                assert.equal(calls.length, readCalls);
                assert.equal(calls.at(-1).action.study_draft, 'read');

                await change(async () => {
                  readDeferred.resolve(VALUE);
                  await pendingRead;
                });
                assert.equal(hook.reader, null);
                assert.equal(hook.busy, null);
                assert.equal(hook.audit?.job, snapshot.job);
                assert.equal(hook.audit?.session, snapshot.session);
                assert.equal(JSON.stringify(snapshot), snapshotBefore);
                assert.equal(JSON.stringify(READER.sources), sourcesBefore);
                assert.equal(JSON.stringify(VALUE), valueBefore);
                assert.ok(calls.every(call => !['export', 'verify', 'run', 'resume'].includes(call.action.study_draft)));

                await act(async () => { root.unmount(); });
            """], input=payload, encoding="utf-8", capture_output=True, cwd=ROOT, timeout=30)
        if proc.returncode:
            raise AssertionError(proc.stderr or proc.stdout)


if __name__ == "__main__":
    unittest.main()
