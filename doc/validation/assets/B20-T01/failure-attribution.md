# B20-T01 失败归因（T01-C）

日期：2026-12-12。性质：**只读归因报告**。数据源是冻结 run 的 `compile.sqlite` 与仓库外 attempt 目录（`request-body.json` / `response.bin` / `receipt.json`）。
本文件只写 ID、页号、字节数、哈希、失败码与判据：**不含教材原文、不含模型响应正文、不含数据库副本**。机读版是同目录的 `failure-attribution.json`（125 条 attempt + 125 条 unit）。

## 1. 结论

v6 run `210dde0b-2f51-4012-8ed5-d2ed64325b9b`：125 attempts = 100 accepted + 25 failed。25 个失败全部能按 `issues` 表 `scope=unit:*` 归到 5 类，每类落到一个可复算断言：

| 失败码 | 数量 | 根因 | 责任层 | 卡内处置 |
| --- | ---: | --- | --- | --- |
| `EXTRACT_TIMEOUT` | 13 | `network_timeout` | network | 冻结复现判据，不改网络策略 |
| `EXTRACT_API_INCOMPLETE` | 9 | `model_reasoning_truncation` | model-output | 冻结复现判据，不改模型参数 |
| `COMPILE_NO_ATOMS` | 1 | `empty_candidate` | model-semantics | 视为合法结果，保留未解决范围 |
| `COMPILE_EVIDENCE` | 1 | `model_evidence_span_violation` | model-semantics | 契约保持：模型违反「多编号不能全选」，不修 |
| `EXTRACT_KNOWLEDGE` | 1 | `validator_plain_text` | pipeline-validator | T01-D 先 RED 后最小修复（本卡唯一 RED→GREEN） |

**25 failed 不是 25 个独立质量单元。** 它们是 13 个零字节超时、9 个被 8192 token 输出上限截断的响应、1 个合法空候选、1 个模型违反「多编号不能全选」契约的候选、1 个被明文规则误拒的候选；彼此不独立（p40 一页就占 3 个，p43/p47/p49/p50/p51/p54/p56 各 2 个），也不能与 173 参考原子、413 候选原子放进同一分母相加。

## 2. 口径与分母（先定分母，再看比例）

| 单位 | 计数 | 说明 |
| --- | ---: | --- |
| attempt（全库） | 210 | `compile.sqlite` 9 个 run 的 attempts 合计 |
| attempt（本 run） | 125 | = 100 accepted + 25 failed；`attempt_no` 全为 1 |
| unit（本 run） | 125 | = 100 `confirmed` + 25 `failed`；本 run 内 attempt 与 unit 一一对应 |
| page | 23 | 物理页 34–56；16 页出现失败，23 页都有 accepted |
| candidate atom | 413 | 全部来自 100 个 accepted unit；失败 unit 不产出原子 |
| reference atom | 173 | B19-T01 的 AI 冻结参考（146 关键 + 27 必要），独立于本 run |

不可相加的三条硬规则：

1. `125 = 100 + 25` 只对 **attempt** 成立；`413` 是 **atom** 计数，不能与 100/25 相加减。
2. 25 个失败落在 16 页上，**page 与 unit 不是同一分母**（第 40 页有 3 个失败 unit）。
3. 173 参考与 413 候选是两条产线（AI 参考 vs v6 运行）；参考召回 88/173 与失败数 25 之间没有可加关系。

## 3. 逐类证据

每条失败 unit 的 `request-body.json` / `response.bin` / `receipt.json` 绝对路径见 `failure-attribution.json` 的 `units[].evidence_paths`（25 条，accepted 为 `null`）；本文不复制这些文件内容。

### 3.1 `EXTRACT_TIMEOUT` ×13 —— 传输层零字节

判据（13/13 全中）：`response_bytes == 0` 且 `receipt.complete == false` 且 `receipt.status == null` 且 `receipt.failure_code == 'EXTRACT_TIMEOUT'`。

0 字节响应的 SHA-256 必然等于空串哈希 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`（13/13 实测相同）。

| page | ord | unit_id | request_id | bytes |
| ---: | ---: | --- | --- | ---: |
| 34 | 0 | `5ce8c759-2dbb-498b-8620-7775a1a09bef` | `290f5acd-87de-450d-9653-73d4eb030600` | 0 |
| 39 | 1 | `98c6df04-c0f5-4d7d-8c2f-975d28fb8295` | `69e47a60-1caf-4080-b9e1-5c8a5db06ff2` | 0 |
| 40 | 0 | `416607b0-29a5-4081-96bc-278b33c18e1f` | `083c333c-accd-4d3d-8ea7-697bfb1c1b4b` | 0 |
| 41 | 1 | `55ba6fb3-73a4-4cce-bde1-d36c0ec0b054` | `b2429280-6f53-4550-9277-1a0bab92ddee` | 0 |
| 43 | 3 | `1d57fa9e-1015-454e-b5db-87a29e898dd2` | `cc665d88-46c5-45bd-a8e1-1d617e16598a` | 0 |
| 44 | 4 | `cbd26f43-72fe-439d-88a4-a3e924d52b93` | `75841c82-ac75-4a0c-8db7-9f2c010e2697` | 0 |
| 47 | 4 | `aceba0fb-1c6d-4489-9574-21cb17703ef9` | `a8a7c471-738a-4265-ad4d-07e4358063b4` | 0 |
| 50 | 3 | `b1517d31-5730-4c8c-bb47-0b62c5c2ec5c` | `6f27653f-e40d-408a-ad2e-c9f800895a0a` | 0 |
| 51 | 3 | `f5b56c08-763a-4cb9-bc8e-f261ffdb8bb7` | `6b2107c6-598b-439e-bb01-d4d245c8694e` | 0 |
| 51 | 4 | `23cd27b8-2624-4ae8-93a5-ba7f03f8c2f7` | `067689e7-dfa5-4942-b738-ffa16bbfe6a2` | 0 |
| 53 | 3 | `0e6a0a32-d920-4a77-868e-e10638b0afc3` | `ffa01e30-a553-411d-a32e-a10c80a55a4f` | 0 |
| 54 | 2 | `ca4bda76-ffac-4685-bcee-c70657e89089` | `d04d085f-f989-4b10-8c09-68903f325bda` | 0 |
| 54 | 3 | `db1be974-8848-4ee1-b219-5eadb0ef11e0` | `13465ac7-91f5-4c83-a2ab-c38c784a091a` | 0 |

### 3.2 `EXTRACT_API_INCOMPLETE` ×9 —— 推理在 8192 处被截断

判据（三条同时成立）：`finish_reason == 'length'`、`completion_tokens == 8192`（等于 run 配置 `max_output_tokens`）、`content` 不能解析为 JSON。

| page | ord | unit_id | finish_reason | completion | reasoning | usage 有 completion_tokens_details | content_is_json | content==reasoning_content | id 长度 | bytes |
| ---: | ---: | --- | --- | ---: | --- | --- | --- | --- | ---: | ---: |
| 37 | 3 | `470e9b08-48cc-4ca1-bcd1-902a618fb1c5` | length | 8192 | 8192 | true | false | true | 29 | 68822 |
| 40 | 1 | `d4e8fd4f-4e8a-4f9c-a52e-0f34a840d8d3` | length | 8192 | 8192 | true | false | true | 29 | 71755 |
| 40 | 5 | `71675944-09b4-46cb-b4d8-703094ce161a` | length | 8192 | 8192 | true | false | true | 29 | 59074 |
| 43 | 1 | `6dff481a-8dd6-4ab1-a26c-46d85c83727b` | length | 8192 | 8192 | true | false | true | 29 | 75311 |
| 45 | 0 | `4f1094be-b5e8-49e2-8c44-e2cd24808594` | length | 8192 | 8116 | true | false | false | 29 | 31539 |
| 47 | 1 | `1f195a41-12c6-465d-a356-fd76ff92e374` | length | 8192 | 8192 | true | false | true | 29 | 58427 |
| 49 | 0 | `34ed9161-859e-4c48-bc58-1633bc5c20aa` | length | 8192 | 字段缺失 | false | false | true | 41 | 64871 |
| 49 | 3 | `6a70b8de-c224-41a9-908c-44eb8658c3f9` | length | 8192 | 字段缺失 | false | false | true | 45 | 62313 |
| 56 | 2 | `47ac3d9c-5f2d-4f28-baf6-686ccde360d1` | length | 8192 | 字段缺失 | false | false | true | 41 | 64599 |

**与派发说明/执行清单的一处偏差（必须记录）**：派发说明与 `doc/execution/B20_EXECUTION_CHECKLIST_20261212.md` 都写「9 个 `finish_reason=length` 且 `reasoning_tokens=8192`」。实测：

- `reasoning_tokens == 8192` 只有 **5/9**；1 条为 **8116**；3 条 **usage 里没有 `completion_tokens_details` 字段**（这 3 条 response `id` 长度 41/45/41，其余 6 条为 29，说明来自不同上游转发格式）。
- 稳定成立的判据是 `finish_reason=length` 9/9、`completion_tokens=8192` 9/9、`content` 非 JSON 9/9；`reasoning_tokens` 不能当判据。
- 8/9 的 `content` 与 `reasoning_content` **逐字符相同**（第 45 页那条 content 175 字符、reasoning_content 27,578 字符，二者不等）。即这些响应把推理散文当正文返回，从未产出最终 JSON —— 这是 `model_reasoning_truncation` 的直接证据，不是 JSON 语法错误。

### 3.3 `COMPILE_NO_ATOMS` ×1 —— 合法空候选

- unit `9f19f4bd-2566-4c44-98c5-5b5880fba3d8`，page 56，ord 1，request `8fbfc787-ff43-45f9-945e-3607647a88aa`。
- `finish_reason=stop`、`content` 合法 JSON、`atoms==[]`、`completion_tokens=199`、`response_bytes=1199`。
- 命中 `crates/noetome-cli/src/production_compile/mod.rs:921` 的 `Ok(candidates) if candidates.atoms.is_empty()` 分支。**管线行为正确**：保留未解决范围、不假报覆盖，不需要修。

### 3.4 `COMPILE_EVIDENCE` ×1 —— 契约保持（已由重放判定，不是误拒）

- unit `4e759fff-b893-4f42-8541-b522f30d6144`，page 50，ord 4，request `0ebf071e-969d-49f1-91b2-51b13eedbf67`；`finish_reason=stop`、`content` 合法 JSON。
- 代码位置：`crates/noetome-cli/src/production_compile/indexed_anchors.rs:104-154`（`span()`），触发分支 `:122-126`：`if selected.len() > 1 && selected.len() == anchors.len()` → 报「索引证据不能用多个锚点覆盖整个片段」。该文件自 `2924f9e` 起未改动，冻结 run 与当前 HEAD 规则相同。
- 数据侧：该 unit 片段 127 字节、锚点数 2；唯一原子的 evidence 是 `{relation: supports, first: 1, last: 2}`，恰好选中全部 2 个锚点。
- 判断（已修正）：现行请求指令写明「本次请求有多个编号时，不能选取全部编号」。模型把 2 个编号全选，**违反请求契约**，`span()` 拒绝是正确执行，不是校验器过严。原先「疑似误拒」的静态假设已被重放否定。
- **状态：已重放确认——契约保持。** T01-D 测试 `b20_t01_replay_whole_unit_model_violation_stays_red` 明确要求该 unit 继续返回 `COMPILE_EVIDENCE`；本卡**不修**这条规则，也不得把它算作 RED→GREEN。

### 3.5 `EXTRACT_KNOWLEDGE` ×1 —— 真实误拒（已由重放确认并最小修复）

- unit `41e292fd-b44b-46ed-8513-05cddb756222`，page 46，ord 6，request `0227c091-da10-40a9-b8e0-985225a5a1fe`；`finish_reason=stop`、`content` 合法 JSON、4 个原子。
- 代码位置：`crates/noetome-cli/src/domain.rs:108-130`（`plain_text()`，行号以 `git c909a10` 为准），规则在 `:121-127`：`]` 之后 `trim_start` 以 `(`、`[`、`:` 开头即判为 Markdown 链接 → 「未声明链接」。
- 数据侧（离线等价谓词复算，不是重放）：4 个原子中 **1 条** `content`（35 字符）命中「`]` 紧跟 `[`」；`plain_text` 其余分支、`nonempty`、`revision`、ID 唯一性均无命中。
- 判断：化学式/引用记号里的相邻直角括号被当成链接，**误拒**。
- **状态：已重放确认并修复。** T01-D 测试 `b20_t01_replay_plain_text_false_reject_is_green`：同一保存响应修复前 `EXTRACT_KNOWLEDGE`、修复后 `ACCEPTED`。规则在 `ea0ad14` 被最小修改（移除 `[` 分支，保留 `(` 与 `:`）；**这是本卡唯一的 RED→GREEN**。

## 4. 责任层分解

| 层 | 数量 | 含义 | 本卡处置 |
| --- | ---: | --- | --- |
| network | 13 | 请求未完整成功、零字节响应 | 冻结复现判据，不改网络策略 |
| model-output | 9 | 推理写满 8192 输出上限，未产出 JSON | 冻结复现判据，不改模型参数 |
| model-semantics | 2 | 1 条模型判定无可抽取主张；1 条模型违反「多编号不能全选」 | 均视为合法结果，不改管线 |
| pipeline-validator | 1 | `plain_text()` 把相邻方括号误判为未声明链接 | T01-D 先 RED 后最小修复 |

合计 25。`pipeline-validator` 的 1 条同时带 `model-semantics` 次级因素（模型的括号写法是诱因），`layer` 是**主因归属**，不是唯一归属。COMPILE_EVIDENCE 原按 `pipeline-validator` 计，重放后改判 `model-semantics`；责任层最终分布：network 13 / model-output 9 / model-semantics 2 / pipeline-validator 1。accepted 的 100 条 `layer` 为 `null`。

## 5. 与参考/评审口径的关系

| 口径 | 分母 | 现状 | 与 25 的关系 |
| --- | ---: | --- | --- |
| v6 候选原子准确率 | 413 | 315/413（report） | 413 只来自 100 accepted，**25 不在分母里** |
| 参考召回 | 173 | 88/173（report） | 参考是 AI 冻结件，与失败数无加减关系 |
| 关键召回 | 146 | 75/146（report） | 同上 |
| 必要召回 | 27 | 13/27（report） | 14 条未解决；**不因 25 个失败而调整分母** |
| 失败 unit | 25 | 本文件 | 与上面四行都不能相加 |

## 6. 复算命令

```bash
python3 - <<'PY'
import sqlite3
p = '/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project'
run = '210dde0b-2f51-4012-8ed5-d2ed64325b9b'
c = sqlite3.connect('file:' + p + '/.noetome-compile/compile.sqlite?mode=ro', uri=True)
print(c.execute('select state,count(*) from attempts where run_id=? group by state', (run,)).fetchall())
print(c.execute('select code,count(*) from issues where run_id=? and scope like ? group by code', (run, 'unit:%')).fetchall())
PY
```

实测输出：`[('accepted', 100), ('failed', 25)]` 与 `[('EXTRACT_TIMEOUT', 13), ('EXTRACT_API_INCOMPLETE', 9), ('COMPILE_NO_ATOMS', 1), ('COMPILE_EVIDENCE', 1), ('EXTRACT_KNOWLEDGE', 1)]`。

## 7. 未闭合项

1. 两条校验器疑点已由 T01-D 重放定性：`COMPILE_EVIDENCE` 判为契约保持（非误拒，不修），`EXTRACT_KNOWLEDGE` 判为真实误拒并已最小修复。依据见同目录 `offline-replay.md` 与上述测试名；本文件记录结论与影响面，不重复重放。
2. 13 条超时只有结果（零字节、`complete=false`、`network_attempts=1`），没有逐条服务端原因；重试策略由 T02 决定，本卡不改。
3. 9 条截断不能离线救回：`content` 里没有 JSON。任何「修复后 9 条变绿」的说法都不成立，正确断言是**仍是 9 条**。
4. 3 条 `usage` 缺 `completion_tokens_details` 属上游转发差异，已记录，不影响判据。