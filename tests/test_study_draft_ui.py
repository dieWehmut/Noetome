import shutil
import subprocess
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


class StudyDraftTests(unittest.TestCase):
    def test_offline_desktop_interactions(self):
        node = shutil.which("node")
        if not node or not (ROOT / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", r"""
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            import { registerHooks } from 'node:module';
            import { act, createElement } from 'react';
            import { createRoot } from 'react-dom/client';
            import { renderToStaticMarkup } from 'react-dom/server';
            import { transformWithOxc } from 'vite';

            const component = './apps/desktop/src/StudyDraft.tsx';
            const { code } = await transformWithOxc(readFileSync(component, 'utf8'), component, {jsx:{runtime:'automatic'}});
            registerHooks({
                resolve(name, context, next) {
                    return next(name === './workbenchTypes' ? name + '.ts' : name, context);
                },
                load(url, context, next) {
                    if (url.endsWith('/StudyDraft.tsx')) return {format:'module', source:code, shortCircuit:true};
                    return next(url, context);
                },
            });
            const { useStudyDraft } = await import('./apps/desktop/src/StudyDraftState.ts');
            const { default: StudyDraft } = await import(component);
            const main = String.raw`D:\离线 示例\主`;
            const overlap = String.raw`D:\离线 示例\同章`;
            const work = String.raw`D:\离线 示例\工作`;
            const output = String.raw`D:\离线 示例\新导出`;
            const job = 'mock-a';
            let snapshot = {job, session:'session-1', mode:'live_audit', stage:'review', revision:0,
                reviewed_batches:0, forecast:{review_batches:22}, isolated:0, concepts:0, claims:0, topics:0,
                attempts:[], runs:[], pause_revision:'0', trial_required:true, resume_required:false,
                recheck_required:false, paused:false, blocked:false, next_reservation:18000,
                budget:{calls:0, remaining_calls:48, known_calls:0, unknown_calls:0, pending_calls:0,
                    reserved_tokens:0, known_tokens:0, pending_tokens:0,
                    unknown_tokens:0, remaining_tokens:500000, available_tokens:500000, cumulative_remaining_tokens:600000}};
            const calls = [];
            let worker, pauseReceipt, progress, tick, hook;
            let staleAudit = false;
            async function invoke(command, args) {
                assert.equal(command, 'compile_control');
                calls.push(args);
                const action = args.action.study_draft;
                switch (action) {
                    case 'init': case 'open': case 'recheck': return snapshot;
                    case 'status': if (staleAudit) throw '复核失败'; return snapshot;
                    case 'run': case 'resume':
                        worker = Promise.withResolvers();
                        return worker.promise;
                    case 'pause':
                        pauseReceipt = Promise.withResolvers();
                        return pauseReceipt.promise;
                    case 'progress': progress = Promise.withResolvers(); return progress.promise;
                    case 'export': case 'verify':
                        return {job:snapshot.job, output:args.action.output, check:{revision:snapshot.revision,files:5,links:9,evidence:50}};
                    default: throw Error('Unexpected operation');
                }
            }
            const actions = () => calls.map(call => call.action.study_draft);
            globalThis.IS_REACT_ACT_ENVIRONMENT = true;
            globalThis.window = {__TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {},
                setInterval(handler, delay) { assert.ok(delay >= 5000); tick = handler; return 1; },
                clearInterval() { tick = null; }};
            const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
            function AppProbe() { hook = useStudyDraft(); return null; }
            const visit = page => act(async () => { root.render(createElement(AppProbe, {page})); });
            const markup = () => renderToStaticMarkup(createElement(StudyDraft, {draft:hook}));
            const change = callback => act(async () => { await callback(); });
            await visit('tasks');
            assert.match(markup(), /主项目目录/);
            await change(() => {
                hook.changePath('main', `"${main}"`);
                hook.changePath('overlap', overlap);
                hook.changePath('work', work);
                hook.changePath('output', output);
            });
            await change(() => hook.start());
            assert.equal(calls.length, 0);
            await change(() => hook.inspect('init'));
            assert.deepEqual(calls, [{project:main, runId:'B20-R02', action:{study_draft:'init', overlap, work}}]);
            assert.equal(Object.hasOwn(hook.audit, 'request_timeout_seconds'), false);
            assert.match(markup(), /首发仅限 1 次/);
            assert.match(markup(), /发送到 ai-ext\.diesw\.tech，可能计费。每次限时 60 秒，失败即停。/);
            await change(() => hook.setLimit(2));
            await change(() => hook.start());
            assert.deepEqual(actions(), ['init']);
            await change(() => hook.setLimit(1));
            const firstClick = hook.start;
            await change(() => {
                void firstClick(); void firstClick();
                hook.changePath('work', 'other');
                void hook.inspect('open');
                void hook.publish('export');
            });
            assert.equal(hook.paths.work, work);
            assert.deepEqual(actions(), ['init','run']);
            assert.deepEqual(calls.at(-1), {project:main, runId:'session-1',action:{study_draft:'run',limit:1}});
            await visit('sources');
            await visit('tasks');
            assert.match(markup(), /暂停核对/);
            await change(() => { void tick(); void tick(); });
            const lateProgress = progress;
            await change(() => { hook.pause(); hook.pause(); });
            assert.deepEqual(actions(), ['init','run','progress','pause']);
            assert.equal(hook.pauseState, 'pending');
            await change(() => worker.resolve({job}));
            assert.equal(hook.busy,'settling');
            assert.equal(actions().at(-1),'pause');
            snapshot = {...snapshot,session:'session-2',revision:1,reviewed_batches:1,paused:true,trial_required:false,
                pause_revision:'9007199254740993',resume_required:true,attempts:[{stage:'review',result:'accepted',sent:true}]};
            await change(() => pauseReceipt.resolve({job,pause_requested:true}));
            assert.equal(actions().at(-1),'status');
            assert.equal(hook.busy,null);
            assert.match(markup(),/已暂停/);
            assert.match(markup(),/恢复核对/);
            await change(() => { void firstClick(); hook.setLimit(5); });
            assert.equal(actions().at(-1),'status');
            await change(() => { void hook.start(); });
            assert.deepEqual(calls.at(-1), {project:main,runId:'session-2', action:{study_draft:'resume',limit:5,pause_revision:'9007199254740993'}});
            snapshot = {...snapshot,session:'session-3',paused:false,pause_revision:'9007199254740994',
                attempts:[...snapshot.attempts,{stage:'review',result:'ticket_mismatch',sent:true}]};
            await change(() => worker.reject('核对失败'));
            assert.deepEqual(actions().slice(-2), ['resume','status']);
            assert.match(markup(),/回执票据不符/);
            assert.match(hook.error,/核对失败/);
            snapshot = {...snapshot,session:'session-continued',resume_required:false,request_timeout_seconds:300};
            await change(() => hook.inspect('status'));
            assert.match(markup(),/继续核对/);
            assert.equal(hook.audit.request_timeout_seconds, 300);
            assert.match(markup(), /发送到 ai-ext\.diesw\.tech，可能计费。每次限时 300 秒，失败即停。/);
            assert.doesNotMatch(markup(), /每次限时 60 秒/);
            await change(() => hook.setLimit(3));
            await change(() => { void hook.start(); });
            assert.deepEqual(calls.at(-1).action,{study_draft:'run',limit:3});
            await change(() => { void tick(); });
            await change(() => progress.resolve({...snapshot,revision:3,reviewed_batches:3}));
            assert.equal(hook.progress.reviewed_batches,3);
            assert.equal(hook.audit.reviewed_batches,1);
            snapshot = {...snapshot,session:'session-4',resume_required:false,blocked:true,recheck_required:true};
            await change(() => worker.resolve({job}));
            await change(() => hook.start());
            await change(() => hook.publish('verify'));
            assert.equal(actions().at(-1),'status');
            assert.match(markup(),/补写不会重复扣费/);
            snapshot = {...snapshot,session:'session-5',stage:'ready',revision:24,topics:4,blocked:false,recheck_required:false};
            await change(() => hook.inspect('recheck'));
            await change(() => hook.publish('export'));
            await change(() => hook.publish('verify'));
            assert.deepEqual(actions().slice(-3),['recheck','export','verify']);
            assert.deepEqual(calls.at(-1),{project:main,runId:'session-5',action:{study_draft:'verify',output}});
            assert.match(markup(),/校验通过/);
            assert.match(markup(),/待人工复核/);
            snapshot = {...snapshot, unsealed_response:true, resume_required:true, recheck_required:true,
                blocked:true, budget:{...snapshot.budget, request_overrun:true}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, false);
            assert.equal(hook.localReady, false);
            assert.match(hook.reason, /尚未结算，预留仍占额度/);
            assert.match(markup(), /已停止发送和导出/);
            assert.match(markup(), /即使没有响应文件，也请保留工作目录/);
            assert.match(markup(), /未补写检查点或发送请求/);
            snapshot = {...snapshot, recheck_required:false, blocked:false,
                budget:{...snapshot.budget, request_overrun:false}};
            await change(() => hook.inspect('recheck'));
            assert.equal(hook.ready, false);
            assert.match(markup(), /未补写检查点或发送请求/);
            const unsealedCalls = calls.length;
            await change(() => hook.start());
            await change(() => hook.publish('export'));
            await change(() => hook.publish('verify'));
            assert.equal(calls.length, unsealedCalls);
            snapshot = {...snapshot, unsealed_response:false, resume_required:false};
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, true);
            assert.equal(calls.length, unsealedCalls + 1);
            await change(() => hook.changePath('main', main+'B'));
            assert.equal(hook.audit,null);
            assert.equal(hook.publication,null);
            snapshot = {...snapshot,job:'mock-b',session:'session-6',stage:'review',revision:0,resume_required:true,
                pause_revision:'0',trial_required:true,reviewed_batches:0};
            await change(() => hook.inspect('open'));
            assert.equal(calls.at(-1).project,main+'B');
            await change(() => lateProgress.resolve({job,revision:30,reviewed_batches:20}));
            assert.equal(hook.progress.job,'mock-b');
            assert.equal(hook.progress.reviewed_batches,0);
            await change(() => { void hook.start(); });
            assert.deepEqual(calls.at(-1).action,{study_draft:'resume',limit:1,pause_revision:'0'});
            staleAudit = true;
            await change(() => worker.reject('已停止'));
            assert.equal(hook.stale,true);
            await change(() => hook.start());
            assert.deepEqual(actions().slice(-3), ['open','resume','status']);
            snapshot = {...snapshot,mode:'offline_unverified'};
            await change(() => hook.inspect('open'));
            assert.equal(hook.audit,null);
            assert.match(hook.error,/身份或状态不符/);
            await change(() => root.unmount());
        """], check=True, cwd=ROOT, timeout=30)

    def test_supplement_review_and_stale_publish(self):
        node = shutil.which("node")
        if not node or not (ROOT / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", r"""
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            import { registerHooks } from 'node:module';
            import { act, createElement } from 'react';
            import { createRoot } from 'react-dom/client';
            import { renderToStaticMarkup } from 'react-dom/server';
            import { transformWithOxc } from 'vite';

            const component = './apps/desktop/src/StudyDraft.tsx';
            const { code } = await transformWithOxc(readFileSync(component, 'utf8'), component, {jsx:{runtime:'automatic'}});
            registerHooks({
                resolve(name, context, next) {
                    return next(name === './workbenchTypes' ? name + '.ts' : name, context);
                },
                load(url, context, next) {
                    if (url.endsWith('/StudyDraft.tsx')) return {format:'module', source:code, shortCircuit:true};
                    return next(url, context);
                },
            });
            const { useStudyDraft } = await import('./apps/desktop/src/StudyDraftState.ts');
            const { default: StudyDraft } = await import(component);
            const main = String.raw`D:\离线 示例\补核主`;
            const overlap = String.raw`D:\离线 示例\补核同章`;
            const work = String.raw`D:\离线 示例\补核工作`;
            const output = String.raw`D:\离线 示例\补核导出`;
            const job = 'supplement-job';
            let snapshot = {job, session:'supplement-session', mode:'live_audit', stage:'review', supplement:true,
                revision:0, reviewed_batches:0, forecast:{review_batches:22}, isolated:0, concepts:0, claims:0, topics:0,
                attempts:[], runs:[], pause_revision:'0', trial_required:false, resume_required:false,
                recheck_required:false, paused:false, blocked:false, next_reservation:18000,
                budget:{calls:0, remaining_calls:48, known_calls:0, unknown_calls:0, pending_calls:0,
                    reserved_tokens:0, known_tokens:0, pending_tokens:0, unknown_tokens:0, remaining_tokens:500000,
                    available_tokens:500000, cumulative_remaining_tokens:600000, request_overrun:false}};
            const calls = [];
            let worker, progress, tick, hook;
            let failPublish = false;
            async function invoke(command, args) {
                assert.equal(command, 'compile_control');
                calls.push(args);
                switch (args.action.study_draft) {
                    case 'init': case 'open': case 'status': case 'recheck': return snapshot;
                    case 'run': case 'resume':
                        worker = Promise.withResolvers();
                        return worker.promise;
                    case 'progress':
                        progress = Promise.withResolvers();
                        return progress.promise;
                    case 'export': case 'verify':
                        if (failPublish) throw '检查点已变化';
                        return {job:snapshot.job, output:args.action.output,
                            check:{revision:snapshot.revision, files:5, links:9, evidence:50}};
                    default: throw Error('Unexpected operation');
                }
            }
            const actions = () => calls.map(call => call.action.study_draft);
            globalThis.IS_REACT_ACT_ENVIRONMENT = true;
            globalThis.window = {__TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {},
                setInterval(handler, delay) { assert.ok(delay >= 5000); tick = handler; return 1; },
                clearInterval() { tick = null; }};
            const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
            function AppProbe() { hook = useStudyDraft(); return null; }
            const visit = () => act(async () => { root.render(createElement(AppProbe, {})); });
            const markup = () => renderToStaticMarkup(createElement(StudyDraft, {draft:hook}));
            const change = callback => act(async () => { await callback(); });
            await visit();
            await change(() => {
                hook.changePath('main', `"${main}"`);
                hook.changePath('overlap', overlap);
                hook.changePath('work', work);
                hook.changePath('output', output);
            });
            await change(() => hook.inspect('init'));
            assert.deepEqual(actions(), ['init']);
            assert.match(markup(), /逐批核对 · 技术性证据补核 · 已核对 0 \/ 22 批/);
            assert.match(markup(), /正式记录中的证据需要再次核对/);
            assert.match(markup(), /不会自动外发/);
            assert.match(markup(), /仍共用本轮 48 次预留窗口/);
            assert.match(markup(), /本轮预留次数/);
            assert.match(markup(), /上限 500,000/);
            assert.doesNotMatch(markup(), /请求最高思考/);

            await change(() => { void hook.start(); });
            assert.deepEqual(actions().slice(-1), ['run']);
            assert.match(markup(), /暂停核对/);
            await change(() => { void tick(); });
            await change(() => progress.resolve({...snapshot, revision:1, reviewed_batches:1}));
            assert.equal(hook.progress.reviewed_batches, 1);
            assert.match(markup(), /已核对 1 \/ 22 批/);
            snapshot = {...snapshot, revision:1, reviewed_batches:1, paused:true, pause_revision:'1'};
            await change(async () => {
                worker.resolve({job});
                await new Promise(resolve => setTimeout(resolve, 0));
            });
            assert.deepEqual(actions().slice(-2), ['progress', 'status']);
            assert.equal(actions().filter(action => action === 'run').length, 1);
            assert.equal(hook.busy, null);
            assert.equal(hook.progress.reviewed_batches, 1);
            assert.match(markup(), /技术性证据补核 · 已核对 1 \/ 22 批/);

            snapshot = {...snapshot, supplement:false, stage:'coordinate', support_review:{completed:1,total:3}};
            await change(() => hook.inspect('status'));
            assert.match(markup(), /解释与原文复核/);
            assert.match(markup(), /已复核 1 \/ 3 批解释/);
            assert.equal(hook.ready, false);
            snapshot = {...snapshot, support_review:{completed:3,total:3}};
            snapshot = {...snapshot, supplement:false, stage:'ready', revision:24, reviewed_batches:22,
                paused:false, pause_revision:'24'};
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, true);
            assert.doesNotMatch(markup(), /技术性证据补核/);
            await change(() => hook.publish('verify'));
            assert.equal(actions().at(-1), 'verify');
            assert.equal(hook.publication.check.revision, 24);
            assert.match(markup(), /校验通过/);

            failPublish = true;
            snapshot = {...snapshot, revision:25};
            await change(() => hook.publish('export'));
            assert.equal(hook.stale, true);
            assert.equal(hook.publication, null);
            assert.equal(hook.ready, false);
            assert.equal(hook.audit.revision, 24);
            assert.equal(hook.paths.work, work);
            assert.doesNotMatch(markup(), /校验通过/);
            assert.match(markup(), /状态未确认，请重新查看状态/);
            assert.match(markup(), /旧校验结果已失效/);
            assert.match(markup(), /<button[^>]*disabled=""[^>]*>导出主题草稿<\/button>/);

            failPublish = false;
            await change(() => hook.inspect('status'));
            assert.equal(hook.stale, false);
            assert.equal(hook.publication, null);
            assert.equal(hook.ready, true);
            assert.doesNotMatch(markup(), /校验通过/);
            snapshot = {...snapshot, job:'unlimited-job', session:'unlimited-session', mode:'live_audit',
                stage:'review', revision:0, reviewed_batches:0, forecast:{review_batches:22}, attempts:[], runs:[],
                pause_revision:'0', trial_required:false, resume_required:false, recheck_required:false,
                paused:false, blocked:false, next_reservation:18000, reasoning_effort:'max',
                budget:{calls:50, remaining_calls:null, known_calls:50, unknown_calls:0, pending_calls:0,
                    reserved_tokens:900000, known_tokens:900000, pending_tokens:0, unknown_tokens:0,
                    remaining_tokens:600000, available_tokens:600000, cumulative_remaining_tokens:600000,
                    request_overrun:false}};
            await change(() => hook.changePath('main', main + 'C'));
            await change(() => hook.inspect('open'));
            assert.equal(hook.maxLimit, 48);
            assert.match(markup(), /本轮有回执的实发 50 次/);
            assert.match(markup(), /已请求最高思考强度/);
            assert.doesNotMatch(markup(), /关闭思考/);
            assert.match(markup(), /沿用原账本余额/);
            assert.doesNotMatch(markup(), /本轮预留次数/);
            assert.doesNotMatch(markup(), /上限 500,000/);
            await change(() => hook.setLimit(48));
            await change(() => { void hook.start(); });
            assert.deepEqual(calls.at(-1).action, {study_draft:'run', limit:48});
            snapshot = {...snapshot, next_reservation:600001,
                budget:{...snapshot.budget, available_tokens:600000}};
            await change(() => worker.resolve({job:snapshot.job}));
            assert.match(hook.reason, /余额不足/);
            await change(() => root.unmount());
        """], check=True, cwd=ROOT, timeout=30)

    def test_local_outline_export_guard_and_formal_ready(self):
        node = shutil.which("node")
        if not node or not (ROOT / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", r"""
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            import { registerHooks } from 'node:module';
            import { act, createElement } from 'react';
            import { createRoot } from 'react-dom/client';
            import { renderToStaticMarkup } from 'react-dom/server';
            import { transformWithOxc } from 'vite';

            const component = './apps/desktop/src/StudyDraft.tsx';
            const { code } = await transformWithOxc(readFileSync(component, 'utf8'), component, {jsx:{runtime:'automatic'}});
            registerHooks({
                resolve(name, context, next) {
                    return next(name === './workbenchTypes' ? name + '.ts' : name, context);
                },
                load(url, context, next) {
                    if (url.endsWith('/StudyDraft.tsx')) return {format:'module', source:code, shortCircuit:true};
                    return next(url, context);
                },
            });
            const { useStudyDraft } = await import('./apps/desktop/src/StudyDraftState.ts');
            const { default: StudyDraft } = await import(component);
            const main = String.raw`D:\离线 示例\本地编排主`;
            const overlap = String.raw`D:\离线 示例\本地编排同章`;
            const work = String.raw`D:\离线 示例\本地编排工作`;
            const output = String.raw`D:\离线 示例\本地编排导出`;
            const digest = '0123456789abcdef'.repeat(4);
            const localAudit = {job:'local-job', session:'local-session', mode:'live_audit', stage:'coordinate',
                supplement:false, sections:{completed:5,total:8}, support_review:{completed:3,total:3},
                revision:7, reviewed_batches:22, forecast:{review_batches:22}, isolated:2, concepts:12,
                claims:20, topics:6, attempts:[], runs:[], pause_revision:'7', trial_required:false,
                resume_required:false, recheck_required:false, paused:false, blocked:true, next_reservation:null,
                local_outline:{digest, topics:7, concepts:12, isolated:2, confirmed_packets:5, total_packets:8},
                budget:{calls:50, remaining_calls:0, known_calls:50, unknown_calls:0, pending_calls:0,
                    reserved_tokens:900000, known_tokens:900000, pending_tokens:0, unknown_tokens:0,
                    remaining_tokens:0, available_tokens:0, cumulative_remaining_tokens:0,
                    request_overrun:true}};
            let snapshot = localAudit;
            const calls = [];
            let failStatus = false;
            async function invoke(command, args) {
                assert.equal(command, 'compile_control');
                calls.push(args);
                switch (args.action.study_draft) {
                    case 'init': case 'open': case 'recheck': return snapshot;
                    case 'status': if (failStatus) throw '状态核验失败'; return snapshot;
                    case 'run': case 'resume': throw Error('本地编排草稿不得发送云端请求');
                    case 'export': case 'verify':
                        return {job:snapshot.job, output:args.action.output,
                            check:{revision:snapshot.revision, files:8, links:13, evidence:60}};
                    default: throw Error('Unexpected operation');
                }
            }
            const actions = () => calls.map(call => call.action.study_draft);
            globalThis.IS_REACT_ACT_ENVIRONMENT = true;
            globalThis.window = {__TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {},
                setInterval() { return 1; }, clearInterval() {}};
            const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
            let hook;
            function AppProbe() { hook = useStudyDraft(); return null; }
            const visit = () => act(async () => { root.render(createElement(AppProbe, {})); });
            const markup = () => renderToStaticMarkup(createElement(StudyDraft, {draft:hook}));
            const change = callback => act(async () => { await callback(); });
            await visit();
            await change(() => {
                hook.changePath('main', main);
                hook.changePath('overlap', overlap);
                hook.changePath('work', work);
                hook.changePath('output', output);
            });
            await change(() => hook.inspect('open'));
            assert.equal(hook.ready, false);
            assert.equal(hook.localReady, true);
            assert.match(hook.reason, /超限/);
            assert.match(markup(), /云端已停机 · 本地编排草稿/);
            assert.match(markup(), /云端已协调 5 \/ 8 批/);
            assert.match(markup(), /隔离 2 条主张/);
            assert.match(markup(), /本地编排 7 个主题、12 个概念/);
            assert.match(markup(), /本轮请求用量已超限/);
            assert.match(markup(), /仍需人工复核/);
            const sendButtons = [...markup().matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g)]
                .filter(match => /^(开始核对|继续核对|恢复核对)$/.test(match[2].trim()));
            assert.ok(sendButtons.every(match => /(?:^|\s)disabled(?:\s|=|$)/.test(match[1])));
            assert.match(markup(), /导出不会恢复云端发送或解除停机/);
            assert.match(markup(), /导出本地编排草稿/);
            assert.match(markup(), /复验导出/);
            const beforeStart = actions().length;
            await change(() => hook.start());
            assert.equal(actions().length, beforeStart);
            assert.deepEqual(actions(), ['open']);
            assert.equal(hook.busy, null);

            failStatus = true;
            await change(() => hook.inspect('status'));
            assert.equal(hook.stale, true);
            assert.equal(hook.localReady, false);
            assert.doesNotMatch(markup(), /云端已停机 · 本地编排草稿/);
            assert.doesNotMatch(markup(), /导出本地编排草稿/);
            const beforeStalePublish = actions().length;
            await change(() => hook.publish('export'));
            assert.equal(actions().length, beforeStalePublish);
            failStatus = false;
            await change(() => hook.inspect('status'));
            assert.equal(hook.stale, false);
            assert.equal(hook.localReady, true);

            for (const [delta, text] of [
                [{local_outline:null}, /local-outline\.v1\.json/],
                [{local_outline:null, local_outline_invalid:true}, /本地提纲无法通过核验/],
                [{budget:{...localAudit.budget, pending_calls:1, pending_tokens:600}}, /仍有未结算的预留/],
                [{support_review:{completed:2,total:3}}, /当前检查点不满足本地编排/],
            ]) {
                snapshot = {...localAudit, ...delta};
                await change(() => hook.inspect('status'));
                assert.equal(hook.localReady, false);
                assert.match(markup(), text);
                assert.doesNotMatch(markup(), /完成正式核对、协调与编排后才能导出/);
                const count = calls.length;
                await change(() => hook.start());
                await change(() => hook.publish('export'));
                await change(() => hook.publish('verify'));
                assert.equal(calls.length, count);
            }
            snapshot = {...localAudit, local_outline:{...localAudit.local_outline, digest:digest.toUpperCase()}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, false);
            assert.doesNotMatch(markup(), /云端已停机 · 本地编排草稿/);
            snapshot = {...snapshot, local_outline:{...snapshot.local_outline, digest, topics:0}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, false);
            snapshot = {...snapshot, local_outline:{...snapshot.local_outline, topics:7},
                support_review:{completed:2,total:3}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, false);
            snapshot = {...snapshot, support_review:{completed:0,total:0}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, false);

            snapshot = {...localAudit, revision:8};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, true);
            await change(() => hook.publish('export'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'export', output}});
            assert.equal(hook.publication.check.revision, 8);
            await change(() => hook.publish('verify'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'verify', output}});
            snapshot = {...snapshot, unsealed_response:true, resume_required:true};
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, false);
            assert.equal(hook.localReady, false);
            assert.match(hook.reason, /尚未结算，预留仍占额度/);
            assert.doesNotMatch(markup(), /local-outline\.v1\.json|完成正式核对、协调与编排后才能导出/);
            const localUnsealedCalls = calls.length;
            await change(() => hook.start());
            await change(() => hook.publish('export'));
            await change(() => hook.publish('verify'));
            assert.equal(calls.length, localUnsealedCalls);
            snapshot = {...snapshot, unsealed_response:false, resume_required:false};
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, true);
            assert.equal(calls.length, localUnsealedCalls + 1);

            snapshot = {...localAudit, stage:'ready', revision:24,
                blocked:false, local_outline:null, sections:null, topics:6, reviewed_batches:22,
                support_review:{completed:3,total:3},
                budget:{...localAudit.budget, remaining_calls:48, remaining_tokens:500000,
                    available_tokens:500000, cumulative_remaining_tokens:600000, request_overrun:false}};
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, true);
            assert.equal(hook.localReady, false);
            assert.match(markup(), /导出主题草稿/);
            assert.doesNotMatch(markup(), /云端已停机 · 本地编排草稿/);
            assert.doesNotMatch(markup(), /导出本地编排草稿/);
            await change(() => hook.publish('export'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'export', output}});
            await change(() => root.unmount());
        """], check=True, cwd=ROOT, timeout=30)

    def test_local_pairs_manual_selection_and_guards(self):
        node = shutil.which("node")
        if not node or not (ROOT / "node_modules/react-dom").is_dir():
            self.skipTest("Desktop Node dependencies are not installed")
        if subprocess.check_output([node, "-p", "typeof require('node:module').registerHooks"]).strip() != b"function":
            self.skipTest("Node with synchronous module hooks is not installed")
        subprocess.run([node, "--experimental-strip-types", "--input-type=module", "-e", r"""
            import assert from 'node:assert/strict';
            import { readFileSync } from 'node:fs';
            import { registerHooks } from 'node:module';
            import { act, createElement } from 'react';
            import { createRoot } from 'react-dom/client';
            import { renderToStaticMarkup } from 'react-dom/server';
            import { transformWithOxc } from 'vite';

            const component = './apps/desktop/src/StudyDraft.tsx';
            const { code } = await transformWithOxc(readFileSync(component, 'utf8'), component, {jsx:{runtime:'automatic'}});
            registerHooks({
                resolve(name, context, next) {
                    return next(name === './workbenchTypes' ? name + '.ts' : name, context);
                },
                load(url, context, next) {
                    if (url.endsWith('/StudyDraft.tsx')) return {format:'module', source:code, shortCircuit:true};
                    return next(url, context);
                },
            });
            const { useStudyDraft } = await import('./apps/desktop/src/StudyDraftState.ts');
            const { default: StudyDraft } = await import(component);
            const main = String.raw`D:\离线 示例\同段主`;
            const overlap = String.raw`D:\离线 示例\同段同章`;
            const work = String.raw`D:\离线 示例\同段工作`;
            const output = String.raw`D:\离线 示例\同段导出`;
            const digest = '0123456789abcdef'.repeat(4);
            const pairs = [
                {page:38, kind:'互补', quote:'ATP 水解提供能量。',
                 root:{id:29, name:'ATP供能', detail:'ATP 水解释放能量。', conditions:['有氧条件'], measure:{value:1, unit:'mol', note:null}},
                 member:{id:131, name:'能量释放', detail:'释放可用于工作的能量。', conditions:['标准状态'], measure:null}},
                {page:40, kind:'条件差异', quote:'酶在高温下失活。',
                 root:{id:30, name:'酶活性', detail:'酶催化反应。', conditions:['适宜温度'], measure:null},
                 member:{id:140, name:'高温失活', detail:'高温破坏酶的空间结构。', conditions:['高温'], measure:{value:60, unit:'°C', note:null}}},
            ];
            const localAudit = {job:'local-job', session:'local-session', mode:'live_audit', stage:'coordinate',
                supplement:false, sections:{completed:5,total:8}, support_review:{completed:3,total:3},
                revision:7, reviewed_batches:22, forecast:{review_batches:22}, isolated:2, concepts:12,
                claims:20, topics:6, attempts:[], runs:[], pause_revision:'7', trial_required:false,
                resume_required:false, recheck_required:false, paused:false, blocked:true, next_reservation:null,
                local_outline:{digest, topics:7, concepts:12, isolated:2, confirmed_packets:5, total_packets:8},
                budget:{calls:50, remaining_calls:0, known_calls:50, unknown_calls:0, pending_calls:0,
                    reserved_tokens:900000, known_tokens:900000, pending_tokens:0, unknown_tokens:0,
                    remaining_tokens:0, available_tokens:0, cumulative_remaining_tokens:0,
                    request_overrun:true}};
            const readyAudit = {...localAudit, stage:'ready', blocked:false, local_outline:null,
                support_review:{completed:3,total:3},
                budget:{...localAudit.budget, request_overrun:false}};
            let snapshot = localAudit;
            const calls = [];
            const pairWaiters = [];
            async function invoke(command, args) {
                assert.equal(command, 'compile_control');
                calls.push(args);
                switch (args.action.study_draft) {
                    case 'init': case 'open': case 'recheck': case 'status': return snapshot;
                    case 'local_pairs': {
                        const waiting = Promise.withResolvers();
                        pairWaiters.push(waiting);
                        return waiting.promise;
                    }
                    case 'run': case 'resume': throw Error('本地编排草稿不得发送云端请求');
                    case 'export': case 'verify':
                        return {job:snapshot.job, output:args.action.output,
                            check:{revision:snapshot.revision, files:8, links:13, evidence:60}};
                    default: throw Error('Unexpected operation');
                }
            }
            const actions = () => calls.map(call => call.action.study_draft);
            const classCount = (text, name) => [...text.matchAll(/class="([^"]*)"/g)]
                .filter(match => match[1].split(/\s+/).includes(name)).length;
            const buttons = text => [...text.matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g)]
                .map(match => ({attrs:match[1], text:match[2].replace(/<[^>]*>/g, '').trim()}));
            const pairButton = text => buttons(text).find(button => button.text === '查看同段对读');
            const checkboxLabel = (text, id) => [...text.matchAll(/<label\b[^>]*>[\s\S]*?<\/label>/g)]
                .some(match => match[0].includes(`收起第 ${id} 条解释`))
                || text.includes(`aria-label="收起第 ${id} 条解释"`);
            const checkedCount = text => [...text.matchAll(/<input\b[^>]*\btype="checkbox"[^>]*>/g)]
                .filter(match => /\bchecked\b/.test(match[0])).length;
            globalThis.IS_REACT_ACT_ENVIRONMENT = true;
            globalThis.window = {__TAURI_INTERNALS__:{invoke}, HTMLIFrameElement:class {},
                setInterval() { return 1; }, clearInterval() {}};
            const root = createRoot({nodeType:1, tagName:'DIV', addEventListener(){},
                ownerDocument:{nodeType:9, defaultView:window, addEventListener(){}}});
            let hook;
            function AppProbe() { hook = useStudyDraft(); return null; }
            const visit = () => act(async () => { root.render(createElement(AppProbe, {})); });
            const markup = () => renderToStaticMarkup(createElement(StudyDraft, {draft:hook}));
            const change = callback => act(async () => { await callback(); });
            await visit();
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            await change(() => hook.inspectPairs());
            assert.equal(calls.length, 0);
            assert.equal(hook.pairs, null);
            assert.equal(pairButton(markup()), undefined);
            await change(() => {
                hook.changePath('main', main);
                hook.changePath('overlap', overlap);
                hook.changePath('work', work);
                hook.changePath('output', output);
            });
            await change(() => hook.inspect('open'));
            assert.equal(hook.localReady, true);
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            assert.deepEqual(actions(), ['open']);
            assert.ok(pairButton(markup()));
            assert.equal(classCount(markup(), 'draft-pairs'), 0);
            await change(() => hook.inspect('status'));
            assert.deepEqual(actions(), ['open', 'status']);
            assert.equal(hook.pairs, null);

            await change(() => { void hook.inspectPairs(); });
            assert.equal(hook.busy, 'local_pairs');
            assert.equal(pairWaiters.length, 1);
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'local_pairs'}});
            assert.equal(hook.pairs, null);
            const quiet = calls.length;
            await change(() => pairWaiters[0].resolve({job:'local-job', digest, pairs}));
            assert.equal(hook.busy, null);
            assert.equal(calls.length, quiet);
            assert.equal(hook.pairs.length, 2);
            assert.deepEqual(hook.parallel, []);
            assert.deepEqual(hook.pairs.map(pair => pair.member.id), [131, 140]);
            assert.equal(hook.pairs[0].root.measure.note, null);
            const shown = markup();
            assert.equal(classCount(shown, 'draft-pairs'), 1);
            assert.equal(classCount(shown, 'draft-pair'), 2);
            assert.ok(classCount(shown, 'draft-side') >= 4);
            assert.ok(classCount(shown, 'draft-quote') >= 2);
            assert.ok(classCount(shown, 'draft-pair-meta') >= 2);
            for (const text of ['ATP 水解提供能量。', 'ATP供能', '能量释放', 'ATP 水解释放能量。',
                '有氧条件', '标准状态', '酶在高温下失活。', '条件差异', '互补', '38', '40']) {
                assert.ok(shown.includes(text), `缺少 ${text}`);
            }
            assert.equal([...shown.matchAll(/<input\b[^>]*\btype="checkbox"[^>]*>/g)].length, 2);
            assert.ok(checkboxLabel(shown, 131));
            assert.ok(checkboxLabel(shown, 140));
            assert.ok(!shown.includes('收起第 29 条解释'));
            assert.ok(!shown.includes('收起第 30 条解释'));

            const beforeToggle = calls.length;
            await change(() => {
                hook.togglePair(0);
                hook.togglePair(-1);
                hook.togglePair(29);
                hook.togglePair(30);
            });
            assert.deepEqual(hook.parallel, []);
            await change(() => hook.togglePair(131));
            assert.deepEqual(hook.parallel, [131]);
            assert.equal(calls.length, beforeToggle);
            assert.equal(checkedCount(markup()), 1);
            assert.ok(markup().includes("本次收起第 131 条解释"));
            await change(() => hook.publish('export'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'export', output, parallel:[131]}});
            await change(() => hook.publish('verify'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'verify', output, parallel:[131]}});
            await change(() => hook.togglePair(131));
            assert.deepEqual(hook.parallel, []);
            await change(() => hook.publish('export'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'export', output}});
            assert.equal(Object.hasOwn(calls.at(-1).action, 'parallel'), false);

            await change(() => hook.togglePair(140));
            await change(() => hook.changePath('output', output + '2'));
            assert.equal(hook.pairs.length, 2);
            assert.deepEqual(hook.parallel, [140]);
            await change(() => hook.publish('export'));
            assert.deepEqual(calls.at(-1), {project:main, runId:'local-session',
                action:{study_draft:'export', output:output + '2', parallel:[140]}});

            await change(() => { void hook.inspectPairs(); });
            assert.equal(pairWaiters.length, 2);
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            await change(() => pairWaiters[1].resolve({job:'local-job', digest, pairs}));
            assert.equal(hook.busy, null);
            assert.equal(hook.pairs.length, 2);
            assert.deepEqual(hook.parallel, []);

            await change(() => hook.togglePair(131));
            assert.deepEqual(hook.parallel, [131]);
            await change(() => hook.changePath('main', main + 'B'));
            assert.equal(hook.audit, null);
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            assert.equal(pairButton(markup()), undefined);
            assert.equal(classCount(markup(), 'draft-pairs'), 0);

            await change(() => hook.inspect('open'));
            assert.equal(hook.localReady, true);
            assert.equal(hook.pairs, null);
            // 旧作业的响应属于陈旧返回，不能落成当前选择。
            await change(() => { void hook.inspectPairs(); });
            assert.equal(pairWaiters.length, 3);
            await change(() => pairWaiters[2].resolve({job:'旧作业', digest, pairs}));
            assert.equal(hook.busy, null);
            assert.equal(hook.stale, true);
            assert.equal(hook.localReady, false);
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            assert.match(hook.error, /同段对读/);
            await change(() => hook.inspect('status'));
            assert.equal(hook.stale, false);
            assert.equal(hook.localReady, true);

            // 摘要不符时不能把对读内容或选择写入当前状态。
            await change(() => { void hook.inspectPairs(); });
            assert.equal(pairWaiters.length, 4);
            await change(() => pairWaiters[3].resolve({job:'local-job', digest:'f'.repeat(64), pairs}));
            assert.equal(hook.busy, null);
            assert.equal(hook.stale, true);
            assert.equal(hook.pairs, null);
            assert.deepEqual(hook.parallel, []);
            assert.match(hook.error, /同段对读/);
            await change(() => hook.inspect('status'));
            assert.equal(hook.localReady, true);

            await change(() => { void hook.inspectPairs(); });
            assert.equal(pairWaiters.length, 5);
            await change(() => pairWaiters[4].resolve({job:'local-job', digest, pairs}));
            assert.equal(hook.pairs.length, 2);

            snapshot = readyAudit;
            await change(() => hook.inspect('status'));
            assert.equal(hook.ready, true);
            assert.equal(hook.localReady, false);
            assert.equal(pairButton(markup()), undefined);
            assert.equal(classCount(markup(), 'draft-pairs'), 0);
            const beforeDenied = calls.length;
            await change(() => hook.inspectPairs());
            assert.equal(calls.length, beforeDenied);

            snapshot = localAudit;
            await change(() => hook.inspect('status'));
            await change(() => { void hook.inspectPairs(); });
            await change(() => pairWaiters[5].resolve({job:'local-job', digest, pairs}));
            await change(async () => {
                hook.togglePair(140);
                hook.togglePair(131);
                await hook.publish('export');
            });
            assert.deepEqual(calls.at(-1).action.parallel, [131, 140]);
            assert.ok(hook.publication);
            const oldToggle = hook.togglePair;
            await change(() => hook.closePairs());
            assert.deepEqual(hook.parallel, []);
            assert.equal(hook.pairs, null);
            assert.equal(hook.publication, null);
            assert.ok(!markup().includes('ATP 水解释放能量。'));
            await change(() => oldToggle(131));
            assert.deepEqual(hook.parallel, []);
            await change(() => root.unmount());
        """], check=True, cwd=ROOT, timeout=30)
