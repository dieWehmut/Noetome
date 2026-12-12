# B20-T01 独立对抗性代码审查（review-code）

- 审查者：b20-review-code（独立审查，不是实现者）
- 日期：2026-12-12
- 仓库：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b20-chapter-quality`
- 审查快照：`HEAD 84f2145`（`5e1f333` + `ea0ad14` + `84f2145`）；工作树另有 `dev-log/*` 与 `doc/execution/B20_EXECUTION_CHECKLIST_20261212.md` 未提交改动；`doc/validation/assets/B20-T01/` 整体未跟踪。
- 性质：只读审查；未修改代码、测试、账本、旧 run 或验收；未 commit/push；未调用模型。
- 结论：**NO-GO**。

## 0. 结论摘要

| 级别 | 结论 | 位置 |
| --- | --- | --- |
| P0 | `concentration_bracket()` 只校验 `]` 左侧括号组，右侧引用标签组不校验；`[A1][B]`、`[H+][x]` 等仍被接受，既有 Markdown 引用链接规则可被绕过 | `crates/noetome-cli/src/domain.rs:108-122,143-150` |
| P1 | `offline-replay.md` 的事实/状态已过期：仍写旧的全量放宽、仍以 `ea0ad14` 为修复点、仍写 895/107；当前 HEAD 是 `84f2145`，全量 lib 为 896/106 | `doc/validation/assets/B20-T01/offline-replay.md:37,43,56` |
| P1 | `offline-replay.md:24` 写“9 个响应均 reasoning_tokens=8192、content 为推理散文”，实际只有 5/9 为 8192，且 1 条 content 是 175 字节截断 JSON | `offline-replay.md:24`；对照 `failure-attribution.md:79-80` |
| P2 | 重放的 `ACCEPTED` 只是 decode 通过，不等于 `store.commit_batch` 的生产接受；prompt drift 25/25 时生产 resume 会先报 `COMPILE_REQUEST_CHANGED` | `replay_tests.rs:108-111`；`mod.rs:694-724`；`store.rs:1297+` |
| P2 | taxonomy 测试只断言聚合计数，`expected` 字段从不比较；空响应不校验 receipt；saved model 被直接覆盖；夹具哈希未在测试内校验 | `replay_tests.rs:38,104-112,135-142` |
| P2 | 抽取脚本在精确 page hash 缺失时静默回退到任意 page revision；`--out` 未强制在仓库外 | `scripts/b20/extract_t01_fixtures.py:32,50-57` |

**一句话**：当前工作树的窄化白名单把 `fixture_plan` 的既有测试从红修回绿，但没有真正恢复“所有显示字段拒绝原始 Markdown 引用链接”的契约；对 `[A1][B]`/`[H+][x]` 仍为 ALLOW。重放的 decode 路径是真实的，RED→GREEN 在 decode 层成立；但报告把 decode GREEN 写成“ACCEPTED”，并保留了错误的 9/9 reasoning 描述和过期的全量结果，不能按当前文字签收。

## 1. P0：concentration_bracket 可被绕过，既有 Markdown 规则未恢复

### 1.1 规则现状

当前 `plain_text()` 在 `domain.rs:143-150` 对每个 `]` 检查其后内容：`](`、`]:` 一律拒绝；`][` 只有在 `concentration_bracket(value, offset)` 为真时才放行。`concentration_bracket()` 在 `domain.rs:108-122` 只取 **`]` 左侧最近一个 `[` 到该 `]` 的内容**，要求：非空、≤12 字节、首字符 ASCII 大写、只含 ASCII 字母数字或 `+`/`-`/`−`/`·`、且含数字或电荷。**它完全不检查 `][` 右侧的标签组。**

### 1.2 实际绕过（已在当前 HEAD 上执行）

探针从当前构建的 `libnoetome_cli` 直接调用公开的 `noetome_cli::domain::plain_text`：

```text
$ rustc --edition 2021 -L dependency=target/debug/deps \
    --extern noetome_cli=target/debug/deps/libnoetome_cli-5f53b60985423cd6.rlib \
    /tmp/b20_plain_probe.rs -o /tmp/b20_plain_probe && /tmp/b20_plain_probe
REJECT  [x][y]
REJECT  [x](url)
REJECT  [x]: url
REJECT  ![a](b)
REJECT  [[wiki]]
REJECT  <a@b>
ALLOW   [H+][OH−]        <- 预期允许
ALLOW   [A1][B]          <- 绕过：右侧 B 未校验
ALLOW   [H+][x]          <- 绕过：右侧 x 未校验
ALLOW   [H+][target]     <- 绕过：右侧 target 未校验
ALLOW   [H+][OH−][x]     <- 绕过：最后一个标签 x 未校验
ALLOW   [A1][B2][C]      <- 绕过：最后一个标签 C 未校验
ALLOW   [C6H12O6][x]     <- 绕过：右侧 x 未校验
ALLOW   [H+][小]         <- 绕过：右侧中文标签未校验
ALLOW   [H+] [x]         <- 绕过：空白分隔也放行
ALLOW   [H+] [OH−]       <- 预期允许
REJECT  [H+][B]: url
REJECT  [H+][B](url)
REJECT  [ATP][ADP]       <- 保守误拒（无数字/电荷）
REJECT  [pH][x]          <- 保守误拒（首字母小写）
REJECT  [甲1][B]         <- 非 ASCII 左侧组
```

说明：`[A1][B]` 是 CommonMark 的 full reference link 语法；若文档其他地方存在 `[B]: URL` 定义，它就会成为链接。当前校验器只拒绝“定义出现在同一字符串”的情况（`]:`），但既有 `fixture_plan` 测试的语义是**语法本身**也要拒绝（测试名即 `all_display_fields_reject_raw_markdown_links_images_and_definitions`，输入 `[幽灵][target]`）。现在该测试通过，只是因为它选的左组是中文 `幽灵`；把左组换成一个化学式形状（`A1`、`H+`）即可绕过。这是“测试通过但契约未恢复”的典型 false confidence。

补充：当前两条渲染路径对 ASCII 标点做了转义（`knowledge_presentation_render.rs` 的 `encode_text`/`decode_text`，`fixture_render.rs` 的 `encode_text`），因此本次未构造出端到端 Markdown 注入；但 `plain_text` 是独立校验层，且 `fixture_plan` 测试明确把它当作“原始 Markdown 链接”防线。按项目“先验证再签收”的规则，这仍是阻断项。

### 1.3 复现与修复建议

- 既有测试在当前 HEAD 通过：`cargo test -p noetome-cli --lib fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions -- --nocapture` → `1 passed`。
- 在 `ea0ad14`（无 84f2145）上同一测试失败：`expected PLAN_TEXT_SYNTAX, got []`，说明 `ea0ad14` 的全量放宽确实破坏既有规则；`84f2145` 只修回了该具体样例。
- 建议：对 `][` 同时解析左侧组与右侧标签组，两侧都满足浓度/化学式谓词才放行；右侧为空（`[H+][]`）必须拒绝；若只允许紧邻形式，去掉 `trim_start()` 或显式要求 `value.as_bytes()[offset+1] == b'['`。
- 必加测试：拒绝 `[A1][B]`、`[H+][x]`、`[H+][target]`、`[H+][OH−][x]`、`[C6H12O6][x]`、`[H+][]`、`[H+] [x]`；允许 `[H+][OH−]`、`[Na+][Cl−]`、`[H+][OH−]/[H2O]`。
- 需明确取舍：`[ATP][ADP]`、`[pH][x]` 当前被误拒；若这些是合法内容，需扩展谓词或改为“只对明确的浓度对例外”，不能靠大小写/数字启发式一刀切。

## 2. P1：报告事实与当前代码/结果不一致

### 2.1 `offline-replay.md:24` 的 9/9 reasoning 描述为假

报告原文：“9 个响应均 completion_tokens=8192、reasoning_tokens=8192、content 为推理散文”。实测（读取 9 个保存响应的 `usage`）：

| 项目 | 实测 |
| --- | --- |
| `finish_reason=length` | 9/9 |
| `completion_tokens=8192` | 9/9 |
| `reasoning_tokens=8192` | **5/9** |
| `reasoning_tokens=8116` | 1 条（`4f1094be...`） |
| `usage` 缺 `completion_tokens_details` | 3 条 |
| content 可解析为完整 JSON | 0/9 |
| content 是“推理散文” | 8/9；`4f1094be...` 是 175 字节截断 JSON，不是散文 |

同目录 `failure-attribution.md:79-80` 已正确写“5/9、1 条 8116、3 条缺字段”，`doc/execution/B20_EXECUTION_CHECKLIST_20261212.md` 也已改为 5/9；`offline-replay.md:24` 是唯一仍在写“均 8192”的地方。这不是措辞问题，而是报告之间的直接矛盾。

影响：核心归因（9 条 length 截断）仍成立，`completion_tokens=8192` 9/9 也成立；但报告用了一个假的二级事实支撑结论，且“全是推理散文”掩盖了 1 条已开始输出 JSON 又被截断的样本。修复：改为 5/9 + 1 条 8116 + 3 条缺明细；`content` 改为“8 条推理散文，1 条截断 JSON”。

### 2.2 报告仍是旧修复/旧结果，未对齐 HEAD 84f2145

- `offline-replay.md:37` 还写“仅保留 `](` 与 `]:` 的拒绝，允许 `][`”。这是 `ea0ad14` 的行为，不是当前 HEAD `84f2145` 的 `concentration_bracket` 白名单。报告未描述白名单、未提及其左右组不对称，也未提 `[A1][B]`/`[H+][x]` 的边界。
- `offline-replay.md:43` 写“在 `ea0ad14`（修复提交）上重新运行”。但 `ea0ad14` 单独会让 `fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions` 失败（`expected PLAN_TEXT_SYNTAX, got []`）；当前能过是因为 `84f2145`。报告应引用最终 HEAD，而不是中间提交。
- `offline-replay.md:56` 写“895 passed / 107 failed / 4 ignored”。当前 HEAD + 工作树实测为 **896 passed / 106 failed / 4 ignored**；`fixture_plan` 的那条已恢复。报告还写“已抽查的失败……非本卡改动文件”，在 `ea0ad14` 快照下至少 `fixture_plan` 这一条是**本卡改动直接造成**的，不是环境夹具。现在 106 条中是否仍有代码性失败没有被逐条证明；不能再用“非本卡改动文件”概括。
- `offline-replay.md:46` 的“ACCEPTED”应改为“DECODE_ACCEPTED/候选通过 decode 校验”。`replay_tests.rs:108-111` 的 `Ok(_) => ACCEPTED` 只代表 `provider::decode` 返回 Ok；生产路径随后还会走 `store.commit_batch`（`mod.rs:921` 附近，`store.rs:1297+`），可能因 `COMPILE_CANDIDATES`、`COMPILE_REQUEST_CHANGED` 等失败。尤其 25/25 prompt drift 时，`compile_resume` 会在 `prepared.body != body` 处先返回 `COMPILE_REQUEST_CHANGED`，根本到不了 commit。报告第 31 行已经限定“只证明解码路径”，但第 46 行的标签仍容易被读成完整接受。

### 2.3 RED→GREEN 是否夸大

- **RED 可信，但未独立重跑旧树**：`41e292fd...` 的保存响应第 4 个 atom（35 字符）是 `K = [H+][OH−]/[H2O]`，旧 `plain_text` 的 `][` 分支会拒绝；当前 decode 返回 Ok，专用测试断言 ACCEPTED。我们没有 checkout `5e1f333` 重跑 RED（只读审查，未创建额外 worktree），因此 RED 是“旧谓词 + 保存字节 + 当前 GREEN”的强推断，不是本报告独立执行的旧树命令。要严格签收 RED，应在 `5e1f333` 上复跑一次并保存输出。
- **GREEN 只在 decode 层成立**：见 2.2；不是“unit 已被生产接受”，也不是“新提示词下旧失败已消除”。报告第 31 行对此是诚实的，第 46 行的 `ACCEPTED` 不够精确。
- **整体结论被高估**：报告标题与第 4 节把修复描述成已完成的最小修复；但没有记录 `ea0ad14` 破坏 `fixture_plan`、需要 `84f2145` 二次修复这一事实，也没有记录白名单仍可绕过。按当前文字，读者会以为“改完即绿”。

## 3. prompt drift 与重放真实性

- **prompt drift 是诚实的**：25 个 taxonomy case 全部打印 `B20_T01_PROMPT_DRIFT`，报告第 31 行明确写“25/25 系统指令不同、只证明解码路径、不证明旧提示词下失败成因已消除”。这一点应保留。
- **prepare/decode 是真实的**：`replay()` 调用 `provider::prepare_with_source_page`（`replay_tests.rs:60-71`），v6 策略会走 `indexed_anchors::build`，并校验 unit 是 page 文本的精确 byte slice；然后调用 `provider::decode`（`:108`）。`messages[1]` 的 25 个 inner 只有 `request_id` 和 `source_lines` 两个键，二者逐字节比较；`messages[0]` 只打印 drift。这个结构是可信的。
- **不是整体假绿，但有四处弱断言**：
  1. `replay_tests.rs:104` 把“文件缺失/读失败/0 字节”都当成 `TRANSPORT_EMPTY`；13 条 timeout 只靠总数断言，没有逐条断言 `receipt.complete == false` 与 `receipt.failure_code == EXTRACT_TIMEOUT`。
  2. `replay_tests.rs:135-142` 只断言 13/9/1 和总和 25，`expected` 字段（`:57` 读取、`:131` 打印）从不比较。两个未单列的 ACCEPTED case 若同时变成同一个未断言错误码，taxonomy 仍可能以总和 25 通过；好在两个专用测试分别钉住了它们，但 taxonomy 自身不够强。
  3. `replay_tests.rs:38` 直接把 saved model 覆盖成 `DeepSeek-Flash`，没有断言 saved model 仅是大小写不同的 `deepseek-flash`；任何 saved model 都会通过。报告“仅接受大小写差异”比代码强。
  4. 测试不校验 `manifest.json`/`case.json` 的 `request_sha256`/`response_sha256`/`files`；外部夹具被改动时，测试不会发现。本次审查另外核对了当前 25 个 request/response 哈希与 receipt 一致，但这是审查现场核对，不是测试自带的保证。
- **13 条 timeout 的归因**：我们逐条核对了 13 个 case：`response.bin` 均 0 字节，`receipt.complete=false`，`receipt.failure_code=EXTRACT_TIMEOUT`。报告把它们记成 `TRANSPORT_EMPTY` 并人工对账为 timeout，结论正确；但测试没有把这个对账变成断言。

## 4. 失败归因与事实核对

| 检查项 | 结果 | 证据 |
| --- | --- | --- |
| 旧 run attempts | 125 = 100 accepted + 25 failed | `compile.sqlite` 只读查询；manifest `counts.attempts=125, failed_units=25` |
| 失败码分布 | 13 `EXTRACT_TIMEOUT` + 9 `EXTRACT_API_INCOMPLETE` + 1 `COMPILE_NO_ATOMS` + 1 `COMPILE_EVIDENCE` + 1 `EXTRACT_KNOWLEDGE` | `issues` 表与 25 个 `case.json` 一致 |
| 13 timeout | 13/13 零字节、`complete=false`、`failure_code=EXTRACT_TIMEOUT` | 逐条 receipt 核对 |
| 9 length | `finish_reason=length` 9/9，`completion_tokens=8192` 9/9 | 9 个 `response.bin` 的 choices/usage |
| reasoning_tokens | 8192 仅 5/9；8116 1 条；缺明细 3 条 | `usage.completion_tokens_details` |
| 9 content | 8 条推理散文 + 1 条 175 字节截断 JSON（`4f1094be...`） | `choices[0].message.content` |
| 1 empty | `9f19f4bd...` 返回 `{"request_id":...,"atoms":[]}` | 保存响应 |
| 1 evidence-span | `4e759fff...` unit 127 字节、2 anchors，evidence `first=1,last=2` 覆盖全部 | `response.bin` + `indexed_anchors::span` 规则 |
| 1 plain_text | `41e292fd...` atom 3 为 35 字符 `K = [H+][OH−]/[H2O]`，旧谓词命中 `][` | 保存响应；当前 decode 已 Ok |
| prompt drift | taxonomy 25/25 全部 drift | `B20_T01_PROMPT_DRIFT` 25 行 |
| 旧 run 未改 | compile DB SHA `369671a0...`、corpus DB SHA `fd2bd980...` 与 manifest 一致；mtime 仍为 2026-11-26/2026-11-20 | 只读 `sha256` + `stat` |
| 夹具在仓库外 | `/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures`；25 case/125 attempts | `ls` + manifest |
| 夹具哈希 | 25 个 request/response 的 SHA 与 receipt/case 一致；page/unit slice 按 byte 相等 | 审查现场脚本 |
| 教材长文/模型响应/密钥入 Git | 未发现：committed 代码只含测试/脚本；`doc/validation/assets/B20-T01` 无长教材段落或模型响应正文，未发现 `sk-`/`api_key`/`Bearer` 值 | `grep` + JSON 递归扫描 |

注意：`doc/validation/assets/B20-T01/` 是未跟踪文件；`failure-attribution.json` 含路径、字节数、usage 等 216KB，`review-workbook.json` 含 269 条短 reference claim（不是教材长文），但若整目录被 `git add`，仍应人工确认这些是预期产物。

## 5. 实际命令与输出

### 5.1 重放（当前 HEAD 84f2145）

```text
$ B20_T01_FIXTURES=/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures cargo test -p noetome-cli --lib b20_t01_replay -- --ignored --nocapture
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1003 filtered out; finished in 0.47s
```

实测结果分布（25 个 `B20_T01_CASE`）：`TRANSPORT_EMPTY` 13、`EXTRACT_API_INCOMPLETE` 9、`COMPILE_NO_ATOMS` 1、`ACCEPTED` 1、`COMPILE_EVIDENCE` 1。taxonomy 测试内 `B20_T01_PROMPT_DRIFT` 25/25。

### 5.2 domain 单测（当前 HEAD）

```text
$ cargo test -p noetome-cli --lib domain::tests::plain_text -- --nocapture
running 1 test
test domain::tests::plain_text_allows_adjacent_concentration_brackets ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1005 filtered out; finished in 0.00s
```

### 5.3 既有 markdown 拒绝测试

当前 HEAD（84f2145）：

```text
$ cargo test -p noetome-cli --lib fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions -- --nocapture
test fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1005 filtered out; finished in 0.06s
```

同一测试在 `ea0ad14`（无 84f2145）上失败（修复过程中实测）：

```text
thread ... panicked at crates/noetome-cli/src/fixture_plan.rs:1083:9:
expected PLAN_TEXT_SYNTAX, got []
test result: FAILED. 0 passed; 1 failed
```

### 5.4 格式与空白

```text
$ cargo fmt --all --check
FMT_EXIT=0（无输出）
$ git diff --check
DIFF_EXIT=0
$ git show --check --oneline 84f2145
84f2145 fix(domain): restrict adjacent-bracket exemption to chemical species
SHOW_EXIT=0
```

### 5.5 全量 CLI lib（当前 HEAD + 工作树）

```text
$ NOETOME_TEST_PYTHON=python3 cargo test -p noetome-cli --lib
test result: FAILED. 896 passed; 106 failed; 4 ignored; 0 measured; 0 filtered out; finished in 7.21s
```

失败模块分布：`sidecar_process` 64、`pdf_source_model` 18、`pdf_parse` 7、`source_model` 5、`knowledge_coordinate` 5、`source_write` 3、`knowledge_presentation` 3、`extraction_source` 1。`domain`、`fixture_plan`、`production_compile` 当前无失败。报告里的 895/107 是 `ea0ad14` 快照，已过期；且至少当时 `fixture_plan` 的 1 条是本卡改动造成的，不是环境夹具。剩 106 条未逐条证明为环境原因，不能写成“全是环境”。

### 5.6 plain_text 探针

见 1.2 的完整命令与输出。探针源码在 `/tmp/b20_plain_probe.rs`（仓库外，未提交）。

## 6. 其他 P2/维护项

- `replay_tests.rs` 的 `cases()` 只按目录是否存在 `case.json` 收集，不读 `manifest.json`；建议读取 manifest 并校验 case 数量、`files` 哈希、`request_sha256`/`response_sha256`。
- `replay_tests.rs:104` 建议区分“文件不存在/读失败”和“存在但 0 字节”，并对空响应逐条断言 receipt。
- `scripts/b20/extract_t01_fixtures.py:50-57` 的 page 回退应改成精确 `page_sha256` 命中，否则显式记录 `page_fallback: true` 并让测试拒绝；本次 25 个 case 的 unit/page hash 实际全部一致，未触发回退。
- `scripts/b20/extract_t01_fixtures.py:32` 只 `mkdir`，没有拒绝 `--out` 落在 repo 内；建议用 `Path.resolve()` 与仓库根比较并 fail closed，避免教材正文/模型响应被误写入 Git。
- `offline-replay.md:49` 把 `#[ignore]` 的 lib 单测称为“集成测试”；它们是 `--lib` 单元测试，不是 `tests/` 集成测试，建议改名以免高估覆盖层。
- `failure-attribution.md:145` 写“9 条 content 里没有 JSON”；其中 `4f1094be...` 是截断 JSON。建议改为“不能解析为完整 JSON”。
- `offline-replay.md:45` “另 2 个结果单列”建议直接列出 `ACCEPTED` 与 `COMPILE_EVIDENCE`，避免读者以为 23 就是全部。
- `concentration_bracket` 的 `group.len() <= 12` 按 UTF-8 字节计；谓词允许非 ASCII 的 `−`（U+2212）与 `·`（U+00B7），所以不是严格“ASCII”组，长度上限也不是字符数。注释 `domain.rs:140` 的“ASCII”与实现不完全一致；`[ATP][ADP]`、`[pH][x]` 会被保守误拒。若未来内容包含这些合法写法，需要重新设计谓词，而不是继续加特例。

## 7. 重放/报告的真实边界（给签收者的结论）

1. **decode 重放是真实的**：`prepare_with_source_page` + `decode` 都实际执行，request_id/source_lines/信封比较有实质约束；`41e292fd` 的 RED→GREEN 在 decode 层成立，`4e759fff` 仍保持 `COMPILE_EVIDENCE`。
2. **不是完整生产接受**：`ACCEPTED` 只代表 decode Ok；`commit_batch` 未跑，prompt drift 25/25 会让保存请求在生产 resume 时先触发 `COMPILE_REQUEST_CHANGED`。报告应把这一点写在 GREEN 旁边，而不是只写“变为 ACCEPTED”。
3. **prompt drift 诚实**：报告明确披露 25/25，并限定“只证明解码路径”；这是本报告最诚实的一段，不应被删掉。
4. **报告事实需要先修**：`:24` 的 9/9 reasoning 是假；`:37/:43/:56` 已与 HEAD 84f2145 不一致；全量数字应从 895/107 改为 896/106，并说明 `ea0ad14` 曾破坏 `fixture_plan`、由 `84f2145` 修回。
5. **P0 未闭合**：`[A1][B]`/`[H+][x]` 这类“左组化学形状、右组任意标签”的引用链接仍被接受；现有测试只覆盖了 `[幽灵][target]` 和 `[A][B]`，没有覆盖这个绕过。

## 8. GO 条件（建议）

1. `concentration_bracket` 同时校验左右两组，或改为完整匹配 `][` 两侧；新增 1.3 的反例测试；`[A1][B]`、`[H+][x]`、`[H+][target]`、`[H+][OH−][x]` 必须 REJECT，`[H+][OH−]`/`[Na+][Cl−]` 仍 ALLOW。
2. 重跑并记录：`domain::tests::plain_text`、`fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions`、`b20_t01_replay` 三组；全量 lib 至少记录真实数字，不再用“非本卡改动文件”概括 106 条。
3. 更新 `offline-replay.md`：以最终 HEAD（84f2145 或后续提交）为准；修正 9/9 reasoning；描述白名单及其边界；把 `ACCEPTED` 改为 `DECODE_ACCEPTED`；更新 896/106/4；明确 `ea0ad14` 的 `fixture_plan` 回归与 `84f2145` 的修复关系。
4. 若要继续使用 `ACCEPTED` 作为签收词，应补一条真正走 `store.commit_batch` 的临时项目测试（不能改旧 run），或在报告中明确“decode-level only”；当前证据不足以支持完整接受。

## 9. 审查未覆盖/仍存风险

- 未在 `5e1f333` 旧树上重跑 RED（只读范围未创建额外 worktree）；RED 由旧谓词、保存响应字节和当前 GREEN 推断。
- 未证明 106 条失败全部是环境原因；只证明了 `domain`/`fixture_plan`/`production_compile` 当前无失败，以及 `ea0ad14` 的 `fixture_plan` 回归已由 `84f2145` 修回。
- 未对所有导出/桌面渲染路径做端到端注入验证；当前结论是“校验契约被绕过”，不是“已证明可注入”。
- 工作树仍有未提交的 `dev-log/*` 与 `doc/execution/B20_EXECUTION_CHECKLIST_20261212.md`；`doc/validation/assets/B20-T01/` 未跟踪。签收前应确认这些是预期产物并提交，不要把未跟踪报告当作已入库证据。

---
审查者：b20-review-code；本文件是唯一新增文件；未改动实现、测试、账本、旧 run 或验收。
