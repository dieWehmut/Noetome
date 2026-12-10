# B19-T03 索引超时诊断报告 独立终审（2026-12-09）

本报告只审查固定提交对象 `b2c18ff7c486dc7ef20dc64f3216776b63b9377c` 中的
`doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`，不因工作树后续变化改变审查对象。
本轮为只读终审：未修改被审报告、产品源码、账本或其他报告；未发起真实模型或网络请求；未启动、恢复、重试或导出旧 run；
未执行安装/卸载；未 commit/push；未调用 OpenViking；未重跑已通过的离线测试。

## 0. 终审对象与指纹（已实际重算）

| 项 | 值 | 本轮复核 |
| --- | --- | --- |
| 审查对象 | `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md` | 以 `git show b2c18ff:<path>` 读提交对象，不读工作树 |
| 固定提交 | `b2c18ff7c486dc7ef20dc64f3216776b63b9377c`（`docs(b19-t03): restore complete diagnosis scope`） | `git rev-parse HEAD` = 同一提交；`git log --stat` 显示该提交只改这 1 个文件，56 插入 / 4 删除 |
| 字节数 | 34,434 | `wc -c` = 34434，一致 |
| SHA256 | `1cfb0be86e863a5f7feaf6084ec046bd4cb968aad8228f76ccaba078bff09c9e` | `sha256sum` 一致；工作树同名文件与提交对象逐字节相同 |
| 行数 | 191 | `wc -l` = 191 |
| 结尾换行 | 无（末字节 0x52 `R`） | `tail -c 1 | xxd` 确认；与本报告无关，仅记录对象形态 |
| 权威树 | `/home/lyinn/project/Noetome-mainline` | HEAD = `b2c18ff…`；工作树仅多 1 个未跟踪文件 `doc/execution/B19-T03_INDEXED_CLOSURE_20261209_EVENING.md`（5,403 B） |
| 诊断基线提交 | `ee34d412230e90df3b59344b5edae88f7b22aef5` | 报告正文的源码引用全部按该提交核对，本轮同样按该提交读源码 |

同一路径的历史版本（用于判断「恢复」是否真实）：`5017b71` = 17,984 B；`eba61f2` = 该文件不存在（revert，树回到 `ee34d41`）；
`71154b9` 与 `9985826` = 27,393 B / SHA256 `91f7852fe937a0352ebbca060b49ec1a4f62da3eefc9afe51084618817d88415`；
`424aaa1` = 24,863 B / SHA256 `bec786ee2ba2dbecf9dc4e53f6d58c1f2582eb2aa22682a591fe1ba38657f06e`（139 行，**丢失第 2–4 节**）；
`b2c18ff` = 34,434 B（191 行，第 2–4 节恢复并新增第 7 节）。提交链：`ee34d41 → 5017b71 → eba61f2 → 71154b9 → 9985826 → 424aaa1 → b2c18ff`。

## 1. 本轮实际执行的只读检查

| 检查 | 实际结果 |
| --- | --- |
| `git show b2c18ff:<报告>` 的字节 / SHA256 / 行数 / 末字节 | 34,434 / `1cfb0be8…` / 191 / 无结尾换行，与派发值一致 |
| 章节标题清点（`grep -n '^#'`） | 1、2（2.1/2.2）、3、4（P0/P0/P1）、5、6、7 全部存在；`424aaa1` 版本从 1.3(c) 直接跳到 `## 5`，确认丢失属实 |
| 与 `9985826` 的逐段 diff | 第 2–4 节（旧 98–149 / 新 88–139）除 1 行外逐字节相同；第 5 节完全相同；第 6 节相同（多 1 空行）；全文仅 6 个 hunk |
| 五个 attempt 的 `receipt.json` / `request-body.json` / `response.bin` 重算 | 5/5 `sha256(request-body)` = receipt.request_sha256 = 清单 request_sha256；5/5 `sha256(response.bin)` = receipt.response_sha256 = 清单 response_sha256；内层 `request_id` = 目录名 |
| 五个 attempt 的响应 binding | 36/37/38 的候选 `request_id` 与 `binding` 均等于请求内层值；34/35 无响应体 |
| `query/post-exit/status.json` | 60 行；`atoms` 0（第 2 行）、`concepts` 0（18）、`evidence` 0（24）、`request_strategy_version` 3（32）、`status` failed（54）、`units_confirmed` 0（55）、`units_failed` 5（56）、`units_total` 23、`scientific_quality` not_run |
| `query/post-exit/offline-failure-audit.json` | 175 行、7,072 B；`attempts` 顺序为页 34、38、37、35、36；5 条 `unit_text_in_request` 全为 false |
| 五页固定身份与 region 统计 | 见第 4 节，5/5 一致 |
| 八条失败引文四级计数与覆盖 | 见第 4 节，8/8 一致 |
| P0-B 编码矩阵逐字节复现 | 见第 3 节，全部数值一致 |
| 源码定位（全部 `git show ee34d41:<file>`，不读工作树） | 见第 5 节 |
| 报告引用的其他文档 | `doc/validation/B19-T02.md`、`dev-log/tasks.json`、`doc/execution/B19-T03_EXECUTION_20261209_DIESW.md`、`sidecars/corpus_pdf/worker.py` 均已重算，见第 5 节 |

## 2. 第 2–4 节是否恢复、后续标注是否倒写原证据

**恢复属实。** `b2c18ff` 的第 2–4 节与 `9985826`（即 `71154b9` 原始诊断版本）逐字节相同，唯一差异是第 3 节首条桌面 bullet 末尾追加了
「；后续 424aaa1 将 live 显式设为 Some(6)，local 仍 None」。因此：

- 第 2 节（真实固定页与生产 v6 prepare）：五页身份/region 表、`prepare_with_source_page` 的生产取页路径（`corpus::page_revision` → 同一 `provider::prepare_with_source_page`）、
  响应接收与提交重验同入口、锚点构造与 128/4/384 约束、`precise_evidence::verify_quotes` 仍最后执行、`max_chunk_bytes` 原样传入 `chunks`、
  「不能宣称 v6 会每页拆两个单元或产生十个请求」的否定性边界，全部保留。
- 第 3 节（桌面策略、60s 与重试门）：live/local 的 `None` / 60000 / 8192、`provider.rs` 与 `extraction_api_config.rs` 的硬配置门、
  「不能以加大超时后重放旧 response 验收」、36–38 `finish=stop` 与 completion_tokens 3712/3954/3660、桌面断言未覆盖显式 v6，全部保留。
- 第 4 节（P0 真实页离线 fixture、P0 超时/引文隔离回归、P1 只有有实测理由才调 60s/输出预算）：三条建议与「尚未实施」标题全部保留。

**后续标注未把实现倒写成原诊断证据。** 报告对 `424aaa1` 的引用共 4 处，均为显式「原诊断基线 / 后续 424aaa1」对照：
第 5 行说明「报告落盘时 HEAD 为 `9985826…`，仅在诊断基线后追加文档提交；源码引用仍固定按 `ee34d41` 核对」；
最短结论第 3、4 条把桌面 `Some(6)` 与「Berg fixture + 真实页离线测试（27/27）」明确标为后续；
第 115 行同样以「原诊断基线没有该选择…后续 424aaa1 将 live 显式设为 Some(6)，local 仍 None」表述。
第 2.1 节仍写「这不是生产 prepare 已运行或模型能遵守编号的证明」，第 14 行仍写「仅证明离线协议行为，不证明真实模型或安装版闭环」。
第 6 节仍把「没有直接执行真实 Berg 页的 `prepare_with_source_page`」列为明确缺口。**未发现把后续实现写成原诊断已通过证据的表述。**

## 3. P0-A / P0-B 与编码引号边界

### 3.1 P0-A（超时路径定位）——已解决

- `crates/noetome-cli/src/extraction_api_transport.rs` 共 579 行；`pub(crate) fn send` 起于第 23 行；字节累积与 `result.complete = true` 在第 68–96 行；
  deadline 轮询在第 105–120 行，其中第 109 行与第 116 行返回 `EXTRACT_TIMEOUT`。报告第 7 节所述全部成立。
- 全树 `git grep read_http_response ee34d41 -- '*.rs'` 计数为 0，确认被引用的函数不存在，删除该错误引用是正确的。
- **残留偏差**：超时语义测试实际为第 388–429 行，下一个 `#[test]` 起于第 430–431 行，因此正确区间是 `388-430`。
  报告**正文第 131 行仍写 `extraction_api_transport.rs:388-441`**，只有第 7 节写成 `388-430`（见第 6 节 P1-1）。

### 3.2 P0-B（双层 JSON 编码与引号边界）——已解决，数值全部可复现

五个 attempt 的 `request-body.json` 为双层 JSON：外层 `messages[1].content` 是 JSON 字符串，其内容才是内层请求，单元文本在 `request.unit.text`。
本轮独立复现（34/35/36/37/38 页）：

| 表示形式 | 字节长度 | 是否在 raw 中完整命中 |
| --- | --- | --- |
| `text.encode('utf-8')` | 2198 / 2272 / 3525 / 2615 / 3019 | 5/5 为 False |
| `json.dumps(text, ensure_ascii=False)` | 2261 / 2309 / 3610 / 2718 / 3107 | 5/5 为 False |
| 双层 `json.dumps`（保留最外层引号） | 2326 / 2348 / 3697 / 2823 / 3197 | 5/5 为 False |
| 双层 `json.dumps`（**剥离最外层引号**） | 2324 / 2346 / 3695 / 2821 / 3195 | **5/5 为 True** |
| `json.dumps(inner, ensure_ascii=False)` | 6805 / 6807 / 8181 / 7302 / 7676 | **5/5 为 True** |
| `json.dumps(inner, ensure_ascii=True)` | 6808 / 6807 / 8184 / 7320 / 7709 | 仅 35 页命中（34/36/37/38 因非 ASCII 转义失败） |

与报告第 82–83 行给出的全部数值一致。页 38 交叉核对：请求内层文本与 `page.text` 完全相同，2,997 字符 / 3,019 字节；
单层 dumps 3,085 字符 / 3,107 字节；双层 3,197 字节，剥离后 3,195 字节且命中 raw。各页非 ASCII 字符：34 为 `—`，35 无，36 为 `’`，37 为 `–`，38 为 `–`、`“`、`”`，
与「外层 ASCII 序列化仅 35 页命中」的现象一致。

解析内层后的独立证据同样成立：5/5 `sha256(text.encode())` 等于清单 `unit_text_sha256`（34 页 `548e53fa2a8be036…`），
且 5/5 满足 `page.text[excerpt_start_byte:excerpt_end_byte] == text`。因此 `unit_text_in_request: false` 确为离线清单字面子串口径的假阴性。
报告第 84 行「字节比较须按 JSON 字符串实际书写形式剥离最外层引号」的口径正确。

## 4. 原始 run 证据是否自洽（独立重算）

### 4.1 身份与终态

- 项目 `8844840f-0e69-4be3-9eaa-e4f65adf4a11`（出现在 `compile.sqlite`、`owner.json` 与请求体）；run `1281b9e5-5981-4fd4-877e-fa69681e59ed`；
  source_id `5b5d5b38-0081-4dfc-bc75-7e3d841d1fda`；source_sha256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`（与报告 Berg PDF SHA 相同）。
- `status.json`：`request_strategy_version` = 3（非 6）；选页 34–56 共 23 页；`units_total` 23、`units_confirmed` 0、`units_failed` 5、concepts/atoms/evidence 均 0；
  `status` failed；错误码 `COMPILE_UNIT_FAILURES`，消息含「连续 5 个片段失败，停止新批次：`COMPILE_CANDIDATE_FAILED`…`COMPILE_EVIDENCE`：证据引文在固定原文单元中不存在」。
  报告第 20 行引用的 `query/post-exit/status.json:18-59` 与该 60 行文件一致。

### 4.2 逐 attempt 分类

| 页 | request_id | receipt | response.bin | 本轮复算 |
| --- | --- | --- | --- | --- |
| 34 | `099c6f42-2cee-48e0-b37c-f5ae910da352` | status null、complete false、network_attempts 1、0 B、`EXTRACT_TIMEOUT` | 0 B | 与报告一致 |
| 35 | `b91989f9-2a4a-4fc2-85b0-081d007bceb3` | 同上 | 0 B | 与报告一致 |
| 36 | `d18af6f2-6320-4283-afa6-53e0ba7783cb` | status 200、complete true | 14,642 B | 16 条 evidence，13 条精确唯一，3 条失败 |
| 37 | `35107420-2d67-4de5-9dbb-5715089e5896` | status 200、complete true | 14,998 B | 17 条 evidence，15 条精确唯一，2 条失败 |
| 38 | `1278dd8d-6398-4f0b-8775-aa4a9c295dd2` | status 200、complete true | 14,290 B | 14 条 evidence，11 条精确唯一，3 条失败 |

三页 `finish_reason` 均为 `stop`，`completion_tokens` 分别为 3712 / 3954 / 3660，与报告第 118 行一致；无 length 截断。

### 4.3 五页固定身份与 region 统计（报告第 2.1 节表格逐项复算）

| 页 | unit_id | page_sha256（前 8） | 页正文字节 | region 总数 / 非空 text / 最长 region |
| --- | --- | --- | --- | --- |
| 34 | `2408ab7e-f5ef-4611-abdc-f3ea6d913e2e` | `e087d2b7` | 2198 | 132 / 62 / 76 |
| 35 | `c640aef4-312b-46f8-aba0-8c10250aba7a` | `b85b67e5` | 2272 | 2217 / 36 / 95 |
| 36 | `9124d1ef-2081-4198-8556-8b0f84897765` | `45879337` | 3525 | 141 / 84 / 91 |
| 37 | `15892012-b9c2-40a6-a1d9-cc525d1e5737` | `82d00686` | 2615 | 247 / 102 / 80 |
| 38 | `d3319ee5-a345-44fa-87ac-2325b7d25651` | `fd5f25ed` | 3019 | 259 / 87 / 92 |

5/5 满足：`page_sha256` 等于 unit 的 `page_sha256`；非空 text region 以 `\n` 串接后逐字等于 `page.text`；region ordinal 唯一；
unit `start_byte=0`、`end_byte` 等于整页；`page_sha256` **不等于** `sha256(page.text)`（5/5）；unit 状态均为 failed。
最长 region 均小于 `MAX_ANCHOR_BYTES = 128`。

### 4.4 八条失败引文

| 页 / evidence_id | quote 字节 / SHA256（前 16） | 空白归一化 / 断词连字符 / NFKC | 覆盖 | 插入文字（归一化偏移） |
| --- | --- | --- | --- | --- |
| 36 / `ev_1` | 197 / `c11fba39ff746885` | 1 / 1 / 1 | 197/197 | 仅换行位置不同 |
| 36 / `ev_11` | 117 / `88d19025c08cc9b3` | 0 / 0 / 0 | 117/117 | `BACTERIA EUKARYA ARCHAEA `（`[2226:2251]`） |
| 36 / `ev_16` | 193 / `f9d762d1aa91d772` | 0 / 0 / 0 | 193/193 | ` to examine the three-dimensional structures of biological`（`[3279:3337]`）、`macromolecules in great detail. Some of these structures `（`[3404:3461]`） |
| 37 / `tmp_evidence_16` | 63 / `8b0c7b41a2fe00b5` | 1 / 1 / 1 | 63/63 | 仅换行位置不同 |
| 37 / `tmp_evidence_17` | 229 / `5a444396228f9d06` | 0 / 0 / 0 | 227/227 | `– – – `（`[2572:2578]`） |
| 38 / `e6` | 260 / `0b64aa9707707784` | 0 / 0 / 0 | 260/260 | ` DNA proposed by Watson and Crick. The sugar–phosphate`（`[845:899]`） |
| 38 / `e12` | 150 / `43b5e5d91a3cc69e` | 0 / 0 / 0 | 150/150 | ` A T`（`[2459:2463]`）、`G C `（`[2537:2541]`） |
| 38 / `e14` | 121 / `5dbbb6618a18e3fc` | 0 / 0 / 0 | 121/121 | ` molecule is separated into two strands,`（`[2768:2808]`）、`each strand can act as the template for `（`[2883:2923]`） |

8/8 与报告一致：2 条仅换行位置不同、6 条单元内物理不连续；三页 `wrong_unit` 均为 0；无多次出现的 quote；所有 evidence 的 `unit_id` 等于该页 unit。
`ev_1` 的 quote 换行下标 `[66, 149]` 已复现。

## 5. 源码定位与引用文档复核（全部按 `ee34d41`）

| 报告引用 | 本轮复核 |
| --- | --- |
| `precise_evidence.rs:31-89`（`verify_quotes`，文件共 89 行） | 成立：`:31` 函数起点；`:43-52` 半开区间校验；`:53-59` 字符边界；`:66` `supplied == quote`；`:69-72` `find(quote)`（`:71`）与错误「证据引文在固定原文单元中不存在。」；`:73-77` 前进一个字符与 `unit.text[next..].contains(quote)`（`:75`）；`:81-84` 切片；`:86` `sha256(excerpt.as_bytes())` |
| `store.rs:31` 每单元 attempt 至多 2 | 成立：该行 DDL 含 `attempt_no INTEGER NOT NULL CHECK(attempt_no BETWEEN 1 AND 2)`；另有 `begin_attempt`（`:1064`）内 `!(0..2).contains(&count)` → `COMPILE_ATTEMPT_LIMIT`（`:1112-1113`） |
| `mod.rs:64-74` 缺省归一化为 3 | 成立：`create_scoped`（`:64`）在 `:71-72` 置 `Some(ANCHOR_REQUEST_STRATEGY)`；`model.rs:9` `ANCHOR_REQUEST_STRATEGY: u32 = 3` |
| `model.rs:50-67` 缺字段按 1、显式 1–6 保留 | 成立：`strategy_version()`（`:51-67`）用 `.unwrap_or(LEGACY_REQUEST_STRATEGY)`（`:54`），仅接受 1–6 六个常量（`model.rs:7-12`，`INDEXED_REQUEST_STRATEGY = 6`） |
| `mod.rs:440-455` 服务/协议失败关闭调度、重开不解除 | 成立：`run()`（`:440`）在 `:448-453` 因既有 error 直接返回 status |
| `mod.rs:521-537` 连续失败计数 | 成立：`handle_unit_result`（`:521-539`），`MAX_CONSECUTIVE_UNIT_FAILURES = 5`（`:512`），`:531` 发出 `COMPILE_UNIT_FAILURES` |
| `mod.rs:656-697` / `corpus/store.rs:410-440` / `mod.rs:678-686` / `store.rs:1104-1141` | 成立：`corpus::page_revision`（`mod.rs:656-660`；`corpus/store.rs:410` 按 source_id+页号+page_sha256 精确取页，不静默切当前页）；`provider::prepare_with_source_page`（`mod.rs:678`）；`request_sha = sha256(&prepared.body)`（`:692`）；`store.rs:1127-1129` 保存 request/response/receipt SHA |
| `mod.rs:869-904` / `store.rs:1360-1417` 接收与提交重验 | 成立：重验路径再次调用 `super::provider::prepare_with_source_page`（`store.rs:1393`，落在 1360–1417 内）；`mod.rs:889` 为接收侧调用 |
| `provider.rs:116-132` live/test 门 | 成立：`:122` `!(256..=24000).contains(&max_chunk_bytes)`、`:124` `max_output_tokens > 8192`、`:126` `request_timeout_ms > 60000` |
| `extraction_api_config.rs:346-380` 已保存配置门 | 成立：`validate`（`:346-384`），`:378` `!(16..=8192)`、`:379` `!(1..=60000)` |
| `provider.rs:160-217` v6 缺固定页 → `COMPILE_EVIDENCE` | 成立：`prepare_with_source_page` 起于 `:160`；`:197` 错误「编号证据请求必须使用固定来源页。」；`:198` `indexed_anchors::build(unit, page)?` |
| `provider.rs:227-240` 构造 `source_lines` | 成立：`:228-235` 构造 `[index+1, anchor.text, (bbox)]` |
| `provider.rs:347-376` 最终仍跑 `verify_quotes` | 成立：`:367` `precise_evidence::verify_quotes(&mut candidates.evidence, &prepared.units)?` |
| `indexed_anchors.rs` 常量与函数 | 成立：`MAX_ANCHOR_BYTES = 128`（`:5`）、`MAX_SPAN_ANCHORS = 4`（`:6`）、`MAX_SPAN_BYTES = 384`（`:7`）；`build`（`:23-99`）；`span`（`:104-154`）；`aligned_regions`（`:156-212`）；`align_regions`（`:170`）；`region_bbox`（`:215-237`） |
| `compact_evidence.rs` 结构 | `INDEXED_INSTRUCTION`（`:25-28`，**是提示词不是 schema**）；`schema()`（`:67-121`）；`indexed_schema()`（`:123-133`，required `:126`、properties `:127-131`）；`expand_indexed`（`:166-200`，`:180` 调 `indexed_anchors::span`）；`parse`（`:202-209`）；`request_id` 绑定（`:222-224`）；唯一固定单元与字节边界（`:225-239`）；应用映射（`:240-298`） |
| `workbench.rs:325-339` / `847-884` | 成立：`compile_create_scoped`（`:325-341`）传入 `compile_config(ledger, provider)`；`compile_config`（`:847-885`）local 分支 `:854-867`、live 分支 `:869-884`，两者 `max_chunk_bytes 6000` / `max_output_tokens 8192` / `request_timeout_ms 60000` / `request_strategy_version None` |
| `workbench.rs:1366-1412` / `1460-1511` 桌面断言 | 成立：`:1379-1380` 与 `:1409-1412` 断言 8192/60000/strategy None；`:1462`、`:1489` 为 launcher/ledger 路径保护测试（`:1515` 为下一测试起点） |
| `indexed_tests.rs:13-27` 的 2048 synthetic 配置 | 成立：`fn config`（`:13-27`）`max_chunk_bytes: 2048`（`:23`）、`max_output_tokens: 1024`、`request_timeout_ms: 1000`、`transport_mode local_http_test` |
| `mod.rs:331-374,575-581` `max_chunk_bytes` 传入 `chunks` | 成立但区间不完整：`fn chunks` 实际为 `:308-386`，调用点 `:575-581`（`:579` 传 `config.max_chunk_bytes`）。正文未写 `:308`（见 P1-1） |
| `offline-failure-audit.json` 共 175 行、attempts 顺序 34/38/37/35/36 | 成立 |
| `doc/validation/B19-T02.md:3-15,65-81` 的 100 confirmed / 25 failed | 成立：第 3 行记录 v6 整章首轮 125 单元、确认 100、失败 25、413 未核验原子、678 条证据；第 65–81 行为「v6 真实整章运行与独立评测」 |
| `dev-log/tasks.json:5717-5721` B19-T03 `in_progress` | 成立（`b2c18ff` 版本第 5717–5721 行） |
| `B19-T03_EXECUTION_20261209_DIESW.md:18-25` 依赖 | 成立：该文件 40 行，第 18–25 行为「后续按依赖执行」的六条（实现与审查 / 真实闭环 / 一致导出 / 双版阅读 / 安装生命周期 / 收尾） |
| `worker.py` 行尾物化 | 成立：工作树 43,932 B / `0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc`（842 CRLF、0 裸 LF）；`git show ee34d41:` 与 `git show 917332b:` blob 均为 43,090 B / `a20b3b7ab9fd22a5aeabe406b2172ef62dd026d2acf6e8cde7c3205d9be250a5`；CRLF→LF 后恰为该值；`git check-attr -a` 为 `text: set`、`eol: lf`；该文件 `git status`/`git diff` 为空 |

## 6. 问题清单

### P0（阻断）：无

未发现任何会导致诊断结论错误、原始证据失真或把未验收项写成已通过的 P0 级问题。

### P1（需修正，均只涉及被审报告正文文字）

**P1-1：第 7 节声称的正文修订并未落到正文。** 按正文（第 1–162 行）与第 7 节（第 163–191 行）分别计数：
`388-430` 正文 0 次 / 第 7 节 2 次；`104-154` 正文 0 次 / 第 7 节 1 次；`:166-200` 正文 0 次 / 第 7 节 2 次；`:240-298` 正文 0 次 / 第 7 节 1 次；
`mod.rs:308` 正文 0 次 / 第 7 节 1 次；`INDEXED_INSTRUCTION` 正文 0 次 / 第 7 节 1 次；`不可互换` 正文 0 次 / 第 7 节 1 次；`548e53fa` 正文 0 次 / 第 7 节 1 次。
因此：

- 正文第 131 行仍写 `extraction_api_transport.rs:388-441`（正确为 `388-430`）。
- 正文第 110 行仍写 `compact_evidence.rs:25-28` 为 evidence schema 位置（实为 `INDEXED_INSTRUCTION` 提示词），并仍写 `:166-199`（实为 `:166-200`）与 `:237-298`（映射主体为 `:240-298`）。
- 正文第 110 行仍写 `indexed_anchors.rs:105-153`（`span` 实为 `:104-154`）。
- 正文第 111 行仍只写 `production_compile/mod.rs:331-374,575-581`，未补注 `chunks(` 实际起于 `:308`。
- 第 7 节 P2-F 行称「已在正文补注 `page_sha256` 与 `sha256(page.text)` 不可互换（34 页 `e087d2b7…` 对正文 `548e53fa…`）」，但正文（含第 2.1 节）没有该补注。

这些只影响行号定位与自述一致性，不改变任何核心结论或原始证据；但第 7 节以「本版实际修订」的口吻描述了正文并未发生的修改，会误导后续执行代理。

**P1-2：第 1.3(c) 节末尾出现两条错位的重复建议 bullet。** 正文第 85、86 行（位于「`unit_text_in_request: false` 是假阴性」小节内、`## 2.` 之前）
是第 4 节 P1 建议（第 137、138 行）的副本：第 86 行与第 138 行逐字节相同；第 85 行与第 137 行仅定位数字不同
（`provider.rs:124,126` 对 `provider.rs:125-126`；`extraction_api_config.rs:378-379` 对 `extraction_api_config.rs:377-380`）。
这是恢复第 2–4 节时的拼接残留，把「后续建议」放进了「原始证据归因」小节。

**P1-3：第 7 节引用的两份审查报告指纹与提交对象不一致。** `B19-T03-indexed-timeout-diagnosis-review-20261209.md` 在 `b2c18ff` 的提交对象为
30,092 B / `09dcaf355bbb184ec5ea3c8cf19960df595466c1b3a04df0dd68e6f68ef551ec`；报告引用的是 30,093 B / `1f1d21ec6498ebd6a40fb24a774b9af4951e539066824f6ef0157be31fb1ae38`，
该值只在「提交对象 + 1 个结尾换行」时成立。`B19-T03-indexed-timeout-diagnosis-rereview-20261209.md` 同理：提交对象为 30,908 B / `0b0054ad8be5b277091adbaa29f62028f57a705a78692bf6b6f08d0494f35143`，
报告引用 30,909 B / `831105c77397a90627ff4097a2a2393f6448f7576230852f1ee50877ee191561`（同为 +LF 口径）。两份文件的工作树副本与提交对象逐字节相同。
报告应写明所引指纹为「+结尾换行」口径，否则按提交对象重算会判为不一致。

### P2（建议修正）

**P2-1：`reasoning_effort` 的分支描述不准确。** 第 13 行与第 115 行把 `reasoning_effort: "none"` 写成 live 独有；`workbench.rs`（`ee34d41`）的 `compile_config` 在
local 分支（`:859`）与 live 分支（`:876`）**都**设置 `reasoning_effort: Some("none".into())`。

**P2-2：第 4 节标题已过期。** 标题仍为「最小实现与离线测试建议（尚未实施）」，而第 2、3 节与最短结论已标注 `424aaa1` 后续实现。
标注方式本身是正确的时间分层（见第 2 节），但标题应改为「原诊断基线时的建议；`424aaa1` 已部分实施」之类，以避免与正文标注冲突。

**P2-3：第 7 节所述复审对象的可复现性需注明。** 复审报告审查的是 24,027 B / 137 行 / `dc415252be79d411a6209ecb0b907ffd1de3a5c185f2c64717c26a1dc1ddf07e` 的**未提交工作树版本**；
该对象不在本仓库任何提交中（`424aaa1` 为 24,863 B）。报告引用该指纹时应注明其为未提交对象。

## 7. 判定

### GO（附 P1 修订要求；无 P0 阻断）

**理由。**

1. 固定提交对象的字节、SHA256、行数与派发值完全一致，且工作树同名文件与提交对象逐字节相同；审查对象未受工作树后续变化影响。
2. 第 2–4 节确实恢复，且与原始诊断版本（`71154b9`/`9985826`，27,393 B / `91f7852f…`）逐字节相同，仅 1 行追加了 `424aaa1` 的后续标注；
   超时/引文/预算/策略/生产 prepare 路径与未验收边界全部保留。
3. 后续标注未把实现倒写成原诊断证据：4 处 `424aaa1` 引用均显式区分「原诊断基线」与「后续」，并保留「不证明真实模型或安装版闭环」等否定性边界。
4. P0-A 已解决：`read_http_response` 全树不存在，超时路径 `send`/`EXTRACT_TIMEOUT`/deadline 轮询定位全部成立。
5. P0-B 已解决：编码矩阵与引号边界（双层 dumps 剥离最外层引号 5/5 命中、保留引号 5/5 不命中、内层外层表示 5/5 命中、ASCII 外层仅 35 页命中）全部逐字节复现，
   且有解析后 SHA 与切片两条不依赖字节搜索的独立证据。
6. 原始 run 证据自洽：5/5 请求/响应 SHA 与 receipt、离线清单三方一致；34/35 为 0 B 的 `EXTRACT_TIMEOUT`，36–38 为 HTTP 200 + `finish=stop`；
   五页身份/region 统计 5/5 一致；八条失败引文的字节数、SHA、四级计数、覆盖率、插入文字与 `wrong_unit=0` 全部一致；策略版本为 3 而非 6。
7. 源码定位除第 6 节 P1-1 列出的几处残留外全部成立；`store.rs:31` 的 attempt 上限、`model.rs` 的 1–6 常量与缺省归一化、
   `provider.rs`/`extraction_api_config.rs` 的 60s 与 8192 硬门、`workbench.rs` 的桌面取值与断言范围均经逐行复核成立。
8. 报告未把 live v6 或真实页离线测试夸大为真实模型、科学质量或安装版通过：第 7、14、102、131、145、156–161 行均保留否定性限定；
   `27/27` 只被表述为「仅证明离线协议行为」；第 6 节仍列出未执行真实 `prepare_with_source_page`、无真实 v6 run、无时延分布等缺口。
9. 审计声明与恢复章节相容：第 7 节明确「本版只修正报告正文中的事实表述与源码/JSON 定位，未改动任何原始证据、原始请求/响应指纹或核心诊断结论」，
   与第 2–4 节相对 `9985826` 的实际 diff 一致（除 P1-1、P1-2 所述残留）。

**放行条件（仅需改写被审报告正文文字，不涉及产品源码、账本或任何原始证据）。**

1. 把第 7 节声称的正文修订真正落到正文：第 131 行 `388-441` → `388-430`；第 110 行 `:25-28` 改述为 `INDEXED_INSTRUCTION` 提示词并改用 `:123-133`（required `:126`、properties `:127-131`）、
   `:166-199` → `:166-200`、`:237-298` → `:240-298`（保留 `:237-239` 说明）、`indexed_anchors.rs:105-153` → `:104-154`；第 111 行补注 `chunks(` 起于 `mod.rs:308`；
   在第 2.1 节补注 `page_sha256` 与 `sha256(page.text)` 不可互换（34 页 `e087d2b7…` 对正文 `548e53fa…`）。
2. 删除正文第 85、86 行错位重复的两条建议 bullet（保留第 137、138 行）。
3. 第 7 节注明两份审查报告指纹为「提交对象 + 结尾换行」口径，并注明复审对象 24,027 B / `dc415252…` 为未提交版本。
4. （P2）修正 `reasoning_effort` 的分支描述；更新第 4 节标题以反映 `424aaa1` 已部分实施。

以上修订完成前，本报告的核心诊断结论、原始证据与未验收边界可直接采信；但**不得**把被审报告当作「正文已按第 7 节完成修订」的版本使用。

## 8. 阻断项

无 P0 阻断项。唯一需要注意的是：本终审只覆盖固定提交 `b2c18ff` 的报告对象，**不构成** B19-T03 任何实现、真实 live 运行、科学质量、
一致导出、阅读或安装生命周期的验收；账本中 B19-T03 仍为 `in_progress`。

## 9. 未核实项（本轮未能独立确认）

- 报告第 1.3(a) 节给出的 `ev_1` 单元侧换行下标 `[66, 144]`（与 quote 侧 `[66, 149]` 对照）：本轮在页 36 单元文本字符区间 470–690 内实测换行位于 `[545, 623]`，
  与报告所印下标不在同一偏移基准上，未能独立确认该组下标。`tmp_evidence_16` 的单元侧换行同理未确认。
- 第 7 节所述独立复审与前次审查自身的复跑命令与结果（CLI 27/27、桌面 20/20、`cargo fmt`）本轮未复跑，按派发要求不重复已通过的离线测试。
- 原始诊断中「25 passed / 974 filtered」的隔离 target 实跑在今天是否仍可复现，本轮未重跑。
- 复审对象 24,027 B / `dc415252be79d411a6209ecb0b907ffd1de3a5c185f2c64717c26a1dc1ddf07e` 为未提交工作树版本，不在本仓库历史中，无法从提交对象重算。
- 安装/运行路径实际执行的是 `worker.py` 的 LF 还是 CRLF 字节形式，本轮未核实（报告亦已标为未核实）。
- 真实 v6 live 行为：时延分布、`finish`/`usage`、编号合规率、召回与准确保留，均无证据。
- 科学质量、Windows 原生、安装/卸载/重装、暂停/恢复、七类只读查询、一致导出、双版 Obsidian 阅读，均未验收。
- `compile.sqlite` 的配置门与桌面配置门本轮未做 SQLite 侧独立查询（报告第 5 节相关行未复算）。

## 10. 本轮未做的事

未修改被审报告、产品源码、账本或其他报告；未发起真实模型或网络请求；未启动、恢复、重试或导出旧 run；未执行安装/卸载；
未 commit/push；未调用 OpenViking；未写入任何生产 Vault；未重跑已通过的离线测试。
