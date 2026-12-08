# B19-T03 PDF 失败引文扩展修复独立复核（2026-12-08）

- 任务：task-16「独立复核 PDF 失败引文扩展修复」；Timeline tree=tree-f88050adc04f1e92；tasks=pdf-fidelity,controlled-live。
- 执行者：pdf-fidelity-completion-review（qoder/Qwen4-Max，max）。只读审查+独立离线实跑；未发任何模型请求，未修改任何产品文件，未 commit/push，未用记忆工具。
- 审查对象：`/home/lyinn/project/Noetome-mainline`（分支 codex/b19-t03-local-provider，HEAD fb6af13）冻结改动 `sidecars/corpus_pdf/worker.py`（sha256 0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc，517→842 行，git numstat +407/−82）、`tests/test_corpus_pdf.py`（sha256 278da32d22b4f0d0dd10dff3a517bb4df21592e97920038e92d335643a8c3aa6，246→611 行，+365/−0 纯新增）；对照 task-15 完成报告 `doc/validation/assets/B19-T03-pdf-fidelity-completion-20261208.md`（sha256 65ed74c5…）、task-14 审查 `doc/validation/assets/B19-T03-pdf-fidelity-review-20261208.md`、task-13 诊断 `doc/validation/assets/B19-T03-diesw-evidence-failure-review-20261208.md`。
- **结论：GO（task-15 范围内）。独立复跑全部关键数字与实现者声明一致：focused 21/21 OK；真实 34–56 页离线重放 111 条引文精确唯一命中 70→89（新增 19，回归 0）；来源/几何/逐 region pin 与字形见证独立验证通过；无误删、无目标外改动、严格引文校验未放宽。剩余 4 个单元（p36/p38/p40/p41）仍有失败引文/坏 JSON，属如实声明的未修复残留，非本层缺陷；controlled-live 不得把本层当作 add0e178 全量转绿。**

## 1. 独立实跑（全部真实执行，非转述）

### 1.1 focused Python 测试 — 21/21 OK（独立复跑）
```
cd /home/lyinn/project/Noetome-mainline
/mnt/d/Noetome/.artifacts/b17-payload-runtime-20261118/python/python.exe tests/test_corpus_pdf.py -v
→ Ran 21 tests in 5.996s — OK，exit 0
```
- runtime 实测 CPython 3.12.14 + pdfplumber 0.11.9 + pdfminer.six 20251230，与 PARSER pin 一致（worker.py:209 check_runtime 强制）。
- 沿用 task-14 坑位：Windows python.exe 必须收 wslpath -w 原生路径（/mnt/d 会被解释为 \\mnt\d 而 WinError 5）；读 UTF-8 JSON 需 -X utf8（否则 GBK 解码错）。
- 证据：/tmp/b19-pdf-completion-review/focused-tests.out。

### 1.2 真实 34–56 页离线重放（自建管道，不复用实现者输出）
- 源 PDF：`/mnt/d/Noetome/.artifacts/b19-t03/ui/runtime-data/projects-diesw-9760b3a-winps51/B19-T03-diesw-9760b3a/.noetome-corpus/e7b6d358-b940-42f4-bdeb-1b41a36b40b6/raw.pdf`，实测 sha256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`、55,663,426 B，与 worker.py:42 `_B19_SOURCE` 完全一致。
- HEAD 基线：`git show fb6af13:sidecars/corpus_pdf/worker.py`（sha256 223c573c…，与 task-14 v1 副本逐字节相同）独立抽取 34–56 → 23 页全 needs_review，exit 0；23 页 JSON 与 task-14 reviewer v1 **逐字节一致（0 页差异）**。
- 冻结版：工作区 worker.py（0600ca92…）独立抽取 34–56 → 23 页全 needs_review，exit 0；23 页 JSON 与实现者 `/mnt/d/Noetome/.artifacts/b19-pdf-completion-work/v3final/pages` **逐字节一致（0 页差异）**。
- 证据：/tmp/b19-pdf-completion-review/{head-run,frozen-run}.jsonl/.err、out-head/pages、out-frozen/pages（各 23 份）。

### 1.3 引文重放 — 70→89（+19，回归 0），独立脚本复核
- 自建 /tmp/b19-pdf-completion-review/replay.py：读只读快照 `/tmp/b19-compile-ro.sqlite`（sha256 9a5ea14a…，与生产 compile.sqlite 逐字节一致）run `add0e178-25f9-4ef1-8c04-d5fa0083f67b` 的 units/attempts + 9 份 response.bin；判定语义 `text.count(quote)==1`，与生产 Rust `precise_evidence.rs:66-84` verify_quotes（find 首命中 + 前进一个字符再 contains 判重叠重复）等价。
- 基线自检：HEAD vs HEAD → TOTAL=111 UNIQUE=70 REGRESS=0（与 task-13/14 的 70 一致）。
- **HEAD vs 冻结版 → TOTAL=111 V1_UNIQUE=70 V3_UNIQUE=89 REGRESS=0 NEW_HITS=19**；gains 按页 {34:3, 35:3, 36:1, 38:6, 39:5, 42:1}，与实现者 replay_final 完全一致。
- 每单元失败引文数（v1→v3）：p34 3→0、p35 3→0、p36 14→13、p37 0→0、p38 9→3、p39 5→0、p40 6→6、p42 1→0；p41 坏 JSON 仍解析失败（不计引文）。仍有 ≥1 失败引文的单元：[36, 38, 40]，另 p41 坏 JSON。41−22=19 与新增命中数自洽。
- 证据：/tmp/b19-pdf-completion-review/baseline-selfcheck.out 及重放 stdout（本报告 §1.3 数字即其输出）。

### 1.4 完整性核对（自建 integrity.py，强于实现者版本）
23 页逐页断言全部通过：status/issues/geometry/width_pt/height_pt/rotation/parser（除 adapter_version v1→v2）/region 数/每 region ordinal+kind+bbox 全保留；**每条 pin 的 before-text 与 HEAD 真实抽取逐字相等**（证明 pin 来自真实版式而非臆造）；替换后文本与 pin after 精确相等；未 pin region 文本 23 页逐字不变；平铺 text == 非空 region 文本 join（与 worker 契约一致）。text-changed 页恰为 14 个 pin 页 [34,35,36,37,38,39,41,42,45,47,49,51,53,55]，无目标外改动。

### 1.5 字形见证独立探针（真实 PDF 上直接调用见证函数）
/tmp/b19-pdf-completion-review/witness_probe.py 用锁定 runtime 打开真实源 PDF：
- 3 条 drop-cap 合并（p35 o36 'M embers'→'Members'、p36 o28 'K ey'→'Key'、p39 o26 'T he'→'The'）：`_b19_space_merge`=True 且 `_b19_merge_support`=True（真实字形见证通过：单字母首+touching gap≤0.5+同字体同字号+region 内无空格 glyph+直立矩阵）。
- p36 旋转名（sullicaB→Bacillus、omoH→Homo、aeZ→Zea）：merge 谓词=False，按设计走既有 BTT 旋转见证路径（task-14 已验证该路径）。
- 负例：目标 region bbox 扰动 +2e-6 → `_apply_b19_page_fix` 整页 fail-closed 返回 v1 原文；geometry width_pt +1.0 → 同样 fail-closed。三页均验证。
- 输出末行 WITNESS PROBES OK。

### 1.6 相邻套件（附带回归面）
- test_verify_scan_formula：52 tests OK (skipped=2)；test_text_api_credential：11 OK；test_text_api_native_cli：2 OK (skipped=2)；test_text_model_profile：10 OK（均用锁定 runtime，discover 模式）。
- **test_scan_api_credential：FAILED (failures=34, errors=4)——环境性、与本改动无关**：该套件 0 处引用 corpus_pdf/sidecars（grep 证实），只调 scripts/invoke_scan_api_credential.ps1；失败样本均为 PowerShell 拒绝 UNC 路径 `\\wsl.localhost\...`（乱码报错「& : …拒绝访问」）、drvfs 上 os.link 硬链接失败等 WSL/interop 限制。mainline 工作区 scripts/ 与 crates/ 零改动（git diff crates/ = 0 行），失败不可能由 task-15 diff 引起。未宣称该套件通过；它需要原生 Windows 路径环境复跑（属 diesw/build 线职责）。

## 2. 代码审查（只读）

### 2.1 隔离与 fail-closed 门禁链（worker.py）
- :737 `frozen_b19 = action=="pages" and _matches_b19_source(...)`；:677-695 源匹配 = 字节长度 55,663,426 + 全文件 sha256 + 页范围含 pin 页 + 读前后 file_identity(dev/ino/size/mtime_ns) 一致（变更即抛 PDF_INPUT_CHANGED）。
- :698-717 frozen_source：O_EXCL|O_NOFOLLOW 0600 私有快照，只解析副本字节（task-14 已实证防改写/防重定向，本轮 tests 21/21 含该两项）。
- :453-459 `_apply_b19_page_fix` 门禁：页号在 _B19_PAGES + status==needs_review + `_b19_geometry_matches`（media/crop/pdf_to_display/width/height 1e-6 容差，coordinate_space/rotation/user_unit 精确）+ 警示码集合恰等。任一不符 → 原样返回 v1。
- :461-467 逐 region pin：ordinal 界内 + kind==text + before-text 逐字相等 + bbox 1e-6 相等；任一不符 → 整页放弃（不做部分修改）。
- :470-483 替换项必须过字形见证（merge 谓词成立走 :392 `_b19_merge_support`，否则走既有 :354 `_b19_btt_support`）；见证异常 (AttributeError/KeyError/TypeError/ValueError/WorkerError) → fail-closed 保留 v1，不使解析失败。
- :484-495 删除项仅置空 region 文本，bbox/kind/ordinal 保留；issues/警示不动；全空则放弃。与 Rust 对齐器兼容（indexed_anchors.rs:84-90 空串零长可对齐、trim 空则 bbox=None；task-14 已核）。
- `_b19_space_merge`（:383-389）纯谓词：恰少 1 字符且恰少 1 空格、其余逐字保序——测试 :313-325 正反例覆盖（含 'a b c'→'ab c' True、'ab c'→'a bc' False 的移位反例）。
- `_b19_merge_support`（:392-450）：region bbox 内直立词串 join==before、被删空格恰在词边界、左词单字母、touching gap≤0.5pt、首字符同 fontname 同 size(1e-6)、region 内任何字符不得是空格 glyph、全字符矩阵直立(a>0,d>0,|b|≤|a|·.001,|c|≤|d|·.001)。比 task-14 的 BTT 见证更严（BTT 要求 b>0,c<0 旋转），两条路径互斥分派正确。

### 2.2 科学不误删（逐页人工核对真实抽取）
- p34：删 OUTLINE 侧栏头 + 右栏章节导航（x≈420–542，正文在 x≈58–394）；正文 'B/iochemistry is the study…' 等逐字保留。
- p35：删葡萄糖结构式碎片（CH OH/2/O/HO C H/OH/HO，x≈36–193 图区）+ 'Glucose' 图标签；合并 'M embers'→'Members'（模型已清洗该词，重放证实 +1 命中）。
- p36：删进化树标签 BACTERIA/EUKARYA/ARCHAEA（图区 y≈505）；旋转物种名走 BTT 见证转正（Bacillus/Homo/Zea，task-14 既有）；合并 'K ey'→'Key'（+1 命中，'Key metabolic processes also are common to many organisms.' 转精确）。
- p38：删运行头 '1.2 DNA: Form and Function'、FIGURE 1.5/1.7 图注首行、碱基标签 G/C/A/Newly C C/G T A A G/G G（图区）。**保守不合并 'c ovalent'**——模型逐字照抄进引文，重放证实 'Hydrogen bonds…c ovalent bonds…' 因保留原样而新增命中；合并反而回归（实现者早期全合并 dry-run 89→87 的教训与本轮 REGRESS=0 相互印证）。
- p39：删碱基标签 A/T/A T/T A（x≈48–214 左图区）+ FIGURE 1.8 图注 4 行；合并 'T he'→'The'（+1）；**保守不合并 'o utside'**（模型逐字照抄）。右栏正文（x≈242–553）逐字保留。
- p42：删 FIGURE 1.11 冰结构图注 2 行；正文 'The interactions of nonpolar molecules with water\nmolecules…' 转精确（+1）。
- 所有删除项 region+bbox 保留、PDF_VISUAL_CONTENT 等警示保留 → 可回溯原件；未 pin 文本 23 页逐字不变（§1.4 机器断言）。**未发现任何正文句子被删或科学内容被改写。**

### 2.3 模型违规不放宽
- crates/ 工作区 diff = 0 行；`precise_evidence.rs` verify_quotes、strict_json、deny_unknown_fields 全部未动。
- p40 平铺文本 HEAD==冻结版逐字节相同（6 条失败引文原样保留失败）；p41 仅既有 v2 页眉层置空 o0/o2/o4，正文未动，坏 JSON 响应仍解析失败被拒。**未伪造 p40/p41 修复。**

### 2.4 测试改动审查（+365/−0，无删除无弱化）
- 新增 3 项：谓词正反例（:313）、authored 忠实 drop-cap 正例（:327，K 与重叠空格 glyph 同位 + ey touching gap 0 + 视觉矩形强制 needs_review 使门禁真正到达见证；断言合并后文本/bbox 不变/正文保留；bbox+2e-6 与错误 digest 均 fail-closed）、真实词隙反例（:367，K@30 ey@42 gap 12>0.5 → 见证拒绝保留原文）。
- 既有 header 测试 page39→37 换页**忠实且必要**：p39 现有正文 pin，旧纯页眉 stub 不再匹配完整规则会 fail-closed，换到纯页眉 p37 保持原测试意图。我独立核对：现 samples 5 页（37/41/45/49/53）共 32 条 (ordinal,text,bbox) 全部与真实冻结源 HEAD 抽取逐字一致（text 相等、bbox≤1e-6）；fixtest.py 显示被换下的旧 p39 样本同样来自真实源。非削弱断言。
- 既有 gate 测试（:390）保留并含不完整 pin/顺时针旋转/发散 bbox 的 fail-closed 反例。

### 2.5 宿主一致性
- `crates/noetome-cli/src/corpus/worker.rs:10` include_bytes! 嵌入工作区 worker.py，:221/:266 记 sha256(WORKER) 为 adapter_sha256；crates/scripts/tests 中 'noetome-corpus-pdf-v1' 字面 pin 0 处（grep 证实），v2 不会被拒收。
- 注意（非阻断）：工作区两文件为 CRLF、HEAD blob 为 LF（git 警告 CRLF→LF）。include_bytes! 在构建时读工作区字节，故 commit 前构建与 commit 后（Linux checkout LF）构建的 adapter_sha256 会不同。**建议提交后再做正式构建**，保证快照哈希与提交源一致；Python 语义不受 CRLF 影响（21/21 已证）。

## 3. 剩余风险与未验证项（诚实声明）
1. **残留失败（非本层缺陷，范围已冻结）**：p36 13 条（换行↔空格 ws_only、跨污染区拼接、连字符断词重组——模型清洗行为，平铺文本层无法逐字匹配）；p38 3 条（模型引文跨已删图注首行 o94 与保留的图注续行 o96/o98/o100 拼接；续行属图注文本但本轮保守未删）；p40 6 条 + p41 坏 JSON（模型 schema/输出违规，任何 PDF 修正不解决）。**受控 live 重跑时这 4 个单元预计仍失败**；add0e178 全量转绿需另行处理模型违规与残留清洗类失败，不得据本报告宣称。
2. **未发模型请求**：本轮只证「既有响应的引文在修正后平铺文本中可精确唯一重定位」；新 live run 中模型面对干净文本能否给出逐字引文未证（p37 干净页全命中是间接佐证，非证明）。
3. **未跑 Rust 宿主端到端**（cargo/真实 compile→store→verify_quotes 全链路）与桌面审计：沿用 task-14/15 边界；v2 页 JSON 经宿主全链路的行为未实测（空 region 对齐兼容性有代码级核对与 indexed_tests.rs:253 既有测试佐证）。
4. **硬编码 pin 维护成本**：绑定 sha 129405d0… 的这一版式；PDF 换版整体 fail-closed 回退 v1（安全但静默）。建议 preflight/文档标注 pin 覆盖页清单（14 页）。
5. **test_scan_api_credential 环境性失败**（§1.6）：WSL UNC/drvfs 限制，与本改动无关，需原生 Windows 环境复跑；本轮未宣称其通过。
6. CRLF/LF 与构建时序（§2.5）：提交后构建以稳定 adapter_sha256。
7. 页眉/图注/侧栏文本从平铺 unit 消失是设计取舍（region+bbox+警示保留可回溯）；下游若按这些文本检索会失去线索（task-14 已记录，本轮扩展同性质）。

## 4. GO/NO-GO 与交付边界
- **GO**：task-15 扩展修复在声明范围内独立复核通过——隔离/几何/逐 region pin/字形见证/科学不误删/严格引文不放宽全部实证；70→89（+19，回归 0）由自建管道独立复现，输出与实现者逐字节一致。可进入后续受控 live 验收与提交流程（提交时机由 lead 决定；建议先 commit 再正式构建，见 §2.5）。
- **附带条件**：controlled-live 验收目标须按 §3.1 设定（4 单元残留失败属预期，不算本层回归）；p40/p41 模型违规另线处理。
- 本报告：doc/validation/assets/B19-T03-pdf-fidelity-completion-review-20261208.md（唯一写入文件）。
- 独立证据留 /tmp/b19-pdf-completion-review/（head-worker.py、out-head/out-frozen 各 23 页、replay.py、integrity.py、witness_probe.py、focused-tests.out、run_worker.sh、diff 快照），不入库。
- 审查前后 mainline git status 一致（7 modified + 3 untracked，含实现者报告）；产品文件零改动；未 commit/push；未发模型请求；未用记忆工具。
