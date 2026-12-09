# B19-T03 诊断修订报告 独立复审（2026-12-09）

复审代理：`b19-review-resume`（task-8）。本文件是复审交付；本轮只写这一个文件，未改诊断报告、产品源码、账本，未 commit/push，未发起真实模型或网络请求，未调用 OV。

## 0. 复审对象与指纹（已实际重算）

| 项 | 值 | 复核 |
| --- | --- | --- |
| 复审对象 | `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md` | 工作树版本，**未提交**（`git status` 显示 M） |
| 字节 / 行 | 24,027 / 137 | `wc -c` = 24027、`wc -l` = 137，一致 |
| SHA256 | `dc415252be79d411a6209ecb0b907ffd1de3a5c185f2c64717c26a1dc1ddf07e` | 与派发值一致 |
| 前一版（提交 71154b9） | 27,393 B / 172 行 / `91f7852fe937a0352ebbca060b49ec1a4f62da3eefc9afe51084618817d88415` | 本轮不审该版 |
| 前次审查报告 | 30,093 B / `1f1d21ec6498ebd6a40fb24a774b9af4951e539066824f6ef0157be31fb1ae38` | 本轮**不沿用其结论**，逐项重算 |
| 权威树 | `/home/lyinn/project/Noetome-mainline`，HEAD `9985826146a0baf90364b47a09050c4d452a42ad` | 报告正文声称在 `ee34d412230e90df3b59344b5edae88f7b22aef5` 上只读检查 |

**范围差异说明。** 报告正文第 5、92 行声称 HEAD 为 `ee34d41…`，当前工作树 HEAD 是 `9985826…`（`ee34d41` 的后代，仅多 `71154b9` 与 `9985826` 两个文档提交）。本轮所有源码定位均以 `git show ee34d41:<path>` 复核（与报告口径一致）。这不是错误，但报告应说明所引 HEAD 与当前 HEAD 的关系（见 P2-R3）。

## 1. 原 P0-A / P0-B 是否解决

### 1.1 P0-A：已解决

原问题：第 95 行引用仓库中不存在的 `read_http_response` 及行范围 `44-98`。

修订后第 119 行改为：`extraction_api_transport.rs:23` 的 `send`（文件共 579 行，全树源码无 `read_http_response`），`:68-96` 累积已接收字节，`:105-120` 的 deadline 轮询在 `:109` 与 `:116` 返回 `EXTRACT_TIMEOUT`；测试引用改为 `388-430`。

本轮独立复核（`git show ee34d41:crates/noetome-cli/src/extraction_api_transport.rs` 配合 `nl -ba`）：

| 断言 | 实测 | 结论 |
| --- | --- | --- |
| 文件共 579 行 | `wc -l` = 579 | 成立 |
| 全树无 `read_http_response` | `git grep -n read_http_response` **只命中报告自身第 119 行**，源码 0 命中 | 成立，源码确无此函数 |
| `send` 在第 23 行 | 第 23 行起为该文件公开入口 | 成立 |
| `:68-96` 累积已接收字节 | 第 80–93 行 `while let Some(chunk) = response.chunk()` 累积 `result.body`；第 94–96 行注释「Normal EOF proves HTTP framing is complete」并置 `result.complete = true` | 成立，语义相符 |
| `:109` / `:116` 返回 `EXTRACT_TIMEOUT` | `grep -n EXTRACT_TIMEOUT` = **109**、**116**（另有测试断言 341、421、519） | 成立，精确 |
| `:105-120` deadline 轮询 | 105 `pin!(network)`、107 `poll_fn`、108 `if start.elapsed() >= timeout`、118–121 重置 5ms tick | 成立 |
| 测试 `388-430` | 387 `#[test]`、388 `fn timeout_and_cancel_drop_future_and_keep_partial_body()`、429 收尾、**431 起为下一个测试** `truncated_chunked_and_oversize_receipts_fail` | 成立，边界正确（原 `388-441` 确为越界） |

**P0-A 判定：已解决。** 原报告的语义（超时保留部分字节）在 `:105-120` 与测试 `388-430` 上成立，标识符与行号现已全部可定位。

### 1.2 P0-B：主代理给出的编码口径与数值成立，但修订版自身留下两处反向表述

#### 1.2.1 主代理声称的数值：本轮全部精确复现

报告第 83 行称 `json.dumps(inner, ensure_ascii=False).encode()` 在 5/5 raw 中完整命中，长度 6805/6807/8181/7302/7676；改用外层 `ensure_ascii=True` 后仅 35 页命中。

本轮独立复现（此处 `inner` 按报告第 82 行定义为 `outer["messages"][1]["content"]`，即**内层 JSON 字符串本身**，再由 `json.dumps` 做外层字符串表示）：

| 页 | `dumps(inner, utf8)` 长度 | in raw | `dumps(inner, ascii)` 长度 | in raw |
| ---: | ---: | --- | ---: | --- |
| 34 | **6805** | **True** | 6808 | False |
| 35 | **6807** | **True** | 6807 | **True** |
| 36 | **8181** | **True** | 8184 | False |
| 37 | **7302** | **True** | 7320 | False |
| 38 | **7676** | **True** | 7709 | False |

**5/5 长度与报告逐字节一致，5/5 命中为真，外层 ASCII 仅 35 页命中 —— 报告第 83 行完全成立。**

报告第 82 行给出的 `json.dumps(text, ensure_ascii=False)` 字节数 2261/2309/3610/2718/3107 本轮亦逐字节复现（34–38 页），且 5/5 确实不在 raw 中。

报告第 84 行的更强证据（解析 inner 后 `sha256(text)` 与清单 `unit_text_sha256` 5/5 一致、且 `page.text[start:end] == text` 5/5 成立）本轮独立复现，全部为真。

#### 1.2.2 修订版新增的两处反向 / 不准确表述（本轮新发现）

**(1) 第 82 行称「对 `text` 自身做单层或双层 `json.dumps` 后做朴素子串匹配不是可靠判定」；第 83 行称「不宣称单元文本双层编码字面子串命中」。其中「双层」部分与实测相反。**

本轮实测：把 `text` 做**双层** `json.dumps`（内层 `ensure_ascii=False`，外层 `ensure_ascii=False`）并**剥离最外层引号**后，在 5/5 raw 中**完整命中**：

| 页 | 双层剥离形式长度 | in raw | 未剥离（带最外层引号）长度 | in raw |
| ---: | ---: | --- | ---: | --- |
| 34 | 2324 | **True** | 2326 | False |
| 35 | 2346 | **True** | 2348 | False |
| 36 | 3695 | **True** | 3697 | False |
| 37 | 2821 | **True** | 2823 | False |
| 38 | 3195 | **True** | 3197 | False |

即：**「双层转义的单元文本」在 5/5 上确实是 raw 的字节级子串**，只是必须按 JSON 字符串在文件中的实际书写形式（外层带引号、内层转义）剥离最外层引号后比较。报告第 83 行「不宣称单元文本双层编码字面子串命中」这一**否定性表述与实测不符**。

**(2) 本轮同时确认前次审查的 P0-B 数值并非错误。** 派发指令提示「不要沿用你此前可能错误的编码字节数」，本轮复核结果为：前次审查给出的 5/5 命中结论与字节数（2324/2346/3695/2821/3195）**真实可复现**，其不精确之处仅在于行文未说明需剥离最外层引号，并把另一变体（内层 UTF-8 / 外层 ASCII 的最长前缀 34: 92/2327、36: 2006/3698、37: 1472/2839、38: 385/3228）误称为「双层转义」的代表值。

因此本轮结论是：**两份报告在此处各有不精确，但修订版把一个真实成立的命中说成「不是可靠判定 / 不宣称命中」，属于本轮新发现的问题。**

**影响评估。** 这不改变任何诊断结论（单元文本完整在线上请求中、`unit_text_in_request: false` 是假阴性 —— 已由 SHA 与切片两条独立路径证实），也不改变任何建议动作。但用「不是可靠判定」回避一个可完整复现的事实，会误导后续执行代理认为双层路径不可复现。

### 1.3 P1-C / P1-D / P2-E / P2-F / P2-G 修订情况

| 项 | 原问题 | 修订版 | 本轮独立复核 |
| --- | --- | --- | --- |
| P1-C | 引用 `offline-failure-audit.json:1-273`（实为 175 行） | 第 34、121 行改为「整个文件共 175 行」，并说明 `attempts` 数组实际顺序为页 **34、38、37、35、36**，不按行号定位 | `wc -l` = **175**；解析 `attempts` 的 `page` 顺序实测正是 `[34, 38, 37, 35, 36]`。**已解决** |
| P1-D | 引用 `precise_evidence.rs:19-68` 与 `70-91`（文件 89 行） | 第 38、122 行改为 `:31-89` 的 `verify_quotes`，逐段标注 `:43-52`、`:53-59`、`:66`、`:69-72`、`:73-77`、`:81-84`、`:86` | 文件 **89** 行；`verify_quotes` 起于 **31**、收于 **89**；43–52 半开区间校验、53–59 字符边界、66 `supplied == quote`、69–72 `find(quote)`、73–77 重叠检测（74 前进一个字符、75 `contains`）、81–84 绝对偏移、86 `sha256(excerpt.as_bytes())`。**全部逐行成立，已解决** |
| （附加） | 前次审查称唯一性判定在 `42-58`、`find(quote)` 在 44、`sha256` 在 59 | 第 125 行明确「审查报告自身给出的 `precise_evidence` `42-58` 不准确，未采纳」 | **本轮确认前次审查这组行号确实错误**（真实为 `find` 在 71、`contains` 在 75、`sha256` 在 86）。修订版拒绝采纳是正确的。**此项修订方向正确** |
| P2-E | 未指出交接文档引用的 `mod.rs:347-365` 也是过期位置 | 第 123 行补注真实 `chunks(` 在 `mod.rs:308`、调用点 `mod.rs:575-581` | `chunks(` 实测在 **308**；调用点实测为 **575**（`let (units, boundary_issues) = chunks(`），第 **579** 行为 `config.max_chunk_bytes` 实参。`575-581` 覆盖调用与实参，**可接受** |
| P2-F | 未说明 `page_sha256` 不等于 `sha256(page.text)` | 第 124 行补注两者不可互换（34 页 `e087d2b7…` 对正文 `548e53fa…`） | 34 页 `page_sha256` = `e087d2b7…`、正文 SHA = `548e53fa…`，确不相等；5/5 `unit.page_sha256 == page.page_sha256`、正文 SHA 等于 `excerpt_sha256`。**已解决** |
| P2-G | `span` 差 1 行、测试 `388-441` 越界 | 第 125 行 `span` 保持 `indexed_anchors.rs:104-154`，测试改 `388-430` | `span(` 起于 **104**；测试边界已见 P0-A 表。**已解决** |

### 1.4 修订版新增的 `compact_evidence.rs` 定位（第 126–134 行）：本轮逐行复核

第 126 行正确指出：原报告把 `compact_evidence.rs:25-28` 当作 evidence schema 位置是错的。本轮复核：第 25–28 行确为 `pub(super) const INDEXED_INSTRUCTION: &str = r#"…"#` 的 v6 提示词正文（要求 `source_lines` 编号、`first/last` 含端点、每段最多四个连续编号 / 384 字节、禁止输出 quote / 偏移 / 摘要），**不是 schema**。

修订版给出的其余定位（文件共 **299** 行）：

| 修订版断言 | 实测 | 结论 |
| --- | --- | --- |
| `schema()` 起于 67、收于 121 | `fn schema()` 起于 **67** | 起点成立 |
| 基础 evidence 为 `:86-98` | 第 86–92 行起 `"evidence": { "type": "array", "minItems": 1, "maxItems": MAX_ENTITIES, "items": {…` | 落在该区间内 |
| `indexed_schema()` 起于 123，`:132` 返回 `value`，`:133` 收尾 | `fn indexed_schema()` 起于 **123** | 起点成立 |
| `expand_indexed` 在 `:166-200`，编号切片 `:166-187`、恢复 `:187-197`、`:198-200` 收尾 | `fn expand_indexed(` 起于 **166** | 起点成立；子区间本轮未逐行展开 |
| `parse` 在 `:202-209` | `fn parse<E: serde::de::DeserializeOwned>(…)` 起于 **202** | 成立 |
| `request_id` 绑定 `:222-224` | 第 222–224 行 `if compact.request_id != request_id { return Err(…COMPILE_BINDING…) }` | 精确 |
| 唯一固定单元与字节边界 `:225-239` | 第 225–230 行 `let [unit] = units else {…}`、231–239 行 `unit_id.is_empty() || start_byte >= end_byte || end_byte - start_byte != text.len()` | 精确 |
| 应用映射 `:237-298`（主体 `:240-298`） | 第 240 行起 `evidence_count` 折叠、244 `MAX_ENTITIES` 校验、248 `let mut candidates = ApiCandidates {`、297 循环收尾、298 `Ok(candidates)`、299 `}` | `:237-298` 作为外包区间可接受，主体 `:240-298` 精确 |

**compact_evidence.rs 定位成立**（文件 299 行；`fn` 定义位置：schema 67、indexed_schema 123、expand 137、expand_indexed 166、parse 202、expand_with 211）。

### 1.5 修订版新增的配置门定位（第 85 行）

| 断言 | 实测 | 结论 |
| --- | --- | --- |
| `provider.rs:125-126` | 125 `config.request_timeout_ms == 0`、**126** `(!local && config.request_timeout_ms > 60000)`；**124** 为 `(!local && config.max_output_tokens > 8192)` | 区间覆盖 60s 门；8192 门在 124（区间外） |
| `extraction_api_config.rs:377-380` | **378** `!(16..=8192).contains(&l.max_output_tokens)`、**379** `!(1..=60000).contains(&l.timeout_ms)`；377 为 `max_response_bytes`、380 为 `budget.max_requests > 1` | 区间覆盖两道门 |

**可接受**，但更精确的写法是 `provider.rs:124,126` 与 `extraction_api_config.rs:378-379`。属 P2 级表述精度，不阻塞。

## 2. 本轮独立重算的原始证据（不采信任何一方自述）

### 2.1 attempt 字节 / SHA256（5/5）

| 页 | request_id | request-body.json | response.bin | receipt.json |
| ---: | --- | --- | --- | --- |
| 34 | `099c6f42-2cee-48e0-b37c-f5ae910da352` | 10,626 B / `3baf9a8fffccee51a917a2c67fe40c8d2f5950342a693b68317d111499abb13b` | 0 B / `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | 345 B / `d467919bf2898097359329340918a2449465134bb4ca7f2d2c9a07902909215b` |
| 35 | `b91989f9-2a4a-4fc2-85b0-081d007bceb3` | 10,628 B / `b68f06c253b01e69dbc00d1e6e3a34aca3528503f6c453cbf443b2e81e734b5f` | 0 B / `e3b0c442…` | 345 B / `4f7415e7c8c4d821da2b85f5325b83678477b3ac24d9daf85fabcfa11be41a16` |
| 36 | `d18af6f2-6320-4283-afa6-53e0ba7783cb` | 12,002 B / `aa50dc3bc239304b5198e93e2c67592e18451026a4cc97c46426c5879c3ee9c1` | 14,642 B / `2d26dbdbec943e450b35854cba8040ec10ccee5803109874c689bfb7f7db4b4a` | 334 B / `f16ef7974d82e2c593a1d1f64790d4db42e8dc5633044f772aa26a132eb96b13` |
| 37 | `35107420-2d67-4de5-9dbb-5715089e5896` | 11,123 B / `91f7e98430a488bdab425916408d97f3802c3d8fb8ecf627118a5b2b0e5d86fd` | 14,998 B / `18261a451e8988d0d0f0df401b30ab4b727e0cac33a60c7159391be972062385` | 334 B / `a0817712d2731aa5226a2df333c228f083bb33f965673cb6a6d2701ed445a31b` |
| 38 | `1278dd8d-6398-4f0b-8775-aa4a9c295dd2` | 11,497 B / `cae81459d7c7e6ac87af48a28623a2f48bb808d28180140625b23f57bcbaa2c9` | 14,290 B / `9882e8c8b9289adfec55470601f57d5810de0bc33dd945af93fef9b4940d5929` | 334 B / `61a8b1731172536fc846dfcfd18ff2db39e6143f9d391ec4b11dfd71d000e8d7` |

5/5 与 `offline-failure-audit.json` 精确一致。34/35 `EXTRACT_TIMEOUT`（`status:null`、`network_attempts:1`、`complete:false`、0 B）；36/37/38 HTTP 200 / `finish_reason=stop` / `complete:true`。报告第 28–32 行分类表成立。

### 2.2 unit 文本身份（5/5 SHA + 5/5 切片）

p34 `548e53fa2a8be0361ad42cdb70e0723f5f561cb012a10179f02fcecb9b8c3fc0`；p35 `7de4f0e7d617d2158344fda1b7cc701fd37bff5a43a21d23bde23efb702a62f5`；p36 `eb063e57084b09f7e909053401b82b70ed0d6b3f9b0797f074d9c7fbd369741a`；p37 `03cc40e8523080a2542709c5e94b7dd19895130ec3b4a4cb24fefbe6d05ca36a`；p38 `128738b1cdbd654288bd7e15dd413aeaf0348f456a0cbe7edc18b0c98edf67f8`。5/5 与清单 `unit_text_sha256` 一致，5/5 `page.text[start:end] == unit.text`。报告第 84、97 行成立。

### 2.3 编码矩阵（本轮完整）

| 页 | text 字面 | text 单层 UTF-8 | text 单层 ASCII | text 双层剥离 | text 双层未剥离 | inner 字符串外层 UTF-8 | inner 字符串外层 ASCII |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 34 | 否 | 否(2261) | 否(2264) | **是(2324)** | 否(2326) | **是(6805)** | 否(6808) |
| 35 | 否 | 否(2309) | 否(2309) | **是(2346)** | 否(2348) | **是(6807)** | **是(6807)** |
| 36 | 否 | 否(3610) | 否(3613) | **是(3695)** | 否(3697) | **是(8181)** | 否(8184) |
| 37 | 否 | 否(2718) | 否(2736) | **是(2821)** | 否(2823) | **是(7302)** | 否(7320) |
| 38 | 否 | 否(3107) | 否(3140) | **是(3195)** | 否(3197) | **是(7676)** | 否(7709) |

补充：按**对象**（而非字符串）序列化 `inner` 时，`json.dumps(obj, ensure_ascii=False, separators=(逗号,冒号))` 的 5/5 长度仅 6142/6172/7496/6599/6988，**均不在 raw 中**；加外层字符串化并剥离引号后为 6803/6805/8179/7300/7674（5/5 命中）。报告第 83 行的 6805/6807/8181/7302/7676 对应「`inner` 为字符串、不剥离最外层引号」的写法，本轮确认该写法 5/5 命中且长度精确一致。

### 2.4 八条失败引文（四级计数 + 跨页 + 覆盖）

| 页 / id | quote 字节 / SHA256 | exact | ws | 断词 | NFKC | 跨页 | 归一化覆盖 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| 36 / `ev_1` | 197 / `c11fba39ff7468853570e97e3b6b2406a0b63a705c45a64b699ca0b2ae51f639` | 0 | **1** | 1 | 1 | `[36]` | 197/197 |
| 36 / `ev_11` | 117 / `88d19025c08cc9b306c8486d91059876047272ae21143b2ffd3d00038f941d05` | 0 | 0 | 0 | 0 | 无 | 117/117 |
| 36 / `ev_16` | 193 / `f9d762d1aa91d772dea2d06adc51a95482b60c6662d0d17cded9f1a6c518fd8e` | 0 | 0 | 0 | 0 | 无 | 193/193 |
| 37 / `tmp_evidence_16` | 63 / `8b0c7b41a2fe00b579b57349351748e004dc6a3a63934e64d2c754e755baf239` | 0 | **1** | 1 | 1 | `[37]` | 63/63 |
| 37 / `tmp_evidence_17` | 229 / `5a444396228f9d064d9e2810acf530a266bfc3f73db691bc499008015f260eb7` | 0 | 0 | 0 | 0 | 无 | 227/227 |
| 38 / `e6` | 260 / `0b64aa9707707784140c249da5d4b08b2aad574538099eb10ec952d3e4dce07d` | 0 | 0 | 0 | 0 | 无 | 260/260 |
| 38 / `e12` | 150 / `43b5e5d91a3cc69ee7851dae188b7be2b0aefe559ddb89c03bc68549916f5335` | 0 | 0 | 0 | 0 | 无 | 150/150 |
| 38 / `e14` | 121 / `5dbbb6618a18e3fca62c35fde9f9d23b804369c2b79d632d58b57d4c753283fd` | 0 | 0 | 0 | 0 | 无 | 121/121 |

跨页 exact 全空；ws / NFKC 只落本页 36/37；三页 `wrong_unit=0`。插入文字归一化偏移与报告第 68–73 行逐项一致（`ev_11` `BACTERIA EUKARYA ARCHAEA ` `[2226:2251]`；`ev_16` `[3279:3337]` + `[3404:3461]`；`tmp_evidence_17` `– – – ` `[2572:2578]`；`e6` `[845:899]`；`e12` ` A T` `[2459:2463]` + `G C ` `[2537:2541]`；`e14` `[2768:2808]` + `[2883:2923]`）。**报告第 40–75 行全部成立。**

### 2.5 换行位置（报告第 49–60 行）

- 36 页 `ev_1`：quote 换行下标 `[66,149]`；单元段字符 479–676、197 B、SHA256 `26acd04d83b772d0d719f96f382ae37b3b7861b9db217e2ae5b50accca8b6877`、换行 `[66,144]`；首个差异在偏移 144（单元为换行符、quote 为空格）；`oxy-` 后接换行再接 `gen` 两处完全一致。**报告第 49–52 行逐字成立，含「不得描述为把断词连字符改写」的纠偏。**
- 37 页 `tmp_evidence_16`：quote 换行 `[15]`；单元段 2263–2326、63 B、SHA256 `c4c803c304733a24fc2577b1a85cb11fa142c05ab8155562b8d18a7fd10fb594`、段内换行为空。**报告第 56–60 行逐字成立。**

### 2.6 `worker.py`（报告第 99、107 行）

工作树 43,932 B / `0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc`（842 CRLF、0 裸 LF）；CRLF 转 LF 后 43,090 B / `a20b3b7ab9fd22a5aeabe406b2172ef62dd026d2acf6e8cde7c3205d9be250a5`；blob id（HEAD 与 `917332b`）均 `474b666a6666bed3e3af0fd0c134820d0d83da51`；`git show HEAD`、`917332b`、`ee34d41` 三处的 SHA256 均 `a20b3b7a…`；`git status --porcelain` 与 `git diff` 为空；`git check-attr -a` 为 `text: set` / `eol: lf`。离线清单与 `pages-34-56.json` 内 23 处 `adapter_sha256` 均 `a20b3b7a…`。**报告第 99、107 行全部成立，且其「未核实安装运行路径执行哪种字节形式」的边界声明诚实。**

### 2.7 编译配置与门（报告第 13、21、22、85 行）

`runs.config_json`：`request_strategy_version=3`、`request_timeout_ms=60000`、`max_output_tokens=8192`、`max_chunk_bytes=6000`、`reasoning_effort="none"`、`transport_mode="live"`、`model=DeepSeek-Flash`；`config_sha256` = `0cf04799f98f95c535f59c9349adc65817da75b951539a13e9c19d296ae63525`。`status.json`：`request_strategy_version=3`、`status=failed`、`stage=extracting`、`units_total=23`、`units_confirmed=0`、`units_failed=5`、`concepts=atoms=evidence=0`、`physical_pages=1227`、`out_of_scope_pages=1204`、`scientific_quality=not_run`、错误 `COMPILE_UNIT_FAILURES`。表计数 attempts 5 / units 23 / pages 23 / issues 95 / evidence 0 / atoms 0 / concepts 0；units `failed` 5 / `pending` 18；issues 按码 `COMPILE_EVIDENCE` 3、`EXTRACT_TIMEOUT` 2。

- `model.rs:50-67` 实测：第 53–54 行 `.request_strategy_version.unwrap_or(LEGACY_REQUEST_STRATEGY)`、56–61 行匹配 LEGACY / PRECISE / ANCHOR / COMPACT / SENTENCE / INDEXED、62–65 行错误 `COMPILE_REQUEST_STRATEGY`「历史缺省配置仅按 v1 解释」。**报告第 21 行成立。**
- `store.rs:31` 实测：SCHEMA 内 `attempt_no INTEGER NOT NULL CHECK(attempt_no BETWEEN 1 AND 2)` 位于第 **31** 行。**报告第 22 行成立。**
- `mod.rs:440-455` 实测：440 `pub fn run(`、448 `if previous.status != "cancelled" && previous.error.is_some()`、449–451 注释「A service/protocol failure closes scheduling until the operator explicitly retries. Reopening alone never clears that stop reason.」、452–454 `drop(_lease); return status(...)`。**报告第 22 行「重开本身不解除」成立。**

### 2.8 真实页 region（报告第 95 行）

34 页 2,198 B / 62 非空 text region / 最长 76；35 页 2,272 / 36 / 95；36 页 3,525 / 84 / 91；37 页 2,615 / 102 / 80；38 页 3,019 / 87 / 92。5/5 非空 region 以换行串接等于 `page.text`，5/5 ordinal 唯一。**报告第 95 行「62/36/84/102/87 非空 text regions；最大 76/95/91/80/92 字节」逐项成立。**

### 2.9 越权 / 不实表述扫描

`rev119` 0、`Kimi` / `kimi` 0、`task-20` 0、`已核验` 0、`验收通过` 0、`确认通过` 0、`Qwen` 0。`已验收`（第 14 行）在否定句中（「25 个 synthetic 测试通过不等于真实页已验收」）；第 115 行明确「仍待独立复审，不构成真实 live 运行证据，也不构成任何实现或验收通过」；第 104–108 行逐条列出未验证边界；第 109 行「B19-T03 尚未完成」。**无越权或不实表述。**

## 3. 问题清单（本轮）

### P1-R1（需修正）：第 82–83 行对「双层编码」可命中性的表述与实测相反

- 第 82 行称「对 `text` 自身做单层或双层 `json.dumps` 后做朴素子串匹配不是可靠判定」，第 83 行称「不宣称单元文本双层编码字面子串命中」。
- 实测：把 `text` 做双层 `json.dumps`（两层 `ensure_ascii=False`）并**剥离最外层引号**后，5/5 在 raw 中完整命中（2324/2346/3695/2821/3195，本轮逐字节复现）。
- 即「双层转义」并非不可命中，只是必须按 JSON 字符串在文件中的实际书写形式比较。把一个真实成立的事实写成「不是可靠判定」会误导后续执行代理以为双层路径不可复现。
- **修正建议**：第 82–83 行改为「字面与单层 `json.dumps(text)` 在 5/5 上均不在 raw 中；双层 `json.dumps(text)` 剥离最外层引号后在 5/5 上完整命中（2324/2346/3695/2821/3195）；`json.dumps(inner, ensure_ascii=False)` 以内层字符串整体作外层表示时 5/5 命中（6805/6807/8181/7302/7676），外层改 `ensure_ascii=True` 后仅 35 页命中」。

### P2-R2（建议修正）：第 120 行对前次审查编码结论的概括不准确

- 第 120 行把前次审查的 P0-B 概括为「独立复审前又发现部分数值口径混淆」。
- 本轮复核：前次审查的 5/5 命中结论与字节数（2324/2346/3695/2821/3195）**真实可复现**，问题只在口径描述（未说明需剥离最外层引号，并把「内层 UTF-8 / 外层 ASCII」变体的最长前缀误称为双层转义代表值）。
- **修正建议**：第 120 行改为「前次审查的双层命中结论与字节数经本轮复现成立，其不精确在于未说明剥离最外层引号，且把另一变体的最长前缀（34: 92/2327、36: 2006/3698、37: 1472/2839、38: 385/3228）误称为双层转义代表值」。

### P2-R3（建议修正）：HEAD 口径未说明

- 第 5、92 行称 HEAD = `ee34d412230e90df3b59344b5edae88f7b22aef5`，当前工作树 HEAD 实为 `9985826146a0baf90364b47a09050c4d452a42ad`（`ee34d41` 的后代，仅多 `71154b9`、`9985826` 两个文档提交）。
- 本轮已确认 `ee34d41` 与 `HEAD` 的相关源文件（`extraction_api_transport.rs`、`precise_evidence.rs`、`compact_evidence.rs`、`mod.rs`、`model.rs`、`provider.rs`、`store.rs`、`indexed_anchors.rs`）内容一致，故所有定位在两个 HEAD 上均成立。
- **修正建议**：第 5 行补一句「`ee34d41` 为当前 HEAD `9985826` 的祖先，两者相关源文件一致」。

### P2-R4（精度）：配置门区间可更精确

- 第 85 行写 `provider.rs:125-126`、`extraction_api_config.rs:377-380`；更精确为 `provider.rs:124,126`（124 是 `max_output_tokens > 8192` 门、126 是 `request_timeout_ms > 60000` 门）与 `extraction_api_config.rs:378-379`。
- 区间已覆盖 60s 门，不构成错误。

### 已确认解决（原 P0 / P1 / P2）

P0-A 已解决（`send`:23、`:68-96`、`:109` / `:116`、测试 `388-430`，全树无 `read_http_response`）；P1-C 已解决（175 行 + 数组顺序 34/38/37/35/36）；P1-D 已解决（`precise_evidence.rs:31-89` 及全部子区间，且正确拒绝了前次审查的错误行号 42-58 / 44 / 59）；P2-E 已解决（`chunks(` 308、调用点 575-581）；P2-F 已解决（`page_sha256` 不等于正文 SHA 已补注）；P2-G 已解决（`span` 104-154、测试 388-430）。

## 4. 判定

### GO（附 P1-R1 修订要求，不阻塞授权）

**理由。**

1. **原 P0-A 已彻底解决。** 超时路径的标识符与行号现已全部可定位并经本轮逐行复核（`send` :23、字节累积 :68-96、`EXTRACT_TIMEOUT` :109 / :116、deadline 轮询 :105-120、测试 388-430）；全树确无 `read_http_response`。
2. **原 P0-B 的核心错误已解决。** 原版「双层转义全量均为 False」这一错误断言已被删除，替换为可逐字节复现的正确数值：`json.dumps(inner, ensure_ascii=False)` 5/5 命中（6805/6807/8181/7302/7676）、外层 ASCII 仅 35 页命中、`json.dumps(text, ensure_ascii=False)` 长度 2261/2309/3610/2718/3107 且 5/5 不在 raw 中。本轮全部精确复现。
3. **全部 P1 / P2 修订方向正确且经逐行复核成立**，包括正确拒绝前次审查关于 `precise_evidence.rs` 的错误行号。
4. **修订版新增的 `compact_evidence.rs`（299 行）与配置门定位全部成立。**
5. **原始证据层结论本轮再次独立重算，全部成立**：attempt 5/5 字节 / SHA、unit 文本 5/5 SHA + 5/5 切片、8 条引文四级计数与跨页检索（`wrong_unit=0`）、换行位置、`worker.py` 行尾物化、`compile.sqlite` 配置与门、五页 region 统计。
6. **范围纪律与诚实度良好。** 报告明确限定 `ee34d41`，未把当前工作树的实现 diff 与 fixture 当作通过证据（第 14、104–109 行），未残留 rev119 / Kimi / 已核验 task-20 等越权表述，未核实项逐条列出。

**唯一需修正项为 P1-R1**：第 82–83 行把「双层编码不可命中」写成既定事实，而实测双层剥离形式在 5/5 上完整命中。该表述不改变任何诊断结论或建议动作（单元文本完整性已由 SHA 与切片两条独立路径证实），但会误导后续执行代理认为双层路径不可复现。**建议在派发实现前改写这两行；改写完成前，本报告的核心诊断结论与第 85–86、104–109 行的实施建议可以采用。**

## 5. 未核实项（本轮未能独立确认）

- `compact_evidence.rs` 的 `expand_indexed` 内部子区间（`:166-187` 编号切片、`:187-197` 恢复块、`:198-200` 收尾）与 `indexed_schema` 的 `:126` required / `:127-131` properties：本轮仅确认函数起点（166、123）与文件总行数（299），未逐行展开。
- `indexed_anchors.rs:104-154` 的 `span` 内部逐行内容（本轮仅确认 `pub(super) fn span(` 起于 104）。
- `store.rs` 除第 31 行 `attempt_no` CHECK 外的其它引用行（报告未再引用 1104-1141 / 1268-1295 / 1360-1417，本轮亦未核）。
- `mod.rs:575-581` 内第 579 行 `config.max_chunk_bytes` 实参之外的参数传递细节。
- 报告第 93 行「25 passed, 0 failed（974 filtered；0.01s）」在 `ee34d41` 树上的原始运行记录无法回放验证；本轮未重跑该测试（避免与并发代理的隔离 target 冲突）。
- 报告第 100 行引用的既有二进制 `noetome_cli-bf0a5d603d6ce43f --list` 结果本轮未重新执行（前次审查已复现为 25 项、无 `real_berg`）。
- 安装运行路径实际执行 `worker.py` 的 CRLF 还是 LF；在 `*.py text eol=lf` 下工作树为何仍为 CRLF（报告第 107 行亦声明未核实）。
- 真实 v6 run 的时延分布、编号合规率、8192 是否足够、60s 是否应调整（禁止真实模型 / 网络请求）。
- `doc/validation/B19-T02.md:3-15,65-81` 的 100 confirmed / 25 failed 属另一 pin / run；本轮未核验其原始 run 证据。
- `B19-T03_EXECUTION_20261209_DIESW.md:18-25` 的恢复 / 导出依赖条款本轮未逐行核对。

## 6. 本轮实际执行的只读命令

```text
# 指纹与树状态
git -C /home/lyinn/project/Noetome-mainline rev-parse HEAD
git -C ... status --porcelain=v1
git -C ... log --oneline -8
wc -c / wc -l / sha256sum doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md

# 源码定位（全部读提交树 ee34d41，与报告口径一致）
git -C ... show ee34d41:<path> 配合 nl -ba 与 sed 行区间
  extraction_api_transport.rs: 20-26, 66-98, 100-125, 386-392, 426-433
  precise_evidence.rs: 31-89（全文 89 行）
  compact_evidence.rs: 25-28, 67-70, 86-98, 121-135, 166-172, 178-182, 187-200,
                        202-209, 222-239, 240-255, 294-299（全文 299 行）
  mod.rs: 64-75, 308-315, 440-456, 573-583
  model.rs: 50-67
  provider.rs: 120-130
  extraction_api_config.rs: 374-382
  store.rs: 29-33
git -C ... show ee34d41:<path> | wc -l
git -C ... show ee34d41:<path> | grep -n EXTRACT_TIMEOUT
git -C ... show ee34d41:<path> | grep -n fn
git -C ... grep -n read_http_response -- .

# 证据重算（/mnt/d 只读）
python3 hashlib: 重算 5 个 attempt 的 receipt.json / request-body.json / response.bin 并与 audit 比对
python3: 解析 outer messages[1].content → inner → request.unit.text，重算 SHA 与 page.text 切片
python3: 编码矩阵（text 字面 / 单层 utf8 / 单层 ascii / 双层剥离 / 双层未剥离；inner 字符串外层 utf8 / ascii）
python3: inner 对象序列化 compact 与 default 两种 separators 的长度与命中
python3: 8 条 failed_quotes 四级计数 + 跨 23 页检索 + SequenceMatcher 覆盖与插入片段
python3: ev_1 / tmp_evidence_16 原始字符区间、换行下标、首个差异位
python3: 五页 region 统计（数量 / 最长字节 / 串接相等 / ordinal 唯一）
python3: offline-failure-audit.json 的 attempts 数组 page 顺序与 wc -l
python3: worker.py CRLF / LF / 裸 LF 计数与 CRLF 转 LF 后 SHA；git show HEAD / 917332b / ee34d41 的 SHA
python3 sqlite3（先复制到 /tmp）: 表计数 / runs.config_json 与 config_sha256 / units 状态 / issues 按码

# 越权扫描
grep -c 对 rev119 / Kimi / kimi / task-20 / 已核验 / 验收通过 / 确认通过 / Qwen
```

本轮未发起真实模型或网络请求，未重试 / 恢复 / 导出旧 run，未安装或卸载，未改诊断报告、产品源码与 dev-log 账本，未 git commit / push，未调用 OV。唯一写入的文件是本复审报告。
