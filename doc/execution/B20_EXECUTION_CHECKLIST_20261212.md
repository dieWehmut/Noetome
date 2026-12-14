# B20 执行清单（主代理）

## 路线 B 接续 · 2026-12-14

本批按 T01 → R01 → R02 顺序执行。接续时工作树为 Noetome-mainline，当时的本地基线为 `14ff7697`，远端为 `19c816ab`。Windows 主代理核实授权、掌握真实材料并负责复验和合并。WSL 子任务按文件划分，可并行，禁止二次派发。开发并发不改变产品服务、外发范围和账本。当前任务状态以[账本](../../dev-log/tasks.json)为准。

1. [T01 离线复测](../validation/assets/B20-T01/closure.md)冻结 25 个失败和 23 个成功对照，按 R1–R8 核对 102 个原子、102 个概念与 138 处证据。13 个超时经过失败处理，化学式误拒使用隔离库验证。旧库、原件和签署状态保留。
2. [R01 生产链路](../validation/B20-R01.md)对账 46 = 41 + 5，覆盖空白页、连续失败、预算快照、服务绑定和恢复，分开验证原文定位与语义。
3. [R02 主题草稿](../validation/B20-R02.md)仅使用 Berg 第 1 章物理页 34–56 及同章重叠记录。主库只读，另建投影，逐条核对主张、隔离风险，在独立 Obsidian 副本实读。19 篇主题中有 167 个已存候选进入正文，缺正文的 4 页保留风险入口。
4. 自 2026-12-15 起，每轮修复后重新自测，按 [AGENTS.md](../../AGENTS.md) 只派一个独立 WSL 子代理只读审查冻结代码。一份明确通过的报告即可满足代码审查要求。主代理核对提交与文件指纹，复验适用的运行、安装、导出和阅读结果。人工签署及产品验收要求不变。下方原执行记录保留当时的审查安排。

### R02 停机与后续边界

2026-12-13 所有者取消 DeepSeek-Flash 的附加任务总量限制，要求最高思考强度。原累计余额、单次操作 1–48 批、输出最多 8,192 Token、失败停机和未知占额仍有效。后续指令将新请求等待上限由 60 秒提高到 300 秒，保留历史记录。第 127 次输出 8,526 Token 后按指令保持停机。仅做本地协调、编排、导出和核验，不重置余额、不启动新模型作业。详见[正式通道与恢复边界](../technical/STUDY_DRAFT.md)。

### B20Q 文本审查

[T02 离线记录](../validation/B20-T02.md)核对了两套历史来源。历史 v6 的 173 条 AI 参考、413 条候选、125 个单元与缺陷 ID 均保留。R01 的同章重叠样本另列。离线逐条处置、调度停止、证据与实际笔记按[生产编译契约](../technical/PRODUCTION_COMPILE_CONTRACT.md)检查。48 个单元的演练使用旧结果，不能据此给新运行计分。

[待签工作簿](../validation/assets/B20-T01/review-workbook.md)人工签署 0 / 269。14 条必要缺口未解除。新运行未授权、未执行，候选分母未知。T03 仍依赖 T02。生产 Vault 和当前章以外的材料仍不在范围内。

## 原执行记录（后续顺序以接续为准）

日期：2026-12-12。状态：B20 已开卡，当前只启动 B20-T01；T02/T03 在前一卡真实验收后顺序启动，同一时间只有一个 `in_progress`。
本文件是执行清单，不是验收通过或质量声明。唯一事实源仍是 `dev-log/tasks.json`。

## 0. 真实基线与已核对事实

- 权威树：`/home/lyinn/project/Noetome-mainline`；起始分支 `codex/b19-t03-local-provider`，HEAD `c909a10514843d9afed13dbce13faeb608a0a06f`，工作树干净，与远端同名分支一致。
- B19-T03 按限定五页同源安装/导出/阅读/生命周期范围完成；本批不重开、不重复验收。
- v6 运行：`210dde0b-2f51-4012-8ed5-d2ed64325b9b`，Berg 第1章物理页 34–56（23页、77,563 UTF-8字节），状态 `needs_review`、`stage=finished`、IR revision 100。
- 运行库与请求/响应原件在仓库外：`/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project/.noetome-compile/`。数据库事实：125 attempts = 100 accepted + 25 failed；units = 100 confirmed + 25 failed。25 个 failed 各只有 1 attempt。
- 173 AI 参考与 errata：`.artifacts/B19-T01/reference/frozen-reference.json`（173 atoms、40 visuals、36 formulas、20 unknowns）与 `reference-errata/errata-v1.json`；annotator=ai、human_review=pending。
- 四份 AI 评审合并报告：`.artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json`；413 candidates；参考召回 88/173、关键 75/146、必要 13/27、准确 315/413、证据 310/413、定位 411/413、笔记 407/413；均为 AI 口径、人工待审，不是人工 gold。
- 旧 run 的 25 个失败已从 `issues` 表逐条复核，失败码分布为：`EXTRACT_TIMEOUT` 13、`EXTRACT_API_INCOMPLETE` 9、`COMPILE_NO_ATOMS` 1、`COMPILE_EVIDENCE` 1、`EXTRACT_KNOWLEDGE` 1。不是 25 个独立质量单元，也不能与 85/98/103 相加。
- 13 个超时 attempt 的 `response.bin` 为 0 字节，receipt `complete=false`、`failure_code=EXTRACT_TIMEOUT`；9 个 `finish_reason=length` 且 `completion_tokens=8192`，正文是推理散文而不是 JSON（`reasoning_tokens=8192` 实测仅 5/9：1 条 8116、3 条 usage 缺该明细）；1 个返回 `{"atoms":[]}`。
- T01-D 用保存的 request/response 真实重放后的校验器结论（2026-12-12 复核）：
  1. `crates/noetome-cli/src/production_compile/indexed_anchors.rs` 的 `span()` 拒绝任何“多锚点覆盖整个片段”的证据；2 锚点短片段天然覆盖全体，本例为模型全选违约，保留 `COMPILE_EVIDENCE`。
  2. `crates/noetome-cli/src/domain.rs` 的 `plain_text()` 把 `](`/`][`/`]:` 一律当 Markdown 链接；化学式 `[H+][OH−]/[H2O]` 命中 `][`，**已用真实重放确认是误拒**并已最小修复；整片段证据那条是模型违反现行“多编号不能全选”契约，规则保留，未改 `indexed_anchors::span()`。
- 解码与提交分别验证。原请求与重建请求分列，提示词漂移不能绕过生产提交校验。

## 1. 本批范围与结束条件

范围：B20-T01 → T02 → T03。不进入 B21、整书编译、完整 PRD、生产 Vault、收费模型扩容。
T01 不调用收费模型；T02 的真实模型对照必须绑定 T01 冻结的输入/范围/程序指纹/既有累计预算；T03 的 OCR/SVG 只做本地、可配置、可回退的有限适配。
结束条件只有两种：三卡在账本为 done 且适用验证、独立审查、推送/远端核对完成；或存在真实硬阻断（含必须具名人工签署）并把不依赖该阻断的工作做完。未签人工门、OCR 不兼容或质量未通过不得包装为 B20 完成。

## 2. B20-T01 执行包（本卡独占，主代理集成）

统一证据目录：仓库内 `doc/validation/assets/B20-T01/` 只放清单、摘要、指纹、工作簿与报告；教材原文/模型原始响应/数据库副本只放仓库外 `/mnt/d/NoetomeBuilds/b20-t01-20261212/`，不进 Git。

| 包 | 内容 | 写边界 | 完成条件 |
| --- | --- | --- | --- |
| T01-A 冻结清单 | 原书SHA、23页页指纹、v6 run、173参考+errata、413候选、四份评审、125 attempts/25 failed 的哈希与路径；仓库外证据只记摘要 | `doc/validation/assets/B20-T01/freeze-manifest.json`、`freeze-report.md` | 所有条目可复算；缺失项明列；不复制教材原文 |
| T01-B 人工审阅工作簿 | 173 atoms+40 visuals+36 formulas+20 unknowns 逐条工作簿、分类/映射/排除理由/签署表；human_review=pending | `doc/validation/assets/B20-T01/review-workbook.*`、`signoff-status.json` | 173/40/36/20 完整；每条有ID、页、主张、当前AI状态、签署栏；不含伪造签名 |
| T01-C 失败归因 | 125 attempts→unit→5类失败码→责任层→失败断言；按 unit_id 去重 | `doc/validation/assets/B20-T01/failure-attribution.json`、`failure-attribution.md` | 100+25 可复算；13/9/1/1/1 与 issues 表一致；明确模型/网络/校验器责任层 |
| T01-D 离线重放 | 从保存的 request-body/response/receipt + unit/page 重建 `Prepared`，走真实 `provider::prepare_with_source_page`/`decode`；保留 S4 违约失败，仅修复 S5 误拒；不改旧 run/旧 DB | `crates/noetome-cli/src/production_compile/replay_tests.rs`（新）、`indexed_anchors.rs`、`domain.rs`、`mod.rs` 注册；仓库外 fixture | 13 超时/9 截断/1 空响应断言稳定；S4 保持失败、S5 隔离提交 RED→GREEN，23 个成功对照重放；`cargo test` 聚焦通过 |
| T01-E 小样冻结 | 复测页/unit、分层、样本数、排除理由、盲审材料、通过阈值；不自动扩范围 | `doc/validation/assets/B20-T01/retest-freeze.json`、`retest-freeze.md` | 在真实结果前冻结；含预算上限与人工盲审表；T01 不调用模型 |
| T01-F 审查与账本 | 2 个以上独立子代理对抗审查（代码/证据各一），修复后复审；devlog complete；提交/推送/远端核对 | 审查报告在 assets；账本/提交 | 审查实际返回 GO；未闭合项单列 |

T01 验收口径：可复算的冻结清单 + 完整审阅工作簿（待签）+ 25 失败归因 + 真实 S5 误拒 RED→GREEN 与 S4 契约保持 + 冻结小样；不宣称人工 gold 已签或章节质量通过。

## 3. B20-T02 执行包（T01 通过后启动）

1. 以 T01 冻结的人工审阅状态为准：未签时只能产出“AI参考/待签”口径的映射与离线修复，不得把 AI 参考当 signed gold。
2. 修复面：调度失败、逐主张抽取、唯一逐字锚定、条件/单位/符号/细节、证据支持、生产 IR、实际笔记映射；每项要有离线反例与 RED→GREEN。
3. 真实模型对照只在 T01 冻结的页/unit/样本/程序指纹/既有预算内执行；新 run 不改旧 run。分别报告：历史 AI 参考 173/v6 候选 413、T01 gold 有效分母（新增/排除/理由）、新 run 候选分母；attempt 与 unit 分列。
4. 出口：小样人工盲审通过才进入当前章有限复测；否则保持 blocked/needs_review。必要遗漏、严重错误、证据缺失仍阻断。

## 4. B20-T03 执行包（T02 通过后启动）

1. 先准备 40 视觉（39必需）/36 公式/20 未知/23 页逐页区域/32 页旧 OCR 交集并集与分母的具名人工冻结材料；旧 32 页是 4 先验+28 后验工程观察，不能整体倒签。
2. `local_multimodal` 独立 profile：地址、模型名、`none|bearer`、DPAPI 凭据引用、超时/字节/页数/重试限额；none 仅字面 loopback 且不发 Authorization；bearer 只用该 profile 用户输入；远程仅明确授权后 HTTPS 且禁 redirect；endpoint/model/profile 变化使旧 probe 失效；不放宽 `local_openai` 保护。
3. OCR/SVG 不复用知识抽取 JSON schema；OCR 文字/表格/图注/坐标分别验收，缺坐标 `bbox=null`/`coordinates_status=unknown`；OCR 不兼容保持 blocked/unsupported；MinerU 回退过同一来源质量门；SVG 先静态消毒再隔离预览，失败保留原图+`needs_review`。
4. 23 页对账单列；39 视觉与 36 公式分别记录语义通过/合规回退/阻断；AI 复评与具名人工验收分列；未签人工门不称本章合格。

## 5. 子代理与验证纪律

- 子代理沿用主代理实际模型与思考强度，不显式指定 provider/model/reasoning_effort；每个任务自包含、写范围互斥；实现者与审查者分离，至少两个独立审查 GO。
- 主执行者独占 `workbench.rs`、持久 store、`provider.rs`、`image_fidelity.rs`、共享 schema；其他人只读或写独立测试/文档。
- 每卡实际运行适用聚焦测试 + `python3 scripts/devlog.py check` + `git diff --check`；Rust 按任务跑 `cargo fmt --all --check`/`cargo check`/`cargo test` 聚焦范围；前端/OCR 另列。
- 未运行、跳过、环境失败、科学未验分别记录；测试数、文件存在、exit 0 不替代产品验收。
- 普通提交/推送已授权，小步提交，核对远端；不 force push、不改全局身份、不改旧 run。

## 6. 人工闸现状

- 173 参考及四份评审均为 AI、human_review=pending；T01 只准备完整可审阅工作簿与签署表。
- T02 的 signed gold、T02/T03 的小样人工盲审、T03 的 40/36/20/23/32 页人工冻结，必须由具名人工签署；未签前相关质量结论一律保持 pending，不伪造。
- OCR 运行时当前 `unknown model architecture: 'unlimited-ocr2'`，未成功不得标可用；SVG 真实调用有输出但科学质量未通过，只能作为候选/回退证据。

## R01 开始 · 2026-12-12

基于 8708c222。T01 冻结 48 项已通过，两份同版复审已回收，Windows 扩展回归继续单列。Windows 258c00f1 基线的合成 CLI 矩阵只有 two_runs、kill、near_limit、empty 通过。success 在空白页导出失败，pause / cancel 超时，malformed / timeout / auth 触发旧全局停止断言。单独记录安装资源目录断言差异。凭据与发布测试改用进程级 Windows PowerShell 模块路径后聚焦通过。

- [x] WSL 实现生产路径与专项反例，保留 T01 回放及桌面协议兼容。
- [x] 原始五页 46=41+5，拒绝可追溯，定位与语义分开。空白页状态一致，连续五次失败停机，鉴权错误即时停止，异常恢复不重复扣费。
- [x] 预算快照不漂移，桌面恢复显示真实绑定。保留现有范围与原件保护，复测合成故障和真实响应。
- [x] 两个独立只读会话检查最终文件，主代理核对差异、检查、提交及远端。

R01 于 2026-12-13 通过同版双审与主代理复核。[回放、故障和独立审查记录](../validation/B20-R01.md)。安装版与实际阅读仍待 R02。

## R02 开始 · 2026-12-13

基线 26c54007 已核对远端。原编译库和来源库只读。主运行 23 页、125 单元、413 个已存候选、678 处证据。五页重叠运行用于对照，保留 41 条已录入、5 条锚点拒绝及缺回执记录。审核工作簿与旧模型评估不作科学真值。

- [ ] WSL 编写独立版本化投影与统一核心。逐条原文定位、主张与核对结果绑定，身份与合并可回退，按主题组织中文草稿、风险和来源索引。验证正文非空、覆盖度、唯一规范说明与所有块链接。
- [ ] 核对实际生产账本与服务身份，先以离线用例验证越界、重启和停机。只有已核查的同一章使用 diesw DeepSeek-Flash。按 12 月 13 日授权改用 max，取消额外任务总额，保留账本，单次输出 8192 以内、60 秒以内。未知占额。桌面和 CLI 复用核心，不触碰原 Vault。
- [ ] 真实结果、故障测试及独立验库。Windows 启动、暂停恢复、导出和 Obsidian 隔离阅读。两次最终同版独立审查。分别记录工程、模型、可读性、科学签署及未验收边界。
