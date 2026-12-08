# B19-T03 保留 PDF 来源限定修正层独立审查（2026-12-08）

- 任务：task-14「独立审查保留的 PDF 来源限定修正层」；Timeline tree=tree-f88050adc04f1e92；tasks=pdf-fidelity。
- 执行者：pdf-fidelity-review（qoder/Qwen4-Max，max）。只读审查+离线实测；未发任何模型请求，未修改任何产品文件，未 commit/push，未用记忆工具。
- 审查对象：`/home/lyinn/project/Noetome-mainline`（分支 codex/b19-t03-local-provider，HEAD fb6af13）未提交改动 `sidecars/corpus_pdf/worker.py`（+356 行级 diff）、`tests/test_corpus_pdf.py`（+286）、`doc/execution/B19-T03_HANDOFF_20261201.md`（1 行：暂停语义改为无新增 Reserved，Sent/Unknown 整额预留 fail-closed 保留）、未跟踪 `doc/execution/B19-T03_WSL_CONTINUATION_20261207.md`；对照 `doc/validation/assets/B19-T03-diesw-evidence-failure-review-20261208.md`（task-13 诊断）。
- 结论：**隔离边界与不误删验证通过（PASS）；但修正层不修复本 run 任何失败引文（0/111 新增精确命中），8 个失败单元全部仍会失败。非阻断缺陷，属范围缺口，需实现代理决策是否扩展 pin。**

## 1. 实际运行的检查（全部真实执行）

### 1.1 focused Python 测试 — 18/18 OK
```
cd /home/lyinn/project/Noetome-mainline
/mnt/d/Noetome/.artifacts/b17-payload-runtime-20261118/python/python.exe \
  -m unittest discover -s tests -p 'test_corpus_pdf.py' -v
→ Ran 18 tests in 5.366s — OK，exit 0
```
- runtime 实测：CPython 3.12.14 + pdfplumber 0.11.9 + pdfminer.six 20251230（与 PARSER pin 一致；worker `check_runtime` worker.py:152-162 强制校验）。
- 主代理报告的「缺 pdfplumber」环境问题确认属实：WSL 系统 python3 无 pdfplumber；本轮改用 D 盘锁定 Windows runtime 经 WSL interop 运行。**注意坑：给 Windows python.exe 传 /mnt/d/... 路径会被解释为 \\mnt\\d\\... 而 WinError 5 拒绝访问；必须用 wslpath -w 转 D:\\... 原生路径。**
- 覆盖含 4 个新增负例/正例：`test_unknown_unruled_table_preserves_v1_text_and_regions`（tests/test_corpus_pdf.py:188）、`test_unknown_figure_preserves_v1_rotated_words`（:205）、`test_frozen_b19_real_header_regions_preserve_body_and_warnings`（:222）、`test_frozen_b19_gate_requires_same_source_and_complete_page_evidence`（:311，逐项扰动 sha/几何/issue 集合/ordinal/bbox±2e-6/不完整规则均回退 v1）、`test_source_replacement_and_truncate_cannot_retarget_parsing`（:471）、`test_snapshot_matches_bytes_across_source_in_place_rewrite`（:505）。

### 1.2 真实 PDF 34–56 页离线 worker — v2 与 v1 基线各一次，均 exit 0
- 输入：`D:/Noetome/.artifacts/b19-t03/ui/runtime-data/projects-diesw-9760b3a-winps51/B19-T03-diesw-9760b3a/.noetome-corpus/e7b6d358-b940-42f4-bdeb-1b41a36b40b6/raw.pdf`。
- 实测 sha256=129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b、55,663,426 B，与 worker.py:42 `_B19_SOURCE` 完全一致；用户教材原件 `D:/同步/生物竞赛/教材/Biochemistry (Berg, Tymoczko, Gatto & Stryer, Internet Archive).pdf` 同 sha 同字节数（三处同源确认）。
- v2（工作区未提交版）：`pages --start-page 34 --end-page 56` → completed, processed_pages=23, counts={needs_review:23}，6.46s；v1（git show HEAD 版，独立 /tmp 副本）→ 同样 23 页 needs_review，5.80s。输出在 /tmp/b19-pdf-fidelity-review/out/{v1,v2}（临时目录，不入库）。

### 1.3 v1↔v2 逐页逐区域 diff（23 页全比对）
- **12 页逐字节不变**：34,38,40,42,43,44,46,48,50,52,54,56（status/text/regions/issues/geometry 全等）。
- **11 页仅 pin 区域变化**：35,36,37,39,41,45,47,49,51,53,55。每页 region 总数不变（如 p35 2217→2217），bbox 全部保留，issue 集合不变（needs_review 警示未删除）。
  - 10 个偶数书页（35/37/39/41/45/47/49/51/53/55）：仅删平铺文本中的页眉 3 行（页码 ordinal 0、'CHAPTER 1 Biochemistry:'、'An Evolving Science'；p39 为 ordinal 0/2/3），region 置空串但保留 bbox——科学正文零触碰。
  - p36：仅 3 个竖排物种名替换 sullicaB→Bacillus（ord 63）、omoH→Homo（ord 65）、aeZ→Zea（ord 67），bbox 不变。
- **未知 PDF 不变性**：修正入口三重门 worker.py:544-562 `_matches_b19_source`（字节长+sha256+范围含 pin 页）→ :284-293 `_b19_geometry_matches`（media/crop/矩阵/rotation/user_unit 全精确，容差 1e-6）→ :325-331 `_apply_b19_page_fix`（status==needs_review + issue 集合全等 + 逐条 ordinal/kind/原文/bbox pin，任一不符整页回退 v1）。替换类还要求字形见证 :296-322 `_b19_btt_support`（唯一非 upright 原词、bbox 精确覆盖、每字符矩阵 b>0,c<0 竖排、btt 回读唯一词==replacement 且字符多重集守恒）；见证不可用也回退（:348-350）。测试负例逐项验证。**结论：仅指定 PDF+几何+逐区域 pin 生效，未知 PDF 数学上走不进修正分支。**

### 1.4 失败页对应修正核验（对照真实 run add0e178 的 9 份已存响应，纯离线重放）
- compile.sqlite 只读副本核验：23 个 unit 的 unit_json.text 与 v1 页文本逐一全等（unit==v1text:True ×23），确认固定文本即 v1 平铺文本。
- 从 attempts/*/response.bin 提取 111 条模型引文（p41 坏 JSON 无法解析，与诊断一致）：
  - **精确命中 v1=70/111，v2=70/111；新增命中 0，回归 0**（逐引文双向差集均为空）。
  - p37（唯一 confirmed）17/17 在 v2 仍全命中——修正不破坏已成功页。
  - p36 最小失败样本 'Key metabolic processes…'：v2 仍是 'K ey metabolic…'（drop-cap 拆词未 pin）；14 条引文精确命中 0→0，空白归一化后 4→4。
  - p35 失败引文根因是公式碎片 'CH OH\\n2' 插句（v2 原样保留），页眉删除与之无关；p34 OUTLINE 侧栏、p38 '1.2 DNA…'/'d ouble'/'M ost'、p39 'T he'、p40 '1.3 Chemical Concepts'/'(cid:2)'、p42 FIGURE 1.11 图注插入——**全部在 v2 中原样存在**。
- 即：本修正层修的是页眉噪声与竖排物种名（真实改善、无误删），但 6 个 COMPILE_EVIDENCE 失败的直接根因（公式碎片/侧栏/图注插句、drop-cap 拆词、cid 残留）和 2 个 EXTRACT_API_CANDIDATES（模型 JSON/schema 违规）都不在其 pin 范围内。**重跑同 run 预期仍 8 失败/1 成功，不能据此宣称证据闭环已修复。**

## 2. 宿主侧一致性（只读代码核对）
- `crates/noetome-cli/src/corpus/worker.rs:10` `include_bytes!("../../../../sidecars/corpus_pdf/worker.py")`：宿主嵌入工作区文件，:221/:266 以 sha256(WORKER) 记 adapter_sha256——未提交 worker 改动会进入下一次构建，无独立版本 pin 挡路；PARSER.adapter_version 已升 v2（worker.py:29），宿主不校验该字符串（corpus 路径无 'noetome-corpus-pdf' 字面 pin），不会因 v2 拒收。
- 空串 region 兼容：`crates/noetome-cli/src/production_compile/indexed_anchors.rs:190-204` 对齐器按字节 cursor 累加 region_text，空串零长可对齐，且 `region_text.trim().is_empty()` 时 bbox 置 None——页眉置空不破坏定位。`indexed_tests.rs:253` 有空 region 专项测试。
- 快照防篡改：`frozen_source`（worker.py:565-584）O_EXCL|O_NOFOLLOW 私有副本 + `file_identity`（:539-541 dev/ino/size/mtime_ns）前后核验，解析中源被改写也只用原字节（测试 :505 实证）。

## 3. 缺陷/风险清单（无阻断项）
1. **范围缺口（主要发现，非缺陷）**：修正层不覆盖任何失败引文的根因碎片；若目标是让 add0e178 的 8 个失败单元转绿，需实现代理扩展 pin（公式碎片/drop-cap/图注/侧栏）或另做决策。本轮审查不自行修复（按任务指示）。
2. **页眉信息从平铺文本消失**：章节运行头 'CHAPTER 1 Biochemistry: An Evolving Science' 与页码不再进入 unit 文本。region+bbox 保留、PDF_VISUAL_CONTENT 等警示保留，可回溯原件；但若下游有按页码/章节头文本检索的逻辑会失去该线索。属设计取舍，已如实记录。
3. **硬编码 pin 的维护成本**：_B19_PAGES 精确 bbox（1e-6 容差）绑定这一份 sha 的这一个版式；PDF 换版即整体失效（fail-closed 回退 v1，安全但静默）。建议后续在 preflight/文档标注 pin 覆盖页清单，避免误以为通用能力。
4. **未验证项（诚实声明）**：未运行 Rust 宿主端到端（cargo 测试/真实 compile 流程）验证 v2 页 JSON 经 store→units→verify_quotes 全链路；未发模型请求，故「扩展 pin 后模型能否给出逐字引文」未证；p40/p41 模型违规与 PDF 层无关，任何 PDF 修正都不解决。WSL 系统 python3 缺 pdfplumber 的环境问题仍在（本轮用锁定 Windows runtime 绕过，非修复）。
5. dev-log 四件（DONE/STATUS/TODO/tasks.json）同在工作区改动中，tasks.json 仅 B19-T03 todo→in_progress + start 历史追加，与本任务一致，未见异常；按指示未触碰。

## 4. 交付物与边界
- 本报告：doc/validation/assets/B19-T03-pdf-fidelity-review-20261208.md（唯一写入文件）。
- 临时证据（/tmp/b19-pdf-fidelity-review/：v1/v2 worker 副本、46 份页 JSON、比对/引文重放脚本、运行日志）留在 /tmp 供复核，不入库。
- 工作区 git status 与审查开始时一致（7 modified + 1 untracked），产品文件零改动。
- 建议主代理：本层可保留合并（隔离/不误删已证），但**不要把它当作 add0e178 失败的修复**；是否扩展 pin 由实现代理另行立项，扩展后须重跑本报告的引文重放对比。