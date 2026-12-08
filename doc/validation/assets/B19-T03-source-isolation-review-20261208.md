# B19-T03 未提交改动来源隔离独立审查（2026-12-08）

- 审查人：source-isolation 子代理（task-3，tree-f88050adc04f1e92）；性质：只读独立审查。
- 权威树：/home/lyinn/project/Noetome-mainline，分支 codex/b19-t03-local-provider，HEAD c9e7edfd9558e4437b9341418caf0091d43b3073。
- 本审查唯一写入即本文件；未修改、还原、暂存或提交任何产品/账本改动；未使用 OpenViking/记忆工具。

## 一、结论（TL;DR）

1. 8 个脏文件全部必须原样保留在工作树；全部排除于本次构建快照。构建快照只能由纯 git 提交内容生成（git archive/按提交导出），不得整树复制工作区。
2. c45c6be..9760b3a（17 个文件）与三个被点名脏文件及未跟踪 WSL 交接零重叠（实测 git diff --name-only 交集为空）；把该 diff 应用到纯 c45c6be 快照不会带入任何脏改动。
3. 但 sidecars/corpus_pdf/worker.py 经 crates/noetome-cli/src/corpus/worker.rs:10 的 include_bytes! 编译进 noetome.exe；若从脏工作树取源构建，未提交的 adapter v2/B19 修正会静默进入安装版二进制，破坏与固定提交 9760b3a 的同源性。这是唯一会改变产品行为的脏文件，必须排除。
4. 真实风险不在 diff 重叠，而在快照基点与 dev-log：
   - 交接文档推荐的 D:/NoetomeBuilds/b19-t03-r4-2a07e7b 基点缺 c45c6be 安装器修复（packaging-frozen.json、tauri.install.conf.json 哈希实测不匹配）；只打 c45c6be..9760b3a 会得到不同源安装器。
   - 实测存在更优纯快照 D:/NoetomeBuilds/b19-t03-r5-c45c6be + b19-t03-r5-source-manifest.json（commit=c45c6be1364dc0d7c4042909b0ce75e41132bf6d，无 .git，抽样文件与提交一致，未含任何脏文件）。推荐用 r5 快照 + c45c6be..9760b3a diff。
   - dev-log/tasks.json、DONE.md、STATUS.md、TODO.md 既脏又被 c45c6be..9760b3a 修改：diff 必须以提交内容为基（git diff 输出/git apply 到纯快照），对工作树脏文件 git apply 会上下文冲突或污染。
5. HEAD(c9e7edf) ≠ 固定构建提交 9760b3a：尾部 0296708 把 crates/noetome-desktop/src/workbench.rs:1421 测试断言 credential_env 回退为 NOETOME_TANGMAO_API_KEY，c9e7edf 仅改交接文档。构建必须钉 9760b3a，不得用 HEAD 或脏树；SourceManifest.commit 与产物 source_commit 均应为 9760b3aa46ac61ce108e712e1fcb83f20bf2cee3。

## 二、脏文件清单与逐项处置（git status --porcelain 共 8 条）

| 文件 | 状态 | 改动实质 | 处置 | 进入快照后果 |
| --- | --- | --- | --- | --- |
| sidecars/corpus_pdf/worker.py | M (+274/-82) | adapter_version v1→v2；_B19_SOURCE/_B19_PAGES/_apply_b19_page_fix 证据修正（仅 pages 动作且输入 size=55663426、sha=129405d0…、页区间含 35–56 时生效）；流式快照、MetadataCache 内存治理、密码错误 fail-closed | 保留；排除 | include_bytes! 进 CLI 二进制 → 安装版解析行为/适配器指纹不同源（关键风险） |
| tests/test_corpus_pdf.py | M (+286/-0) | 新增 7 个测试：未规则化表格/图形保持 v1、frozen B19 头区保真、同源门槛、标题/表行不重组、替换与截断不可重定向、快照跨原地重写字节一致 | 保留；排除 | 仅测试面；不入 payload，但混入即快照≠提交 |
| doc/execution/B19-T03_HANDOFF_20261201.md | M (1 行, 第 131 行) | UI 暂停判据由 pending_reserved_tokens==0 改为“无新增 Reserved 且 attempt/budget 稳定；Sent/Unknown 整额预留按 fail-closed 保留并如实记录” | 保留；排除 | 不入 payload；但这是验收语义，构建轮不得据 HEAD 版旧判据宣称通过 |
| doc/execution/B19-T03_WSL_CONTINUATION_20261207.md | ?? (33 行) | 2026-12-07 WSL 接续交接（HEAD ffdf610 时代；preflight_run_launch 当时未提交，现已在 b6e73bc 提交，mod.rs:172 / workbench.rs:356） | 保留（不 git add、不删）；排除 | 未跟踪文件一旦整树复制进快照，正式门禁 SOURCE_MANIFEST_UNKNOWN_FILE 直接失败（fail-closed）；内容已部分过时，仅作历史 |
| dev-log/tasks.json | M (+19/-1) | 2026-12-08T08:35:25Z reopen(blocked→todo)+start(todo→in_progress)，diesw 迁移续接 note | 保留；排除 | 账本不入 payload；与迁移 diff 重叠 → 工作树打补丁冲突源 |
| dev-log/STATUS.md | M (+4/-4) | 生成文件：B19-T03 已阻塞→进行中，ledger_sha256=2cc87193… | 保留；排除 | 同上；禁止手改，后续由 scripts/devlog.py render 再生 |
| dev-log/TODO.md | M (+3/-3) | 生成文件：状态与最近记录同步 diesw 续接 | 保留；排除 | 同上 |
| dev-log/DONE.md | M (+1/-1) | 生成文件：仅 ledger_sha256 头更新 | 保留；排除 | 同上 |

补充：packaging-frozen.json 的冻结清单不含上述任何脏文件（grep 计数 0）；payload 实际打包面为 CLI exe、外部锁定 runtime（D:/Noetome/.artifacts/b17-payload-runtime-20261118）、doc/windows/QUICKSTART.zh-CN.md 与 runtime-lock 收据，tests/、dev-log/、doc/execution/ 均不入 payload。

## 三、与 c45c6be..9760b3a 迁移 diff 的关系（实测）

- 范围：5 个提交 f283242→da6d039→f2184fa→735d312→9760b3a，共 17 文件（+371/-43）。核心：production_compile/provider.rs、workbench.rs（diesw DeepSeek-Flash + NOETOME_DIESW_API_KEY）、5 个 credential ps1 + text_model_profile.ps1 + check_production_compile.py、verify_pdf_source.py(+79)、verify_windows_installation.py(+43)、tests/test_verify_pdf_source.py(+116)、tests/test_verify_windows_installation.py(+63)、dev-log 4 件、B19-T03_REAL_MODEL_EVIDENCE_20261208.md(+38)。
- 交集核验：git diff --name-only c45c6be..9760b3a 与 {worker.py, test_corpus_pdf.py, HANDOFF_20261201.md, WSL_CONTINUATION} 交集为空；dirty worker/tests/handoff 的 HEAD 版本与 c45c6be、2a07e7b 版本字节一致（worker sha 223c573c… 三处相同），diff 可干净落到纯快照。
- 唯一重叠面是 dev-log 4 件（既在迁移 diff 内又脏）。结论：补丁流必须是 git diff c45c6be..9760b3a → 纯快照 git apply；禁止 git apply 到脏工作树，禁止 git checkout/reset/stash 触碰这些文件。
- 尾部提交：0296708 改 workbench.rs 1 行测试断言（NOETOME_DIESW_API_KEY→NOETOME_TANGMAO_API_KEY，负例夹具）+ 交接文档；c9e7edf 只改交接文档（写入 r4 快照路径）。两者都不在 9760b3a 构建面内；若误用 HEAD 构建，二进制行为等价但测试/文档面与固定提交不同源，回执 commit 将无法对齐。

## 四、快照与 SourceManifest 门禁事实

- 正式入口 scripts/build_windows_release.ps1 逐文件校验：manifest.schema_version=1、commit 40 位十六进制、files[]{path,bytes,sha256}；manifest 必须位于 SourceTree 之外；SourceTree 无 .git；TargetDir/OutputRoot 必须全新且互不重叠；树内每个文件必须在 manifest 中（SOURCE_MANIFEST_UNKNOWN_FILE），数量必须相等（SOURCE_MANIFEST_FILE_COUNT）；必备文件含 package.json、package-lock.json、Cargo.toml、tauri.conf.json、tauri.install.conf.json、prepare_windows_installer_payload.ps1、sidecars/pdf_parser/runtime-lock.json。任何脏文件混入即 fail-closed，不会静默通过。
- 候选快照实测（sha256sum 对比 git show <commit>:<path>）：
  - D:/NoetomeBuilds/b19-t03-r4-2a07e7b：worker=223c573c…(=提交)、HANDOFF=18eff1c9…(=提交，非脏版)、无 .git；但 packaging-frozen.json=f114cc8a…(=2a07e7b) ≠ c45c6be 的 b24199c0…，tauri.install.conf.json=c6f22195…(=2a07e7b) ≠ c45c6be 的 8d93c71a…。基点 2a07e7b..c45c6be 缺 8 文件：AGENTS.md、packaging-frozen.json、tauri.install.conf.json、B19-T03_RALPH_STATUS_20261207.md、WINDOWS_INSTALLER_CONTRACT.md、verify_desktop_package.py、test_verify_desktop_package.py、test_windows_release.py。只应用 c45c6be..9760b3a 会保留旧安装配置 → 不同源安装器（payload 根保留行为回退）。
  - D:/NoetomeBuilds/b19-t03-r5-c45c6be：无 .git；worker=223c573c…、packaging-frozen=b24199c0…、tasks.json=359942bf…、test_corpus_pdf=317931fc… 全部等于 c45c6be 提交版；HANDOFF=18eff1c9…(提交版)；WSL_CONTINUATION 不存在。配套 b19-t03-r5-source-manifest.json commit=c45c6be1364dc0d7c4042909b0ce75e41132bf6d。→ 推荐基点。
  - D:/NoetomeBuilds/b19-t03-r4-source（登记 worktree，detached 7d5921b）：status 干净但带 .git，不能直接当 SourceTree；且 7d5921b 基点更旧（缺 b6e73bc 等 5 提交）。
  - D:/NoetomeBuilds/b19-t03-diesw-9760b3a-source.tar：3,051,571,200 B 未完成导出，交接已判死，不得使用。
- 构建后新 manifest 的 commit 字段必须写 9760b3aa46ac61ce108e712e1fcb83f20bf2cee3；建议对快照重算逐文件 sha256 生成新 manifest（沿用 r5 manifest 结构），先 -ValidateOnly 再实建。packaging-frozen.json 由 scripts/verify_desktop_package.py 消费，r5+diff 后其 pin 与 9760b3a 一致（迁移范围未再改它）。

## 五、是否真正影响同源（分层判定）

- 影响产品二进制：仅 sidecars/corpus_pdf/worker.py（include_bytes! 于 corpus/worker.rs:10；每次 cargo build 重嵌入）。脏版对固定验收 PDF（34–56 页、55663426 B、129405d0…）会启用 v2 修正与内存/密码路径变化；对其他输入也有流式快照与缓存行为差异。混入即安装版 ≠ 9760b3a 同源，且 adapter_sha256/parser.adapter_version 指纹会偏离历史 v1 记录。
- 不影响二进制但影响验收语义：HANDOFF_20261201.md 的暂停判据修订（fail-closed 预留）。构建轮排除该文件的同时，验收执行必须采用工作树新版语义，不能拿快照内旧文档当权威。
- 纯流程面：tests/test_corpus_pdf.py、WSL_CONTINUATION、dev-log 4 件。不入 payload、不改二进制；风险是补丁冲突、UNKNOWN_FILE 门禁失败与账本污染，而非安装版行为。
- 反向确认：c45c6be..9760b3a 未触碰 worker.py/test_corpus_pdf.py/HANDOFF；迁移与脏 PDF 工作在文件级正交，可并行保留，互不覆盖。

## 六、给构建轮（task build）的硬约束

1. 源 = 纯提交快照（推荐 r5-c45c6be 复制到全新目录）+ git diff c45c6be..9760b3a；禁止整树复制 mainline 工作区，禁止 git archive HEAD。
2. 禁止对 8 个脏文件做 checkout/reset/stash/clean/add/commit；本审查未动它们，构建轮同样不得动。
3. 新 SourceManifest 钉 commit=9760b3aa46ac61ce108e712e1fcb83f20bf2cee3，逐文件 bytes+sha256 重算；manifest 放快照外；新 TargetDir/OutputRoot；先 -ValidateOnly。
4. 若坚持 r4-2a07e7b 基点，必须改用 2a07e7b..9760b3a（25 文件）并确认含 c45c6be 安装器修复；否则判不同源，拒收。
5. dev-log 脏改动是本轮续接的合法账本状态（in_progress），构建快照内的 dev-log 停留在提交历史态属预期，不得据此把工作树账本“还原”成快照版。
6. 验收语义以工作树 HANDOFF 修订版为准（无新增 Reserved + attempt/budget 稳定；Sent/Unknown 整额预留保留并如实记录）。

## 七、证据命令（均只读，工作目录 /home/lyinn/project/Noetome-mainline）

- git status --porcelain=v1（8 条）；git diff --numstat；git diff --check（exit 0）。
- git diff --name-only c45c6be..9760b3a | wc -l → 17；与脏文件交集 grep → none；2a07e7b..9760b3a → 25。
- git merge-base --is-ancestor：9760b3a∈HEAD、2a07e7b∈c45c6be∈HEAD、7d5921b∈HEAD、b6e73bc∈HEAD；c45c6be∉7d5921b、c45c6be∉2a07e7b。
- sha256sum 对比：工作树 worker=9a22f5c16834341dffa7f26ba6e103c83d694bb3fd410b22ca22067d3b3fe748；HEAD/c45c6be/2a07e7b/r4/r5 worker=223c573c006f05b88715c4ab6bed0cd99899a2c41d08d0397edc4619ebb902d2。
- r4 packaging-frozen=f114cc8aa000404517120c08686ea574012c76abe21b680afd10f43b5f01ffae vs c45c6be=b24199c0204c9c88424743ff1c880ea44f8b529616dfeffc4c9b4c37f5ddef01；r4 install.conf=c6f22195f891608d8d24c8f22475a7d88662a6ede4422ea53a0c083d0126ba78 vs c45c6be=8d93c71a05736507782acf32da6ed89ad3c91e95149b5cd42c204b968ba3242c；r5 两文件均等于 c45c6be。
- include_bytes! 定位：crates/noetome-cli/src/corpus/worker.rs:10；frozen 门：sidecars/corpus_pdf/worker.py:544-556、604、626-627；OCR 复用面 render.py:30 仅用 page_records/geometry_for（worker.py:233/171 仍存在）。
- 门禁代码：scripts/build_windows_release.ps1:85-121（隔离/未知文件/计数/必备清单）；payload 面：scripts/prepare_windows_installer_payload.ps1:15,43,63。

## 八、边界与未验证项

- 本审查未运行构建、未运行 Python/cargo 测试（只读授权）；未逐文件校验 r5 快照全部 3 万余文件与 manifest 的一致性（抽样 5 文件一致），构建轮 -ValidateOnly 会全量复核。
- 未展开 PDF v2 修正的科学正确性评审（超出本任务范围，属另行对抗审查）。
- D 盘快照只读抽查，未改动；b19-t03-r4-source worktree 未触碰。

结论：隔离边界成立——8 个脏文件全部保留于工作树、全部排除于构建快照；以纯 c45c6be 快照（实测 r5 可用）+ c45c6be..9760b3a diff + 钉 9760b3a 的全新 SourceManifest 构建，可保证同源；r4-2a07e7b 基点与任何整树复制路径判为不同源风险，拒收。
