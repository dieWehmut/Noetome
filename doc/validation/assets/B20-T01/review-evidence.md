# B20-T01 独立对抗性证据审查（review-evidence）

- 审查者：b20-review-evidence（独立于 T01-A/B/C/D/E 作者）
- 日期：2026-12-12
- 仓库：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b20-chapter-quality`
- 审查对象：`doc/validation/assets/B20-T01/` 下 review-workbook.json/.md、signoff-status.json、review-workbook-notes.md、freeze-manifest.json、failure-attribution.json/.md、retest-freeze.json/.md、freeze-notes.md、offline-replay.md
- 性质：只读审查；未修改代码、测试、账本、旧 run、旧 DB；未 commit/push；未调用模型；只新建本文件。
- 结论：**NO-GO（T01 证据包不能按现状签收）**。数据/哈希/计数层可以复算且一致；证据叙述层存在 4 项 P1 不可复现/超范围/过期声明，必须修正后才能进入 T02。

## 0. 结论摘要

| 级别 | 数量 | 结论 |
| --- | ---: | --- |
| P0 | 0 | 未发现伪造签名、伪造人工 gold、教材长段/模型响应正文/密钥/DPAPI 泄漏，未发现计数或 SHA 造假。 |
| P1 | 4 | (1) offline-replay 的 RED/GREEN 提交锚点与实际 git 树矛盾：按提交树 RED 不可能发生在 `5e1f333`（该提交已含 ea0ad14 修复，报告未记录工作树回退），GREEN 不可能在 `ea0ad14` 运行（该提交无 replay_tests.rs）；(2) “9/9 reasoning_tokens=8192 且 content 为推理散文”与真实响应不符（5/9、1 条 8116、3 条字段缺失、1 条 content 是 175 字节截断 JSON）；(3) L1 声称 T01-D 可执行 48/48 且 R2 23/23，但 T01-D 只有 25 个失败夹具、3 个测试，23 个 accepted 对照没有夹具/测试；(4) `ea0ad14` 的“最小修复”把任意 `][` 放行，`[A1][B]` 等未声明链接可绕过契约，后续 84f2145 才收窄。 |
| P2 | 5 | 执行清单仍写“2 个误拒”；继承 report 的 A044 necessary_gap 自相矛盾；“四类编号序列连续”对 unknown item id 不成立；全量测试 895/107/4 未对当前 HEAD 重新钉住；冻结快照早于 `84f2145`，代码锚点已漂移。 |

**分层判定**：数据冻结（269/125/25/13-9-1-1-1、SHA、page/quote 指纹、DB 对账）**PASS**，可作为 T02 输入；T01 证据包（尤其 T01-D 报告与 L1 判据）**FAIL**，不能签收。

## 1. 复算总表（全部为本审查实际运行）

### 1.1 文件 SHA-256 与字节数

命令（WSL，只读）：

~~~bash
cd /home/lyinn/project/Noetome-mainline
python3 - <<'PY'
import hashlib, os
files = [
 '.artifacts/B19-T01/reference/frozen-reference.json',
 '.artifacts/B19-T01/reference-errata/errata-v1.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/candidate.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/independent-review.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/parts/part-1-review.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/parts/part-2-review.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/parts/part-3-review.json',
 '.artifacts/B19-T02/review/indexed-v6-chapter/parts/part-4-review.json',
 'doc/validation/assets/B20-T01/review-workbook.json',
 'doc/validation/assets/B20-T01/review-workbook.md',
 'doc/validation/assets/B20-T01/signoff-status.json',
]
for f in files:
    h = hashlib.sha256(open(f,'rb').read()).hexdigest()
    print(h, os.path.getsize(f), f)
PY
~~~

实测（与 package 声明逐项一致）：

| 文件 | SHA-256（实测） | 字节 |
| --- | --- | ---: |
| frozen-reference.json | `d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442` | 660,885 |
| errata-v1.json | `cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466` | 1,512 |
| candidate.json | `0252bdda69229add588f2279397f6e87a29a2a8a073d1794372454dbc48682b5` | 1,300,971 |
| report.json | `4eaeaeb09a759c2d66686653d778d09e8f959e08208d6e9d32e65c693ae25f2d` | 3,594,206 |
| independent-review.json | `3f55ce6cb2310d856b6555de8eaab736df9a3c1475ae95fd75b846f548c7e1da` | 852,540 |
| part-1-review.json | `92f7b15d42f4c1afb378926740919181972282a1b3503b1b7936e0f0974ded61` | 224,318 |
| part-2-review.json | `5fc46e62f936ff781f01ca56734fda577fb0afb1e48790e342752cda19e4f74c` | 208,264 |
| part-3-review.json | `2341564bcbd8ed310d27aa07a47a7f30007b339f206f5a1ac678b0f45c14fb0e` | 255,621 |
| part-4-review.json | `987844c046714a94b04e5076baf83717f39e2d82492edfdd8b6f92a962747105` | 102,178 |
| review-workbook.json | `1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2` | 734,597 |
| review-workbook.md | `ae4c0c1a55f411f7f8da52e1863f6a3f9df80b4127a7e4c43054b175896c4ac1` | 56,161 |
| signoff-status.json | `7a4f3301ce2570f9f0bb164c20e1b77f655a1fea53be071e6cbf380c94645eb3` | 18,370 |

PDF：`129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b` / 55,663,426 字节。页数 1227 来自 corpus.sources.page_count 与 freeze/source 声明（两处一致）；本机无 pypdf/pdfinfo/fitz，未独立解析 PDF 页树，故页数按 DB 声明核对。

结论：参考/errata/候选/报告/合并评审/4 份评审/工作簿/指南/signoff 的 SHA 与字节数**全部一致**；与 `pins.json` 中 reference/errata/candidate/part-1..4 的原记录也一致。

### 1.2 compile.sqlite 对账

命令：

~~~bash
python3 - <<'PY'
import sqlite3
DB='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project/.noetome-compile/compile.sqlite'
RUN='210dde0b-2f51-4012-8ed5-d2ed64325b9b'
c=sqlite3.connect('file:'+DB+'?mode=ro',uri=True)
q=lambda s,*a: c.execute(s,a).fetchall()
print(q('select status,stage,ir_revision from runs where run_id=?', RUN))
print(q('select state,count(*) from attempts where run_id=? group by state', RUN))
print(q('select status,count(*) from units where run_id=? group by status', RUN))
print(q('select count(*) from batches where run_id=?', RUN))
print(q('select count(*) from atoms where run_id=?', RUN))
print(q('select count(*) from evidence where run_id=?', RUN))
print(q('select count(*) from concepts where run_id=?', RUN))
print(q('select count(*) from issues where run_id=?', RUN))
print(q("select code,count(*) from issues where run_id=? and scope like 'unit:%' group by code", RUN))
PY
~~~

实测：

~~~text
run: needs_review / finished / IR 100
attempts: 125 = accepted 100 + failed 25
units: 125 = confirmed 100 + failed 25
batches: 100
atoms: 413, evidence: 678, concepts: 413, issues: 124
unit issues: EXTRACT_TIMEOUT 13, EXTRACT_API_INCOMPLETE 9,
             COMPILE_NO_ATOMS 1, COMPILE_EVIDENCE 1, EXTRACT_KNOWLEDGE 1
~~~

结论：125 / 100+25 / 413 / 678 / 124 / 13-9-1-1-1 **全部与包声明一致**。

### 1.3 工作簿 269 条

实际运行（canonical JSON 排除 `human_review` 与 `item_sha256` 后逐条复算）：

~~~text
by kind: atom 173, visual 40, formula 36, unknown 20 = 269
atom classification: critical 146, necessary 27
visual classification: required 39, optional 1
formula classification: required 36
unknown classification: 20 个语义类别
human_review: pending 269, reviewer 空 269, decision null 269, signed 0
item_sha256: 269/269 一致
supports: 252 条（249 个条目），page_sha256 / page_text_sha256 / quote_sha256 /
          physical_page / source_id / utf8 span 全部 252/252 一致；23 个不同页
注：workbook 的 page_sha256 是 B19-T01 reference page store（source_id 5ca9a176）
    的 page JSON 哈希，与 freeze/compile 的 page JSON 哈希（source_id 6dfaecc2）
    不同是 envelope 差异；23 页的 page_text_sha256 与 corpus 逐页相同（实测 23/23），
    quote_sha256 也一致，故文本与锚点没有差异。
candidate_ids: 254 个不同 ID，全部存在于 candidate.json
A162: claim = 原主张；effective_claim = 勘误后主张；二者不同且均保留
~~~

ID 唯一性：269 个 item id 唯一，269 个 workbook_ref 唯一；atom A001–A173、visual V01–V40、formula F01–F36、unknown workbook_ref U01–U20 连续。**注意**：unknown 的 item id 实际是 `U-V01..U-V12 / U-T01..U-T03 / U-TEXT01 / U-SRC01/02 / U-HIST01 / U-SCI01`，不是 `U01..U20`；见 P2-3。

### 1.4 冻结清单与 attempt 文件

实际运行：

~~~text
paths sha: compile.sqlite 369671a0… / corpus.sqlite fd2bd980… / project.sqlite 96171cca… 全部 MATCH
PDF: sha 129405d0… MATCH, bytes 55,663,426 MATCH, pages 1227
page_fingerprints: manifest 23 == compile 23 == corpus 23；34–56 全覆盖
attempt_index: 125；DB request_id 集合完全相等；unit/page/ordinal/state/
               request_sha256/response_sha256/receipt_sha256 零不符
attempt dirs: 125/125 均含 request-body.json + response.bin + receipt.json；
              三个文件的实测 SHA 与清单/DB 零不符；response_bytes 零不符
failed_units: 25 个唯一 unit，attempt_count 全为 1；每个 unit 的 issues.code
              与 failure_code 零不符；失败码 13/9/1/1/1
artifact sha: reference/errata/candidate/report/merged_review/part-1..4 全部 MATCH
review_parts entries: 58/58/57/0 expected, 138/138/137/0 candidates,
                      0/0/0/96 inventory
~~~

结论：冻结清单**可复算、无漂移**。

### 1.5 失败归因 125 attempts + 125 units

实际运行：

~~~text
attribution attempts: 125；与 DB 的 request_id/unit_id/page/ordinal/state/
  response_sha256/receipt_sha256 零不符
attribution units: 125；atoms/evidence/concepts 计数与 DB 零不符
25 条 failure 的 issues.code 与 failure_code 零不符
layer totals: network 13, model-output 9, pipeline-validator 1, model-semantics 2
root totals: network_timeout 13, model_reasoning_truncation 9,
  validator_plain_text 1, model_evidence_span_violation 1, empty_candidate 1
api_incomplete_matrix: 9 行；与 response.bin 实测零不符
  finish_reason=length 9/9
  completion_tokens=8192 9/9
  reasoning_tokens: 8192 5/9, 8116 1/9, 字段缺失 3/9
  usage_has_completion_tokens_details: true 6/9, false 3/9
  content_is_json: false 9/9
  content==reasoning_content: true 8/9, false 1/9（p45）
S4 COMPILE_EVIDENCE = model_evidence_span_violation / contract_preserved
S5 EXTRACT_KNOWLEDGE = validator_plain_text / fixed（唯一 RED→GREEN）
~~~

结论：归因与 DB、issues、response 文件**一致**；7 类 root/layer 的合计也一致。

三条非网络/非截断失败也直接解析了保存响应，断言不是只复述作者文字：

~~~text
S3 COMPILE_NO_ATOMS: response 1,199 字节，finish=stop，content JSON atoms=[]（0 个）
S4 COMPILE_EVIDENCE: response 2,940 字节，finish=stop，1 个 atom，evidence={first:1,last:2}
S5 EXTRACT_KNOWLEDGE: response 21,282 字节，finish=stop，4 个 atom；
   atom[3] content = "水的解离平衡常数 K 定义为 K = [H+][OH−]/[H2O]。"
   即 ] 后紧跟 [，与 plain_text 误拒断言一致
~~~

### 1.6 复测冻结 48 样本

实际运行：

~~~text
sample.failed 25 + sample.controls 23 = 48
failed strata: S1 13, S2 9, S3 1, S4 1, S5 1
controls: S6 23
failed pages 16 + controls pages 23；并集 23；交集 0
control-only pages = 35,36,38,42,48,52,55（7 页，与声明一致）
每个 control 都是该页 ordinal 最小的 confirmed unit：23/23 一致
48 个 unit/request 均存在于 DB；page/ordinal/state/request_id 零不符
48 个 response_sha256/response_bytes 与文件零不符
controls 的 observed_atoms/evidence/concepts 与 DB 零不符
failed 的 observed_atoms/evidence/concepts 全为 0
budget: L1 0 model/0 token/0 network/45min/200MB；L2 <=48 attempts/1 per unit/8192/60min
stop_rule: 存在
excluded: 77 + 85 + 1194 + 96，理由完整
~~~

结论：48 样本、23 页覆盖、7 页仅对照、min-ordinal 规则**全部可复算**。

### 1.7 签署状态与交叉哈希

实际运行：

~~~text
signoff workbook.sha256 1072d24b… == 实际 review-workbook.json
signoff guide.sha256   ae4c0c1a… == 实际 review-workbook.md
counts: total 269 / pending 269 / signed 0 / undecided 269
pending_item_refs 269 唯一，集合 == workbook_ref 集合
pending_frozen_ids 269 唯一，集合 == item id 集合
signed_item_refs = [], signed_frozen_ids = []
defect_tag 实际计数 == signoff.counts.by_defect_tag（9 类全部一致）
review-workbook.md 行数：atom 173 / visual 40 / formula 36 / unknown 20
~~~

结论：**269 待签 / 0 已签 / reviewer 空 / 无伪造签名**成立。

### 1.8 抽查 5 failed + 5 accepted control 对 DB

从 `retest-freeze.json` 的 48 样本中取前 5 个 failed 与前 5 个 control，逐条回 `compile.sqlite`：

| 类型 | unit_id | page | ord | request_id | DB state | issues.code / 观测 | bytes |
| --- | --- | ---: | ---: | --- | --- | --- | ---: |
| failed S1 | `5ce8c759-2dbb-498b-8620-7775a1a09bef` | 34 | 0 | `290f5acd-87de-450d-9653-73d4eb030600` | failed | EXTRACT_TIMEOUT | 0 |
| failed S2 | `470e9b08-48cc-4ca1-bcd1-902a618fb1c5` | 37 | 3 | `fa89766d-49ab-4b91-89f3-697bdc0536b9` | failed | EXTRACT_API_INCOMPLETE | 68822 |
| failed S1 | `98c6df04-c0f5-4d7d-8c2f-975d28fb8295` | 39 | 1 | `69e47a60-1caf-4080-b9e1-5c8a5db06ff2` | failed | EXTRACT_TIMEOUT | 0 |
| failed S1 | `416607b0-29a5-4081-96bc-278b33c18e1f` | 40 | 0 | `083c333c-accd-4d3d-8ea7-697bfb1c1b4b` | failed | EXTRACT_TIMEOUT | 0 |
| failed S2 | `d4e8fd4f-4e8a-4f9c-a52e-0f34a840d8d3` | 40 | 1 | `c49fd2b0-22bb-4256-8973-a4ff9e4953e2` | failed | EXTRACT_API_INCOMPLETE | 71755 |
| control S6 | `1efaa8c7-ab3d-4e5c-bd1e-df51b1f10cb2` | 34 | 1 | `f9d494ec-09f9-4b25-81a4-4ca37ee47954` | accepted | atoms/evidence/concepts = 6/10/6 | 29778 |
| control S6 | `b9d1dbff-d9d9-466e-a0f3-0d849cf9f7bc` | 35 | 0 | `65341bdb-f548-4650-9d4c-b98199b2e955` | accepted | 6/8/6 | — |
| control S6 | `05d24f20-b847-4688-9e1b-3173e7f1bbf5` | 36 | 0 | `4c415b36-642c-41c5-b683-bb7d883a98ff` | accepted | 3/3/3 | — |
| control S6 | `2b0efb83-037b-4b37-a0bd-0312afdaf6da` | 37 | 0 | `81dcea6c-732b-4cc0-af1d-88ab7a695d52` | accepted | 2/2/2 | — |
| control S6 | `dfc193c6-07b6-40f2-aaa1-e4106000fe79` | 38 | 0 | `7fa523a8-b864-4ade-bbce-d12300d4f357` | accepted | 5/5/5 | — |

结论：5 failed 的 state/issue code/bytes 与 DB 一致；5 control 的 state 与 atom/evidence/concept 计数与 DB 一致。全量 48 样本已在上节逐条核对（0 不符），本表只是可读抽查。

### 1.9 retest-freeze thresholds 全文（实际读取）

L1（R1–R8，目标为 T01-D 离线重放）：

- **R1**：以保存的 `request-body.json` 固定 transport；重建时 `request_id` 与 `messages[1].source_lines` 逐字节相等，信封字段除 system 指令（记录 `prompt_sha256` 漂移，不计失败）与 model 别名大小写外相等；**不要求整包 `request_sha256` 相等**；目标 48/48。
- **R2**：23 个 S6 对照 `decode` 后 atoms/concepts/evidence 数量与 ID 集合等于持久化候选的对应子集；目标 23/23。
- **R3**：13 个 S1 注入 `status=null, complete=false, response_bytes=0` → `EXTRACT_TIMEOUT`；目标 13/13。
- **R4**：9 个 S2 注入持久化 response → `EXTRACT_API_INCOMPLETE`（修复前后同）；目标 9/9。
- **R5**：1 个 S3 `atoms==[]` → `COMPILE_NO_ATOMS`；目标 1/1。
- **R6**：S4 修复前后均 `COMPILE_EVIDENCE`：模型选全部编号违反请求契约，规则保留、契约保持（不得要求转 confirmed）；目标 1/1 保持失败。
- **R7**：S5 修复前 `EXTRACT_KNOWLEDGE`（RED），修复后 commit 成功、unit=`confirmed`（GREEN），本卡唯一 RED→GREEN；目标 1/1。
- **R8**：重放不改旧 run：`210dde0b` 的 attempts=125/units=125/issues=124/atoms=413 及各表 sha256 不变；目标 0 漂移。

L2（G1–G4，T02 真实模型后执行）：

- **G1**：样本内每条候选原子的主张都有该 unit 跨度内的逐字证据支持；目标 100%。
- **G2**：无证据或超出跨度的主张；目标 0 条。
- **G3**：条件/单位/符号/细节四类保真按 report.metrics 同口径复评，不低于历史分子率（claim 379/413、conditions 382/413、units 397/413、symbols 400/413、details 332/413）；目标逐项 ≥ 历史。
- **G4**：人工盲审“支持/部分/不支持”三分类逐条留痕，未签则 pending；目标 48/48 有签署栏。

另：necessary 零容忍门为 27 条中未解决 0 条（历史 13/27、14 条未解决）；证据/定位/笔记零缺失门只对本次复测新增候选计，不回填 310/411/407。

**判读**：thresholds 全文与 md 的 R1–R8/G1–G4 一致；但 R2 的 23/23 没有夹具/测试（P1-3），R1 的 48/48 实际只覆盖 25 个失败 unit。

## 2. 发现（P0/P1/P2）

### P0（0 项）

未发现：伪造具名签名、伪造人工 gold、把 AI 指标写成人工指标、教材长段/模型响应正文/密钥/DPAPI 内容入仓、计数或 SHA 造假。详见 §3。

### P1-1：RED/GREEN 的提交锚点与实际 git 树矛盾，不可按报告复现

**位置**：`offline-replay.md:19-20`（RED 写在 `5e1f333`）、`offline-replay.md:43-49`（GREEN 写在 `ea0ad14`）。

**实测 git 事实**：

~~~text
$ git rev-list --parents -n 1 5e1f333
5e1f333... ea0ad14...
$ git rev-list --parents -n 1 ea0ad14
ea0ad14... ffed031...
$ git cat-file -e ea0ad14:crates/noetome-cli/src/production_compile/replay_tests.rs
fatal: Not a valid object name ...  → 文件不存在
$ git show ea0ad14:crates/noetome-cli/src/production_compile/mod.rs | grep replay_tests
→ 无输出（未注册测试模块）
$ git show 5e1f333:crates/noetome-cli/src/domain.rs | sed -n '126p'
.any(|(offset, _)| value[offset + 1..].trim_start().starts_with(['(', ':']))
~~~

`5e1f333` 是 `ea0ad14` 的子提交，树里**已经包含 ea0ad14 的 plain_text 修复**；因此报告 §2 在 `5e1f333` 上得到 S5=`EXTRACT_KNOWLEDGE` 的 RED 行与自己的提交树矛盾。反过来，`ea0ad14` 没有 `replay_tests.rs`，也没有 mod 注册，报告 §4 “在 ea0ad14 上重新运行 replay tests”在提交树上不可执行。真实可复现的组合只能是：`5e1f333`（含测试+修复）GREEN；或 `5e1f333` 工作树把 `domain.rs` 临时回退到 `ffed031` 才能得到 RED。报告未记录这个回退步骤。

**修复建议**：在 offline-replay.md 增加“实际执行的 tree 状态”字段；RED 改为 `ffed031 + replay_tests.rs`（或明确写 `5e1f333` + 临时回退 domain.rs），GREEN 改为 `5e1f333`（或 `ea0ad14 + 测试文件`），并附 `git status`/`git diff` 证据。不要再用不可复现的提交锚点。

### P1-2：`offline-replay.md:24` 的 9/9 reasoning 与 content 描述不真实

**位置**：`offline-replay.md:24`：

> “9 个响应均 completion_tokens=8192、reasoning_tokens=8192、content 为推理散文”

**实测**（从 9 个 response.bin 直接解析，与 `failure-attribution.json` 的 matrix 逐项一致）：

~~~text
finish_reason=length: 9/9
completion_tokens=8192: 9/9
reasoning_tokens: 8192 5/9, 8116 1/9, 字段缺失 3/9
content_is_json: false 9/9
content==reasoning_content: 8/9（p45 为 false）
p45 content: 175 字节，开头 '{"request_id":"32ad1b2b-...","atoms":[{"concept":"环境熵变公式"...'
~~~

因此“9 个响应均 reasoning_tokens=8192”是**错误**；“content 为推理散文”也不成立（p45 是 175 字节的截断 JSON，不是散文）。同包的 `failure-attribution.md:64-88` 和 `freeze-notes.md:180-183` 已经写出 5/9、8116、3 条缺失，说明是 offline-replay.md 未同步。

**修复建议**：把 `offline-replay.md:24` 改为与 failure-attribution 相同的 5/9 + 1×8116 + 3×字段缺失，并把稳定判据写成 `finish_reason=length + completion_tokens=8192 + content 不能解析为 JSON`；不要用 reasoning_tokens 作判据。

### P1-3：L1 “48/48、R2 23/23、T01-D 可执行”超出实际重放范围

**位置**：`retest-freeze.md:116-126`（“T01-D 可执行”，R1 目标 48/48，R2 目标 23/23）；`retest-freeze.json` 的 `thresholds.L1_offline_replay_green` 同文。

**实测**：

~~~text
fixtures 目录: 25 个 unit 目录（每个含 case.json/unit.json/page.json/
  request-body.json/response.bin/receipt.json）
replay_tests.rs 的 #[test]: 3 个
  b20_t01_replay_saved_failure_taxonomy
  b20_t01_replay_plain_text_false_reject_is_green
  b20_t01_replay_whole_unit_model_violation_stays_red
offline-replay.md:43-49 只报告上述 3 个测试与 25 个失败 unit；
没有 23 个 accepted 对照的 case.json，也没有 R2 的 decode 对照测试
retest-freeze.json 的 measured_by_t01d.result 也只写
  “13+9+1=23 条保持失败；S4 仍 COMPILE_EVIDENCE；S5 变 ACCEPTED”
~~~

因此：R2（23/23）**没有实现、没有夹具、没有运行**；R1 的 48/48 也只覆盖 25 个失败 unit，未覆盖 23 个 accepted 对照。文件中写的是“目标”不是“已通过”，所以不是伪造 pass；但标题“T01-D 可执行”和 48/48、23/23 的并列会让读者误以为 L1 已覆盖 48。按“未实际复算不算 GO”的口径，这是 P1 超范围声明。

**修复建议**：二选一：
1. 生成 23 个 control 夹具，新增 `b20_t01_replay_accepted_controls`，对 23 个对照逐条比较 atoms/concepts/evidence 的 ID 集合，再把 R2 标为实测 23/23；
2. 在 L1 明确写“T01-D 覆盖 25 个失败 unit（R1 25/25、R3–R7），R2 与 23 个对照未运行”，并把“48/48 全绿”改为 T02 的前置条件而非 T01 结论。

### P1-4：`ea0ad14` 的“最小修复”放宽了所有 `][`，不是契约最小修复

**位置**：`offline-replay.md:35-39`（“仅保留 `](` 与 `]:` 的拒绝，允许 `][`”，称“最小修复”）。

**静态代码事实**：`ea0ad14` 的条件是

~~~rust
.any(|(offset, _)| value[offset + 1..].trim_start().starts_with(['(', ':']))
~~~

即任何 `][` 都直接放行；`[A1][B]`、`[x][y]`、`[幽灵][target]` 等未声明引用链接也会被当成 plain text。这违反了 `plain_text` 的“禁止未声明链接”契约，不是“最小”修复，而是把 `][` 整类豁免。后续提交 `84f2145`（2026-12-12 12:22:46）增加了 `concentration_bracket()/chemical_group()` 才把豁免收窄到化学物种；当前 HEAD 已是 `84f2145`。

**说明**：该问题属于代码契约层，另一个审查文件 `review-code.md` 已将其列为 P0；本报告独立从 `ea0ad14` 的源码确认了“任意 `][` 放行”这一事实。就证据包而言，`offline-replay.md` 把一个可绕过的放宽称为“最小修复”，且没有记录 84f2145 的后续收窄，属于 P1 证据过期/夸大。

**修复建议**：把修复描述改为“允许 `][` 仅当两侧都是化学物种记号”，引用 84f2145 的 `concentration_bracket()`；在 §3/§4 加一行“`ea0ad14` 的初版放宽可被 `[A1][B]` 绕过，84f2145 已收窄”，并补一个 `plain_text` 反例测试（`[A1][B]` 必须拒绝）。

### P2-1：执行清单仍写“2 个误拒”，与包内“唯一误拒”冲突

`doc/execution/B20_EXECUTION_CHECKLIST_20261212.md:36` 仍写“先 RED 后最小修复两个校验器误拒”“2 个误拒 RED→GREEN”。包内 `offline-replay.md:26-39`、`freeze-notes.md:185-191`、`failure-attribution.json` 的 `replay_resolution.correction_vs_static_hypothesis` 都明确：`COMPILE_EVIDENCE` 是模型违反“多编号不能全选”契约，不是误拒；唯一真实误拒是 `EXTRACT_KNOWLEDGE/plain_text`。**任务要求的“是否夸大 2 个误拒”**：证据包本身没有夸大（已改为 1 个）；但上游执行清单仍夸大，需同步，否则 T02 计划会带着错误前提。

### P2-2：继承 report 的 A044 自相矛盾，14 条“未解决”基线不严谨

`freeze-notes.md:197-198`、`retest-freeze.md:139-140` 与 signoff 的 `necessary_gap=14` 都继承 B19 report 的 13/27、14 条未解决。实际 `report.json` 的 `necessary_gaps` 含 A044：

~~~text
A044 checks: claim/conditions/units/symbols/details/support/localization/note_presence 全 pass
A044 expected_results.covered: false
necessary_recall: 13/27
~~~

即 report 自己把“全 pass”的 A044 同时列为 necessary_gap 且 covered=false。无论最终哪个字段对，B20-T01 不应把“14 条未解决”当作不可质疑的基线；它仍是非零、门仍不通过，但计数需要和 report 作者对账。**修复建议**：在 freeze-notes/retest-freeze 加一行“继承 report 的 14 条；其中 A044 的 checks 全 pass/covered=false 矛盾，待 B19 report 澄清；本卡不改历史 report”。

### P2-3：“四类编号序列连续”对 unknown item id 不成立

`review-workbook-notes.md:713` 写“269 个冻结 ID、269 个 workbook_ref 均唯一；四类编号序列连续”。实际 unknown 的 item id 是 `U-V01..U-V12 / U-T01..U-T03 / U-TEXT01 / U-SRC01/02 / U-HIST01 / U-SCI01`，不是 `U01..U20`；连续的是 `workbook_ref`。唯一性没问题，但“ID 连续”表述不准确。**修复建议**：改为“workbook_ref 四类连续；item id 唯一但 unknown 采用语义前缀”。

### P2-4：全量测试 895/107/4 未对当前 HEAD 重新钉住

`offline-replay.md:56` 写 `cargo test -p noetome-cli --lib` = 895 passed / 107 failed / 4 ignored。该报告只覆盖 `5e1f333` 时点；当前 HEAD 已是 `84f2145`（12:22:46），工作树还有未提交的 domain/provider/replay_tests 改动。另 `review-code.md`（审查期间出现的另一审查文件）报告当前全量 lib 为 896/106。**本审查没有复跑全量测试**，不能确认任一数字；但可以确认：报告自身明确写“没有把 107 项逐个证明为环境原因，故只记录为未通过，不当作绿”，这一点是诚实的。**修复建议**：在报告里注明测试时点/提交；若 T01 证据要签收，重跑并记录当前 HEAD 的精确计数，或只写“未通过，未逐项归因”，不要给会过期的数字。

### P2-5：冻结快照早于 84f2145，代码锚点已漂移

所有 package 文件生成于 12:02–12:16；`84f2145` 生成于 12:22:46；当前 HEAD 为 `84f2145`，且工作树有 9 项改动。B1–B3 的观察哈希与当前文件仍一致（因为工作簿/指南/signoff 未再改），所以**不是**“冻结哈希过期”；过期的是报告中的代码提交锚点与“当前构建”叙述。**修复建议**：在 freeze-notes/offline-replay 增加“代码快照：84f2145（或实际 tree）+ 后续改动列表”，否则 T02 读者会把 5e1f333/ea0ad14 当成 current。

## 3. 安全 / 版权 / 边界

实际运行（只读）：

~~~bash
python3 - <<'PY'
import json,re,sqlite3,glob
D='doc/validation/assets/B20-T01'
blob=''.join(open(f,encoding='utf-8',errors='replace').read()
              for f in glob.glob(D+'/*') if f.endswith(('.json','.md')))
P='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project/.noetome-corpus/corpus.sqlite'
c=sqlite3.connect('file:'+P+'?mode=ro',uri=True)
tested=hits=0
for pn,pj in c.execute('select page_number,page_json from pages where page_number between 34 and 56'):
    t=json.loads(pj).get('text') or ''
    for i in range(0,max(0,len(t)-60),60):
        w=t[i:i+60]
        if len(re.sub(r'\s','',w))<40: continue
        tested+=1
        if w in blob: hits+=1
print('windows',tested,'hits',hits)
PY
~~~

实测：

~~~text
textbook windows: 1223, hits: 0
最长 workbook 字符串: 146 字符；>200 字符字符串: 0；含换行: 0；JSON 片段: 0
B20 assets 中 sk-* 真密钥: 0；Bearer: 0；DPAPI: 0；-----BEGIN: 0；api_key=...: 0
模型响应特征串（'We need answer JSON only' 等）: 0
~~~

边界判定：

- **教材长段**：23 页文本 60 字符窗口 1223 个，0 命中；工作簿只保留中文摘要/哈希/页码，不搬运原文。**通过**。
- **模型响应正文**：B20 assets 无响应正文；25 个 response.bin 只在仓库外 `/mnt/d/Noetome/.artifacts/.../attempts/`，fixtures 在 `/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures`（25 个 unit 目录，仓库外）。**通过**。
- **密钥/DPAPI**：B20 assets 0 命中。仓库其他历史文档有 “DPAPI/sk-” 字样（旧任务记录），不是 B20-T01 引入；本次审查不把它们算作 T01 泄漏。**通过（就 T01 资产）**。
- **人工 gold / 章节合格 / 科学通过**：workbook `human_review=pending`、reviewer 空、signed 0；signoff 269 pending/0 signed；reference/errata annotator=`ai`、human_review=`pending`；report 的 `gate_passed/metric_gate_passed/scientific_pass_claim/human_gold_claim/formal_200_atom_benchmark_claim` 全为 `false`。**未发现虚假人工声明**。
- **AI 指标当人工**：report reviewer 是 `kind=ai` 的团队 id，human_review=pending；workbook 明确 `annotator=ai`。**通过**。
- 审查期间出现 `review-code.md`（12:27，另一审查者），不在本报告目标清单；已扫描，无教材/响应/密钥内容。本报告不依赖其结论。

## 4. 交叉一致性

| 检查 | 结果 |
| --- | --- |
| workbook 269 vs freeze/retest | 269 = 173+40+36+20；freeze reference entries 173/40/36/20；retest universe 125 units / 23 pages；一致 |
| 146 critical / 27 necessary | frozen-reference priority 实测 146/27；workbook 146/27；一致 |
| 39 required visuals / 36 required formulas | reference `required_for_scope` 39/36；workbook 39/36；一致 |
| 125 attempts vs 125 units | DB 125/125；freeze 125/125；attribution 125/125；retest 48 从 125 抽；一致 |
| 25 failed vs 125 units | 25 个 failed unit 全在 issues scope=unit:*；全部各 1 attempt；一致 |
| 48 samples vs 125 units | 25 失败全量 + 23 对照；交集 0；23 页全覆盖；一致 |
| signoff hash vs 实际 | workbook 1072d24b… / guide ae4c0c1a… 均一致 |
| freeze observed hashes | B1 734,597/1072…、B2 56,161/ae4c…、B3 18,370/7a4f… 均与当前文件一致；B4/B5 仍“待生成”，不存在 |
| report counts | expected 173 / candidate 413 / inventory 96 / necessary_gaps 14；headline 88/173、315/413；与 freeze 的 report 条目一致 |
| 4 份评审 | part-1..4 SHA 与 pins/ freeze 一致；entries 58/58/57/0 |
| freeze 的 observed hashes 是否过期 | B1–B3 未过期；代码提交锚点过期（见 P2-5） |

## 5. 未验证 / 审查边界

1. 未重跑 `cargo test`（包括 3 个 replay 测试与全量 lib）；本报告对 RED/GREEN 的判断基于 git 树与源码静态核对，以及包内已保存的 response.bin 复算。要确认 GREEN，应在干净的 `5e1f333` 检出上运行；要确认 RED，应在 `5e1f333` 上回退 `domain.rs` 到 `ffed031` 后运行。PDF 页数 1227 未由 PDF 解析器独立复算（本机无 pypdf/pdfinfo/fitz），只与 corpus 的 page_count 和 freeze 声明核对。
2. 未重跑 895/107/4；该数字不作本报告结论。
3. 未逐页查看 23 页 PNG/图像，也未验证视觉/公式的语义正确性；本报告只验证哈希、锚点、计数与文字声明。
4. 未生成 B4/B5 盲审材料；文件自身写“待生成”，本报告不把缺失当失败。
5. 未修改任何旧 run/DB/账本；所有 SQL 以 `mode=ro` 打开。
6. 审查期间 HEAD 从 package 的 `5e1f333` 漂移到 `84f2145`，工作树有未提交改动；本报告的目标文件哈希以审查时点磁盘内容为准，代码锚点以 package 声明为准并注明漂移。

## 6. 附：实际命令输出摘录

~~~text
$ git log --oneline -6
84f2145 fix(domain): restrict adjacent-bracket exemption to chemical species
5e1f333 test(b20): replay saved v6 failures through real prepare and decode
ea0ad14 fix(domain): keep adjacent concentration brackets as plain text
ffed031 docs(b20): start three-card chapter quality batch
...
$ git show -s --format='%h %ci %s' 5e1f333 ea0ad14 84f2145
5e1f333 2026-12-12 12:02:10 +0800 test(b20): ...
ea0ad14 2026-12-12 12:02:10 +0800 fix(domain): ...
84f2145 2026-12-12 12:22:46 +0800 fix(domain): restrict ...
$ git cat-file -e ea0ad14:crates/noetome-cli/src/production_compile/replay_tests.rs
fatal: Not a valid object name ... (MISSING)
$ git show ea0ad14:crates/noetome-cli/src/production_compile/mod.rs | grep replay_tests
(no output)
$ grep -c '#\[test\]' crates/noetome-cli/src/production_compile/replay_tests.rs
3
$ find /mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures -maxdepth 1 -mindepth 1 -type d | wc -l
25
~~~

~~~text
$ python3 - <<'PY'   # 9 个 API_INCOMPLETE 响应的实测分布
...
finish_reason=length 9/9
completion_tokens=8192 9/9
reasoning_tokens 8192 5/9, 8116 1/9, missing 3/9
content_is_json false 9/9
content==reasoning_content true 8/9
p45 content len 175, reasoning len 27578
PY
~~~

**最终建议**：数据冻结可以保留并作为 T02 输入；但 T01 证据包在修正 P1-1/P1-2/P1-3/P1-4 之前**不要签收**。最低修复顺序：先补 23 个 control 夹具/R2 测试或把 L1 降级为“25 个失败 unit 的离线回归”，再修 offline-replay 的 commit/reasoning 叙述，最后同步 execution checklist 的“2 个误拒”和 freeze-notes 的 84f2145 锚点。
