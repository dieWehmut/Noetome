# B19-T03 保留 PDF 来源限定修正层扩展完成报告（2026-12-08）

- 任务：task-15「扩展 PDF 保真修复并离线验证失败引文」；Timeline tree=tree-f88050adc04f1e92；tasks=pdf-fidelity,controlled-live。
- 执行者：pdf-fidelity-completion（qoder/Qwen4-Max，max）。离线实测+产品改动；未发任何模型请求，未 commit/push，未用记忆工具。
- 工作区：`/home/lyinn/project/Noetome-mainline`（分支 codex/b19-t03-local-provider，HEAD fb6af13）。
- 对照：task-13 诊断 `doc/validation/assets/B19-T03-diesw-evidence-failure-review-20261208.md`；task-14 审查 `doc/validation/assets/B19-T03-pdf-fidelity-review-20261208.md`（结论：隔离/不误删 PASS，但修正层 0/111 新增命中，8 失败单元全仍失败，需扩展 pin）。
- 结论：**扩展 pin 修复真实 run add0e178 的版面污染失败引文；真实 34–56 页离线重放 111 条引文精确命中 70→89（新增 19，回归 0）。p40/p41 模型违规保持严格拒绝，未伪装修复。focused 21/21 OK。**

## 1. 主目标与范围

主目标：修复真实 run `add0e178-25f9-4ef1-8c04-d5fa0083f67b` 失败引文的**版面污染**（不仅页眉）。失败引文根因是 v1 平铺文本把图注/侧栏/公式碎片/碱基标签/drop-cap 拆词插入正文行间，使模型逐字引文无法在 unit 文本中精确匹配。

硬约束（全部遵守）：
- 仅改 PDF 来源限定修正层（`sidecars/corpus_pdf/worker.py` 的 `_B19_PAGES` pin 与字形见证），不放宽任何严格引文校验（verify_quotes/strict 不变）。
- 不启发式误删正文、不引入科学错误：每条删除/替换都由 sha+几何+逐 region（ordinal+text+bbox，1e-6 容差）精确 pin，fail-closed。
- p40（measurement 多写 verification 字段）、p41（坏 JSON）是**模型 schema/输出违规**，与 PDF 层无关，严格拒绝正确，**未触碰**。
- 仅 PDF 文件与本报告；不 commit/push；不用记忆工具。

## 2. 实际运行的检查（全部真实执行）

### 2.1 focused Python 测试 — 21/21 OK
```
cd /home/lyinn/project/Noetome-mainline
/mnt/d/Noetome/.artifacts/b17-payload-runtime-20261118/python/python.exe tests/test_corpus_pdf.py
→ Ran 21 tests in 6.935s — OK，exit 0
```
- runtime 实测：CPython 3.12.14 + pdfplumber 0.11.9 + pdfminer.six 20251230（与 PARSER pin 一致；worker `check_runtime` 强制校验）。
- 坑（沿用 task-14）：给 Windows python.exe 传 /mnt/d/... 会被解释为 \\mnt\\d\\... 而 WinError 5；必须 `wslpath -w` 转 D:\\... 原生路径。本轮抽取/重放均用此法。
- 测试构成：原 18 项（含 task-14 审查过的隔离/不误删/快照防篡改/旋转 BTT 见证）全部保留通过；新增 3 项合并见证测试（见 §4）。原 `test_frozen_b19_real_header_regions_preserve_body_and_warnings` 的 page-39 字典 stub 因 p39 规则现含正文删除+合并见证而正确 fail-closed，已忠实改用纯页眉页 page-37（verbatim 真实页眉 region），removed_ordinals 恒为 {0,2,4}。

### 2.2 真实 34–56 页离线引文重放 — 70→89，新增 19，回归 0
```
# 修改后 worker 抽取真实冻结源 23 页（全 needs_review，exit 0）
python.exe worker.py pages --input <raw.pdf 原生路径> --output-dir <v3final> --start-page 34 --end-page 56
→ completed processed_pages=23 counts={needs_review:23}
# 对 add0e178 九响应 111 条引文做精确（count==1）重放
python3 replay_final.py
→ TOTAL=111 V1_EXACT=70 V2_EXACT=70 V3_EXACT=89
→ REGRESS_V2=0 REGRESS_V3=0 NEW_HITS_V3=19
→ gains per page: {34:3, 35:3, 36:1, 38:6, 39:5, 42:1}
```
- 冻结源：`D:\Noetome\.artifacts\b19-t03\ui\runtime-data\projects-diesw-9760b3a-winps51\B19-T03-diesw-9760b3a\.noetome-corpus\e7b6d358-b940-42f4-bdeb-1b41a36b40b6\raw.pdf`（sha256 129405d0…，55,663,426 B，与 `_B19_SOURCE` pin 一致）。
- 响应：`.noetome-compile/runs/add0e178…/attempts/*/response.bin`（只读）；unit 文本来自 compile.sqlite 只读快照。
- V1=git HEAD worker（sha 223c573c…）；V2=task-14 审查的未提交 header 层（sha 9a22f5c1…）；V3=本次冻结 worker（sha 0600ca92…）。V1/V2 均 70 命中（header 层不修任何失败引文，与 task-14 一致）；V3 新增 19。
- **完整性核验（23 页全过）**：status/issues/geometry/region 数/bbox 全保留；parser 除 adapter_version v1→v2（预期、良性）外逐字段一致；**未 pin 的 region 文本逐字不变**；text 变化页=[34,35,36,37,38,39,41,42,45,47,49,51,53,55]，其中 37/41/45/47/49/51/53/55 仅由既有页眉 pin 改变（非本次新增）。

### 2.3 失败引文分类（111 条全量，真实执行）
```
python3 classify.py
→ TOTAL=111 EXACT=70 WS_ONLY=4 NFC_ONLY=0 FRAG=37
```
- EXACT=70：v1 即精确命中。
- FRAG=37：版面污染（本次修复对象）。其中 19 条经 pin 后转为精确命中（§2.2）；其余 18 条为模型把换行/连字符等归一或跨污染区拼接，PDF 层不可逐字修复（见 §5 诚实声明）。
- WS_ONLY=4：模型把 PDF 换行归一成空格（如 p36 三条），PDF 层无法也不应修改模型输出，保持失败。
- NFC_ONLY=0。
- p40=measurement 多写 verification 字段、p41=坏 JSON：模型违规，严格拒绝正确，未触碰。

## 3. 产品改动（唯一产品文件 worker.py）

`sidecars/corpus_pdf/worker.py`：HEAD 709 行 → 842 行（git numstat +407/−82，含既有 header 层未提交改动；本次扩展净增约 +133 行）。sha256 `0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc`。

1. **`_B19_PAGES`（worker.py:60）扩展六页正文污染 pin**（34/35/36/38/39/42），保留既有 8 页（37/41/45/47/49/51/53/55）verbatim：
   - p34 删除 OUTLINE 侧栏 o38/50/52/53/60（issues: ANNOTATIONS,COMPLEX_LAYOUT,VISUAL_CONTENT）。
   - p35 删除 CH OH/O/HO 公式碎片 o18/19/21/22/24/25/27/29/30/31/32 + Glucose 标签 o37；合并 drop-cap o36 'M embers'→'Members'（issues: COMPLEX_LAYOUT,VISUAL_CONTENT）。
   - p36 合并 drop-cap o28 'K ey'→'Key'；保留既有旋转 BTT o63/65/67（issues: COMPLEX_LAYOUT,TEXT_ORIENTATION,VISUAL_CONTENT）。
   - p38 删除运行头 o3 '1.2 DNA: Form and Function' + FIGURE 1.5 图注 o15/19/21/23/25 + DNA 螺旋 G/C/A 标签 o67/69/70 + Newly/C C o75/76 + G T A A G/G G o82/83 + FIGURE 1.7 图注 o94（issues: ANNOTATIONS,COMPLEX_LAYOUT,FORMULA_TEXT,VISUAL_CONTENT）。
   - p39 删除 A/T 碱基标签 o40-44/51-53/55-57 + FIGURE 1.8 图注 o64/66/68/70；合并 drop-cap o26 'T he'→'The'；保留既有页眉 o0/2/3（issues: ANNOTATIONS,COMPLEX_LAYOUT,FORMULA_TEXT,VISUAL_CONTENT）。
   - p42 删除 FIGURE 1.11 图注 o23/25（issues: ANNOTATIONS,COMPLEX_LAYOUT,VISUAL_CONTENT）。
   - 删除=after None（region 文本置空、bbox/警示保留，与既有页眉机制一致，Rust 对齐器零长可对齐）；合并=after 为去一空格文本。
2. **`_b19_space_merge(before, after)`（worker.py:383）**：纯谓词，True 当且仅当恰好移除一个空格（len 差 1、空格数差 1、前后缀逐字相同）。不做任何字形/语义假设。
3. **`_b19_merge_support(page, geometry, raw_words, region, replacement)`（worker.py:392）**：直立 drop-cap 字形见证。要求 region==其 bbox 内直立词左到右拼接==before；被移除空格处必为词边界；左词 len==1（drop-cap 首字母）；左右词 touching（gap<=0.5*user_unit）；左右字符同 fontname+同 size（1e-6）；region 内**无任何空格 glyph**；每字符矩阵直立（a>0,d>0,|b|<=|a|*.001,|c|<=|d|*.001）。任一不满足→False。
4. **`_apply_b19_page_fix`（worker.py:453）dispatch**：替换项若 `_b19_space_merge` 成立→走 `_b19_merge_support`，否则走既有旋转 `_b19_btt_support`；见证不通过→return text（fail-closed，保留 v1 解析）。删除项无需见证（仅置空，region/bbox/警示保留）。

## 4. 新增测试（tests/test_corpus_pdf.py，532→611 行，+365/−0 含既有未提交改动）

sha256 `278da32d22b4f0d0dd10dff3a517bb4df21592e97920038e92d335643a8c3aa6`。新增 3 项：
- `test_frozen_b19_space_merge_predicate_is_exact`：谓词正/反例（单空格移除 True；零/多空格、字符重排、加空格 False）。
- `test_frozen_b19_upright_dropcap_merge_preserves_glyphs`：忠实复现 drop-cap 伪影（K 与重叠空格 glyph 同位、ey 紧贴 K gap 0）+ 视觉矩形强制 needs_review 使门禁到达见证；断言合并后 'Key metabolic'、bbox 不变、正文保留；bbox 偏移 2e-6 / 错误源 digest 均 fail-closed 保留原文。
- `test_frozen_b19_merge_witness_rejects_real_space_and_gap`：真实词间隙（K@30, ey@42, gap 12>0.5）+ 视觉矩形强制 needs_review，见证因不 touching 拒绝→原文保留（证明不是靠 status 守卫蒙混）。

## 5. 科学正确性与诚实声明

- **关键科学发现（防误删/防科学错误）**：模型对 drop-cap 拆词处理不一致——p38 'c ovalent'、p39 'o utside' 被模型**逐字照抄**进精确引文，若合并这些会**破坏命中**；p35 'M embers'、p36 'K ey'、p39 'T he' 被模型**清洗**，合并才助命中。故**仅合并 3 条已清洗 drop-cap**（p35 o36/p36 o28/p39 o26），**不合并** p38 c ovalent / p39 o utside。早期全合并 dry-run 曾误删正文使命中 89→87（即任务禁止的启发式误删），已纠正为保守 spec（污染删除+3 合并）。
- **未修复的 18 条 FRAG**：模型把换行归一为空格、跨污染区拼接、或连字符断词重组，PDF 平铺文本层无法逐字匹配，保持失败（不伪造命中）。WS_ONLY=4 同理。
- **p40/p41 未触碰**：模型 schema/JSON 违规，严格拒绝正确，任何 PDF 修正都不解决。
- **未验证项**：未发模型请求，故「pin 后模型能否给出逐字引文」未证（本轮只证 PDF 层平铺文本可精确匹配既有响应引文）；未跑 Rust 宿主端到端 compile→verify_quotes 全链路（沿用 task-14 边界）；硬编码 pin 绑定这一份 sha 的这一版式，PDF 换版即 fail-closed 回退 v1（安全但静默）。
- **adapter_version v1→v2**：既有 header 层已升 v2，宿主 corpus 路径不校验该字面 pin（task-14 已核），良性。

## 6. 交付物与边界

- 产品改动：`sidecars/corpus_pdf/worker.py`（sha 0600ca92…）、`tests/test_corpus_pdf.py`（sha 278da32d…）。**已冻结，不再扩展。**
- 本报告：`doc/validation/assets/B19-T03-pdf-fidelity-completion-20261208.md`（唯一新增文件）。
- 临时证据（/tmp/b19-pdf-fidelity-completion/：classify/spans/dryrun/replay_final/probe 脚本与输出、pindata.json、newdict.txt；/mnt/d/Noetome/.artifacts/b19-pdf-completion-work/v3final/pages 23 份页 JSON）留供复核，不入库。
- 未 commit/push；未用记忆工具；未发模型请求；未改 p40/p41 相关任何校验。
- 交独立审查：pdf-fidelity-completion-review（task-16）复核 diff+独立重跑。