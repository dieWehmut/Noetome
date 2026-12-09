# B19-T03 索引超时诊断报告 独立对抗审查（2026-12-09）

审查代理：`b19-review-resume`（task-4，续接 502 失败的 task-2）。本文件是审查交付，不是诊断报告本身，也不修改任何产品源码、账本或其他文档。

## 0. 审查对象与指纹（已实际重算）

| 项 | 值 | 复核结果 |
| --- | --- | --- |
| 审查对象 | `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md` | 存在 |
| 字节数 | 27,393 | `wc -c` = 27393，一致 |
| SHA256 | `91f7852fe937a0352ebbca060b49ec1a4f62da3eefc9afe51084618817d88415` | 工作树与 `git show 71154b9:…` 均为该值，一致 |
| 行数 | 172 | 一致 |
| 提交 | `71154b9` | `git show --stat`：仅该文件，171 insertions，无其他文件 |
| 权威树 HEAD | `9985826146a0baf90364b47a09050c4d452a42ad` | 分支 `codex/b19-t03-local-provider` |

### 0.1 git 历史洁净性（已实际重算）

- `5017b71` 的父提交是 `ee34d412230e90df3b59344b5edae88f7b22aef5`；`eba61f2` 的父提交是 `5017b71`；`71154b9` 的父提交是 `eba61f2`；`9985826` 的父提交是 `71154b9`。链路连续、无合并、无跳号。
- `git diff --stat ee34d41 eba61f2` **输出为空** —— 越权提交被完全 revert，树回到 `ee34d41` 状态。
- `git diff --stat eba61f2 71154b9` 只含该诊断报告一个文件、171 行新增，**未夹带 `doc/execution`、账本或产品源码**。
- `5017b71` 版本的同名报告为 17,984 B / SHA256 `8dcb627c40781a4ee9c9ba30f9a28c924b93cece9355db96bb5406bcd67bea0e`，与当前 27,393 B 版本不同；`5017b71` 还改动了 `doc/execution/B19-T03_EXECUTION_20261209_DIESW.md`（+8）与 `B19-T03_PDF_LIVE_HANDOFF_20261209.md`，这些改动已随 `eba61f2` 全部撤销。**当前 71154b9 版不包含任何越权内容。**

## 1. 实际执行的只读重算与结果

以下全部在本轮独立重算，未采信报告自述。Windows 证据经 `/mnt/d/...` 只读访问；`compile.sqlite` 先复制到 `/tmp/b19review-compile.sqlite` 再查询，未写原件；cargo 使用 `CARGO_TARGET_DIR=/tmp/b19-review-target`，未覆盖既有构建产物。

### 1.1 五个 attempt 的字节与 SHA256（全部重算，与离线清单逐项比对）

| 页 | request_id | request-body.json | response.bin | receipt.json | 与清单一致 |
| ---: | --- | --- | --- | --- | --- |
| 34 | `099c6f42-2cee-48e0-b37c-f5ae910da352` | 10,626 B / `3baf9a8fffccee51a917a2c67fe40c8d2f5950342a693b68317d111499abb13b` | 0 B / `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` | 345 B / `d467919bf2898097359329340918a2449465134bb4ca7f2d2c9a07902909215b` | 是 |
| 35 | `b91989f9-2a4a-4fc2-85b0-081d007bceb3` | 10,628 B / `b68f06c253b01e69dbc00d1e6e3a34aca3528503f6c453cbf443b2e81e734b5f` | 0 B / `e3b0c442…` | 345 B / `4f7415e7c8c4d821da2b85f5325b83678477b3ac24d9daf85fabcfa11be41a16` | 是 |
| 36 | `d18af6f2-6320-4283-afa6-53e0ba7783cb` | 12,002 B / `aa50dc3bc239304b5198e93e2c67592e18451026a4cc97c46426c5879c3ee9c1` | 14,642 B / `2d26dbdbec943e450b35854cba8040ec10ccee5803109874c689bfb7f7db4b4a` | 334 B / `f16ef7974d82e2c593a1d1f64790d4db42e8dc5633044f772aa26a132eb96b13` | 是 |
| 37 | `35107420-2d67-4de5-9dbb-5715089e5896` | 11,123 B / `91f7e98430a488bdab425916408d97f3802c3d8fb8ecf627118a5b2b0e5d86fd` | 14,998 B / `18261a451e8988d0d0f0df401b30ab4b727e0cac33a60c7159391be972062385` | 334 B / `a0817712d2731aa5226a2df333c228f083bb33f965673cb6a6d2701ed445a31b` | 是 |
| 38 | `1278dd8d-6398-4f0b-8775-aa4a9c295dd2` | 11,497 B / `cae81459d7c7e6ac87af48a28623a2f48bb808d28180140625b23f57bcbaa2c9` | 14,290 B / `9882e8c8b9289adfec55470601f57d5810de0bc33dd945af93fef9b4940d5929` | 334 B / `61a8b1731172536fc846dfcfd18ff2db39e6143f9d391ec4b11dfd71d000e8d7` | 是 |

5/5 的 `request_sha256`、`response_sha256`、`response_bytes` 与 `offline-failure-audit.json` 精确一致。34/35 的 `response.bin` 为 0 B、receipt `status:null`、`complete:false`、`network_attempts:1`、`failure_code:EXTRACT_TIMEOUT`；36/37/38 为 `status:200`、`complete:true`、`failure_code:null`。**报告第 28–32 行的分类表逐格成立。**

### 1.2 unit 文本身份（解析 `messages[1].content` 后重算）

| 页 | `sha256(request.unit.text)` | 与清单 `unit_text_sha256` | `page.text[start:end] == unit.text` |
| ---: | --- | --- | --- |
| 34 | `548e53fa2a8be0361ad42cdb70e0723f5f561cb012a10179f02fcecb9b8c3fc0` | 一致 | 是 |
| 35 | `7de4f0e7d617d2158344fda1b7cc701fd37bff5a43a21d23bde23efb702a62f5` | 一致 | 是 |
| 36 | `eb063e57084b09f7e909053401b82b70ed0d6b3f9b0797f074d9c7fbd369741a` | 一致 | 是 |
| 37 | `03cc40e8523080a2542709c5e94b7dd19895130ec3b4a4cb24fefbe6d05ca36a` | 一致 | 是 |
| 38 | `128738b1cdbd654288bd7e15dd413aeaf0348f456a0cbe7edc18b0c98edf67f8` | 一致 | 是 |

**报告第 83–91 行的 5/5 结论成立。** `unit_text_in_request: false` 确为离线清单字面子串口径造成的假阴性，单元文本确实完整在线上请求中 —— 这一点报告结论正确（但其机制表述有误，见 P0-B）。

### 1.3 八条失败引文（exact / 空白归一化 / 断词连字符 / NFKC 四级 + 跨 23 页检索）

| 页 / id | quote 字节 / SHA256 | exact | ws | hyph | NFKC | 跨页 exact | 跨页 ws | 归一化覆盖 |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- | --- |
| 36 / `ev_1` | 197 / `c11fba39ff7468853570e97e3b6b2406a0b63a705c45a64b699ca0b2ae51f639` | 0 | **1** | 1 | 1 | 无 | `[36]` | 197/197 |
| 36 / `ev_11` | 117 / `88d19025c08cc9b306c8486d91059876047272ae21143b2ffd3d00038f941d05` | 0 | 0 | 0 | 0 | 无 | 无 | 117/117 |
| 36 / `ev_16` | 193 / `f9d762d1aa91d772dea2d06adc51a95482b60c6662d0d17cded9f1a6c518fd8e` | 0 | 0 | 0 | 0 | 无 | 无 | 193/193 |
| 37 / `tmp_evidence_16` | 63 / `8b0c7b41a2fe00b579b57349351748e004dc6a3a63934e64d2c754e755baf239` | 0 | **1** | 1 | 1 | 无 | `[37]` | 63/63 |
| 37 / `tmp_evidence_17` | 229 / `5a444396228f9d064d9e2810acf530a266bfc3f73db691bc499008015f260eb7` | 0 | 0 | 0 | 0 | 无 | 无 | 227/227 |
| 38 / `e6` | 260 / `0b64aa9707707784140c249da5d4b08b2aad574538099eb10ec952d3e4dce07d` | 0 | 0 | 0 | 0 | 无 | 无 | 260/260 |
| 38 / `e12` | 150 / `43b5e5d91a3cc69ee7851dae188b7be2b0aefe559ddb89c03bc68549916f5335` | 0 | 0 | 0 | 0 | 无 | 无 | 150/150 |
| 38 / `e14` | 121 / `5dbbb6618a18e3fca62c35fde9f9d23b804369c2b79d632d58b57d4c753283fd` | 0 | 0 | 0 | 0 | 无 | 无 | 121/121 |

- **跨页检索：8 条的跨页 exact 命中全部为空，ws/NFKC 命中只落在各自本页（36、37），三页 `wrong_unit=0` 全部成立。** 没有任何一条引到别页。
- 被插入文字的归一化偏移全部与报告第 68–73 行一致：`ev_11` `BACTERIA EUKARYA ARCHAEA `（`[2226:2251]`）、`ev_16` `[3279:3337]` + `[3404:3461]`、`tmp_evidence_17` `– – – `（`[2572:2578]`）、`e6` `[845:899]`、`e12` ` A T`（`[2459:2463]`）+ `G C `（`[2537:2541]`）、`e14` `[2768:2808]` + `[2883:2923]`。
- **报告第 42–43 行的「2 条仅换行位置不同 / 6 条单元内物理不连续」分类完全成立。**

### 1.4 换行位置（`ev_1` 与 `tmp_evidence_16`）

- **36 页 `ev_1`**：quote 换行下标 `[66, 149]`；单元对应段为原始字符区间 `[479, 676]`、197 字节、SHA256 `26acd04d83b772d0d719f96f382ae37b3b7861b9db217e2ae5b50accca8b6877`，换行下标 `[66, 144]`。首个差异在偏移 144（单元为 `\n`，quote 为空格）。`oxy-\ngen` 两处完全一致。**报告第 47–52 行逐字成立，包括「不得描述为把 `oxy-\ngen` 改成 `oxygen`」这一纠偏。**
- **37 页 `tmp_evidence_16`**：quote 换行下标 `[15]`；单元对应段为原始字符区间 `[2263, 2326]`、63 字节、SHA256 `c4c803c304733a24fc2577b1a85cb11fa142c05ab8155562b8d18a7fd10fb594`，**段内无任何换行（`[]`）**。前文 `…Thus, each monomer of DNA\nconsists of a sugar–phosphate unit and one of four bases attached to the\nsugar. ` 与后文 `\nbase\nbase\nbase\n1\n2\n3\nO\nO\nO\nFIGURE 1.4 Covalent structure of\nDNA. …` 均与报告第 59 行一致。**报告第 54–60 行逐字成立。**

### 1.5 `worker.py` 工作树 / git blob（全部重算）

| 项 | 实测值 |
| --- | --- |
| 工作树字节 / SHA256 | 43,932 / `0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc` |
| CRLF / LF 总数 / 裸 LF / CR | 842 / 842 / **0** / 842 |
| CRLF→LF 后字节 / SHA256 | 43,090 / `a20b3b7ab9fd22a5aeabe406b2172ef62dd026d2acf6e8cde7c3205d9be250a5` |
| blob id（HEAD 与 `917332b`） | 均为 `474b666a6666bed3e3af0fd0c134820d0d83da51` |
| `git show HEAD/917332b/ee34d41:…` 的 SHA256 | 三者均为 `a20b3b7a…`，blob 大小 43,090 |
| `git status --porcelain` / `git diff` | 均为空 |
| `git check-attr -a` | `text: set`、`eol: lf`（`.gitattributes` 含 `*.py text eol=lf`） |

**报告第 161 行与第 169 行的全部数值成立，结论「差异只是行尾物化形式、不是未提交改动」成立。** 报告同时诚实声明未核实安装运行路径实际执行的字节形式。

### 1.6 `compile.sqlite` 与桌面配置门

- `runs.config_json`（run `1281b9e5-…`）实测：`request_strategy_version: 3`、`request_timeout_ms: 60000`、`max_output_tokens: 8192`、`max_chunk_bytes: 6000`、`reasoning_effort: "none"`、`transport_mode: "live"`、`model: "DeepSeek-Flash"`、`endpoint: https://ai-ext.diesw.tech/v1/chat/completions`。`config_sha256` = `0cf04799f98f95c535f59c9349adc65817da75b951539a13e9c19d296ae63525`，等于该原始 JSON 字符串的 SHA256（规范化重序列化则不同），自洽。
- `units` 状态：`failed` 5 / `pending` 18；`issues` 按码：`COMPILE_EVIDENCE` 3、`EXTRACT_TIMEOUT` 2，其余为 PDF 类 issue。`evidence`/`atoms`/`concepts` 表均为 0 行。
- `query/post-exit/status.json` 实测：`request_strategy_version=3`、`units_total=23`、`units_confirmed=0`、`units_failed=5`、`concepts=atoms=evidence=0`、`selected_pages=prepared_pages=unresolved_pages=23`、`failed_pages=5`、`physical_pages=1227`、`out_of_scope_pages=1204`、`scientific_quality=not_run`、错误码 `COMPILE_UNIT_FAILURES`。
- 桌面 `workbench.rs::compile_config`（`ee34d41` 与 HEAD 一致）：local 与 live 两个分支均为 `max_chunk_bytes: 6000`、`max_output_tokens: 8192`、`request_timeout_ms: 60000`、`request_strategy_version: None`；live 另有 `reasoning_effort: Some("none")`。
- 配置门实测：`provider.rs:124` `!local && max_output_tokens > 8192`、`provider.rs:126` `!local && request_timeout_ms > 60000`；`extraction_api_config.rs:378` `!(16..=8192).contains(&l.max_output_tokens)`、`:379` `!(1..=60000).contains(&l.timeout_ms)`。
- 五个 request-body 外层字段实测全部为 `model=DeepSeek-Flash`、`max_tokens=8192`、`stream=false`、`reasoning_effort=none`、`thinking={"type":"disabled"}`、`enable_thinking=false`。

**报告第 13、21、125–129 行的配置结论全部成立。** `create_scoped` 在 `mod.rs:71-73` 把 `None` 归一化为 `ANCHOR_REQUEST_STRATEGY`（`model.rs:9` = 3），`INDEXED_REQUEST_STRATEGY` = 6（`model.rs:12`），`model.rs:54` 把缺字段历史配置按 `LEGACY_REQUEST_STRATEGY` = 1 解释 —— 报告第 21 行引用准确。

### 1.7 真实固定页与 region 统计

| 页 | `page_sha256`（= unit 的 `page_sha256`） | 正文字节 | 非空 text region / 最长 region（字节） | 非空 region 以 `\n` 串接 == `page.text` | ordinal 唯一 |
| ---: | --- | ---: | --- | --- | --- |
| 34 | `e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44` | 2,198 | 62 / 76 | 是 | 是 |
| 35 | `b85b67e5c8fde7b739934be4a0a32642fde7568f6ab4894e289432511cd43103` | 2,272 | 36 / 95 | 是 | 是 |
| 36 | `45879337b8b84f93d6854d5fc2ae028311991c9b6a2a10f4fc15bcae1945e971` | 3,525 | 84 / 91 | 是 | 是 |
| 37 | `82d006863b59043bf2cd7ecd931c209af3c2889cb457630117990e0e0bfe079f` | 2,615 | 102 / 80 | 是 | 是 |
| 38 | `fd5f25ed6319123b08f6ae2e8584741d6904546a24a6e15ad4b948741b0f5f27` | 3,019 | 87 / 92 | 是 | 是 |

**报告第 104–112 行的整张表逐格成立。** `MAX_ANCHOR_BYTES = 128`（`indexed_anchors.rs:5`）确实大于各页最长 region。

### 1.8 响应侧独立复核（不只信离线清单）

从 `response.bin` 独立解析候选并重算全部 quote：36 页 16 条 / 13 精确唯一 / 3 缺失（`ev_1`、`ev_11`、`ev_16`）；37 页 17 / 15 / 2（`tmp_evidence_16`、`tmp_evidence_17`）；38 页 14 / 11 / 3（`e6`、`e12`、`e14`）。三页候选 `request_id` 与各自请求一致，`binding` 对象与请求 `binding` **逐字段相等**，证据 ID 在各自响应内唯一。

usage 实测：36 页 `completion_tokens=3712`、`prompt_tokens=2808`；37 页 `3954` / `2654`；38 页 `3660` / `2729`；三页 `finish_reason` 均为 `stop`。**报告第 128 行的 3712/3954/3660 与「无 length 截断」成立。**

### 1.9 测试与 fixture 状态（本轮独立实跑）

- `CARGO_TARGET_DIR=/tmp/b19-review-target cargo test -p noetome-cli production_compile::indexed_tests --lib`（隔离 target，未覆盖既有产物）结果：**25 passed, 2 failed, 974 filtered out**。
- 失败的是当前**工作树**新增的两个真实页用例：`real_berg_pages_34_to_38_prepare_decode_and_reject_tampering`，以及 `real_berg_page_identity_and_saved_sha_mismatches_are_rejected`（断言 `SOURCE_INVALID_ID` 但实际为 `CORPUS_NOT_FOUND`）。
- 提交树 `ee34d41` 与 `HEAD(9985826)` 的 `indexed_tests.rs` 均只有 **25** 个 `#[test]`；既有二进制 `target/debug/deps/noetome_cli-bf0a5d603d6ce43f --list` 也只列出 25 个 `indexed_tests`，**不含任何 `real_berg`**。
- **结论：报告把范围限定在 `ee34d41` 并声称 25/25 通过，是正确且必要的；当前工作树的实现 diff 与 `crates/noetome-cli/tests/fixtures/` 不是诊断交付，且其真实页用例当前是失败的，不能作为任何通过证据。** 这一点报告没有越权主张。

### 1.10 越权 / 不实表述扫描

对报告全文做关键词扫描：`rev119` 0 命中、`Kimi`/`kimi` 0 命中、`task-20` 0 命中、`已核验` 0 命中、`验收通过` 0 命中、`确认通过` 0 命中、`Qwen` 0 命中。命中的 `已验收`（第 14 行）与 `已真实执行`（第 5 行）均出现在否定句中：「25 个 synthetic 测试通过**不等于**真实页已验收」「不能把它当作**已真实执行**、已通过或已证明能解决超时」。第 166 行明确写「没有真实 v6 run、没有编号响应、没有真实时延分布或延长超时的因果证据」。**报告没有残留 rev119 / Kimi / 已核验 task-20 等不实或越权表述。**

## 2. 问题清单

### P0-A（事实错误，必须修正）：引用了仓库中不存在的函数

报告第 95 行：

> `extraction_api_transport.rs:23-42` 读取原 HTTP framing；`44-98` 的 `read_http_response` 在期限内不完整即保留部分字节并返回 `EXTRACT_TIMEOUT`。

实测：

- `git grep -rn 'read_http_response'` 在整个仓库中**只命中报告自己这一行**，源码中不存在该函数。
- `extraction_api_transport.rs` 共 579 行；真实入口是 `pub(crate) fn send(`（第 23 行）；`EXTRACT_TIMEOUT` 实际在第 **109** 与 **116** 行产生，不在 44–98。
- 报告描述的**语义**是对的：第 105–120 行的 deadline 轮询在超时后返回 `EXTRACT_TIMEOUT`，且第 388 行测试 `timeout_and_cancel_drop_future_and_keep_partial_body` 证实部分字节被保留。

**影响**：这是报告核心超时路径上唯一被点名的函数，下一个执行代理会按图索骥去读 `read_http_response` 而找不到。结论不受影响，但引用必须改为 `extraction_api_transport.rs:23`（`send`）与 `:105-120`（deadline/EXTRACT_TIMEOUT），测试引用 `388-430`（报告写 388-441，已越过下一测试起点 431）。

### P0-B（事实错误，必须修正）：双层转义的机制表述与实测相反

报告第 81–82 行：

> 单层转义与双层转义的全量形式也均为 False。
> ……导致即使双层转义也无法逐字节对齐。实测双层转义形式能匹配的最长前缀：34 页 92/2327、36 页 2006/3698、38 页 385/3228。

实测（穷举 7 种编码变体 × 5 个 attempt）：

| 页 | 字面 | 单层 UTF-8 | 单层 ASCII | **双层 UTF-8/UTF-8** | 双层 ASCII/ASCII | 内 UTF-8/外 ASCII | 内 ASCII/外 UTF-8 |
| ---: | --- | --- | --- | --- | --- | --- | --- |
| 34 | 否 | 否 | 否 | **全中** | 否 | 否 | 否 |
| 35 | 否 | 否 | 否 | **全中** | 全中 | 全中 | 全中 |
| 36 | 否 | 否 | 否 | **全中** | 否 | 否 | 否 |
| 37 | 否 | 否 | 否 | **全中** | 否 | 否 | 否 |
| 38 | 否 | 否 | 否 | **全中** | 否 | 否 | 否 |

- **双层 UTF-8/UTF-8 形式在 5/5 上都是字节级完整命中**（2324/2324、2346/2346、3695/3695、2821/2821、3195/3195）。因此「双层转义的全量形式也均为 False」与「即使双层转义也无法逐字节对齐」两句话都是错的。
- 报告给出的三个最长前缀数字**可以复现**，但它们属于「内层 UTF-8 / 外层 ASCII」变体（34: 92/2327 在 `—` 处发散、36: 2006/3698 在 `’` 处发散、38: 385/3228 在 `–` 处发散），不是「双层转义」的通用结论。报告还漏了 35 页（无非 ASCII，四种双层变体全部全中）与 37 页（1472/2839，在 `–` 处发散）。
- 真实机制是：外层序列化器把 `—`/`’`/`–`/`“`/`”` 原样写成 UTF-8，因此**朴素 `ensure_ascii=True` 重转义**才会发散；只要两层都用 `ensure_ascii=False` 就逐字节对齐。

**影响**：该节结论（单元文本完整在线上请求中、`unit_text_in_request: false` 是假阴性）**正确且已被本轮独立证实**（5/5 SHA + 5/5 切片相等），但论证机制写反了，且把一个可完整命中的形式说成不可能。必须改写第 81–82 行，并补 35/37 两页。

### P1-C：证据行号越界

报告第 34 行引用 `offline-failure-audit.json:1-273`；该文件实际只有 **175** 行（`wc -l`）。引用范围超出文件末尾。

### P1-D：`precise_evidence.rs` 引用范围越界

报告第 38 行引用 `precise_evidence.rs:19-68` 与 `70-91`。该文件共 **89** 行，`pub(super) fn verify_quotes` 实际在第 **31** 行，逐字唯一性判定在 42–58（`find(quote)` 第 44 行、重叠检测第 47–48 行），`entry.excerpt_sha256 = sha256(...)` 在第 **59** 行。`70-91` 超出文件末尾且与所述内容不符。

### P2-E：交接文档的过期引用未被指出

报告第 121 行正确指出交接文档 `B19-T03_PDF_LIVE_HANDOFF_20261209.md:80` 的「v6 正文拆分上限为 2000 字节 / 各生成两个新请求」与当前实现不符（实测桌面 `max_chunk_bytes=6000`，五页 2198–3525 B 不会拆页；仓库 `production_compile`/`desktop` 中**不存在 2000 字节硬上限**，`grep 2000` 只命中无关的 timeout、测试预留与 `custom_flags`）。但报告未指出该行引用的 `mod.rs:347-365` 本身也是过期位置 —— 真实 `chunks(` 在 `mod.rs:308`，调用点在 `mod.rs:575-580`。

### P2-F：`page_sha256` 的口径未说明

报告第 104–112 行的表列出 `page_sha256` 并声明「与 unit 固定摘要一致」。实测 5/5 成立（`unit.page_sha256 == page.page_sha256`），且正文 SHA 与 `excerpt_sha256` 5/5 一致，报告无错。但报告未说明 `page_sha256` **不等于** `sha256(page.text)`（例如 34 页 `e087d2b7…` vs 文本 `548e53fa…`），读者容易误以为二者可互换。

### P2-G：轻微引用偏差（不改变结论）

- `mod.rs:64-74` 的 `create_scoped` 归一化：实际函数起于第 64 行，赋值在第 72 行，范围可接受。
- `indexed_anchors.rs:105-153` 的编号跨度校验：实际 `pub(super) fn span(` 起于第 **104** 行，差 1 行。
- `extraction_api_transport.rs:388-441`：第 431 行已是下一个测试起点，应为 `388-430`。

## 3. 报告正确且已独立证实的关键判断（不得在后续被弱化）

1. **失败 run 是显式持久化的 v3，不是 v6。** `compile.sqlite` 的 `config_json`、`status.json` 的 `request_strategy_version`、以及 `model.rs:9/12` 的常量三方一致。策略 6 的离线协议实现存在，但**未被真实执行、未通过、也未证明能解决超时**。
2. **两类失败严格分离。** 34/35 是 `EXTRACT_TIMEOUT`（0 字节、无 HTTP 状态、无模型响应），不得归因为引文错误；36–38 是 HTTP 200 + `finish=stop` 后的 `COMPILE_EVIDENCE`（严格 gate），不得归因为网络超时。实测 `issues` 表按码正是 `EXTRACT_TIMEOUT` 2 条、`COMPILE_EVIDENCE` 3 条。
3. **8 条失败引文分两类且 `wrong_unit=0`。** 2 条仅换行位置不同（`ev_1`、`tmp_evidence_16`，ws 归一化各命中 1 次），6 条在本单元内物理不连续（ws/断词/NFKC 仍为 0，覆盖率 100%）。跨 23 页检索无任何一条落到别页。**报告特别纠正「不得描述为把 `oxy-\ngen` 改成 `oxygen`」，该纠偏经逐字复核成立。**
4. **`unit_text_in_request: false` 是假阴性。** 5/5 `sha256(unit.text)` 与清单一致，5/5 切片相等。
5. **`worker.py` 的工作树/提交差异只是行尾物化形式，不是未提交改动。** 43932 B / `0600ca92…`（842 CRLF、0 裸 LF）→ CRLF→LF 后 43090 B / `a20b3b7a…`，与 HEAD、`917332b`、`ee34d41` 三处 blob 完全一致；`git status`/`git diff` 为空；`check-attr` 为 `text: set` / `eol: lf`。离线清单与 `pages-34-56.json`（23 处）记录的 `adapter_sha256` 均为 `a20b3b7a…`。
6. **桌面没有显式 v6 入口，也没有超过 60s 的配置入口。** live/local 均 `strategy=None`、`timeout=60000`、`max_output_tokens=8192`；`provider.rs:124/126` 与 `extraction_api_config.rs:378/379` 是硬门。
7. **仓库不存在 2000 字节硬上限**，交接文档的 2000 字节 / 十请求说法与当前实现不符，不能作为预期。
8. **25 个 synthetic 测试不等于真实页已验收**；报告未对真实页调用生产 `prepare_with_source_page`，并把这一缺口明确列为后续最小离线实现/测试项。
9. **无越权表述**：无 rev119、无 Kimi、无「已核验 task-20」，无「已真实执行 v6」或「超时已解决」一类主张。

## 4. 未核实项（本轮未能独立确认）

- `store.rs:1104-1141`、`store.rs:1268-1295`、`store.rs:1360-1417` 的逐行内容；`mod.rs:689-697` 的精确行范围；`corpus/store.rs:410-440` 的完整内容（仅确认末尾 `CORPUS_PAGE_REVISION_NOT_FOUND` 的存在与「没有改用当前版本」语义）。这些引用本轮**未逐行核对**。
- 安装运行路径实际执行的是 `worker.py` 的 CRLF 还是 LF 字节形式，以及在 `*.py text eol=lf` 下工作树为何仍为 CRLF —— 报告自身也声明未核实，本轮同样无法核实（禁止触碰安装产物）。
- 真实 v6 run 的时延分布、编号合规率、`max_output_tokens=8192` 对 v6 分页请求是否足够、60s 是否应调整 —— 报告中无因果证据，本轮亦无法验证（禁止真实模型/网络请求）。
- 报告第 155 行声称的「25 passed, 0 failed（974 filtered；0.01s）」在 `ee34d41` 树上的原始运行记录无法回放验证；本轮只能确认 `ee34d41`/`HEAD` 树确有 25 个 `#[test]`、既有二进制 `--list` 亦为 25 项、以及当前工作树实跑为 25 passed / 2 failed（974 filtered）。
- `B19-T02.md:3-15,65-81` 的 100 confirmed / 25 failed 属另一 pin/run；本轮仅确认第 3 行确有该陈述、文件共 81 行，未核验其原始 run 证据。
- 报告第 162 行引用的既有二进制 `--list` 结果已由本轮复现（25 项、无 `real_berg`），但该二进制与 `ee34d41` 的构建对应关系未追溯。

## 5. 判定

### NO-GO（as-is）→ 修正 P0-A、P0-B 后可 GO

**理由。** 报告的全部实质性诊断结论 —— v3 而非 v6、超时与引文失败严格分离、8 条引文的 2/6 分类与 `wrong_unit=0`、`unit_text_in_request` 假阴性、`worker.py` 行尾物化、桌面策略与 60s 配置门、无 2000 字节硬上限、synthetic 不等于真实页 —— **均经本轮独立重算逐项证实**，数值精确到字节与 SHA256，范围纪律严明（正确限定在 `ee34d41`，未把当前工作树的实现 diff 与 fixture 当作通过证据），且无任何 rev119 / Kimi / 越权表述。就诊断内容而言它是一份可靠交付。

**但存在两处必须修正的事实错误**：

1. **P0-A**：第 95 行在核心超时路径上引用了仓库中**不存在**的函数 `read_http_response` 及其行范围 `44-98`。语义正确，但标识符与行号是虚构的，后续执行代理无法据此定位。
2. **P0-B**：第 81–82 行断言「双层转义的全量形式也均为 False」「即使双层转义也无法逐字节对齐」，实测**双层 UTF-8/UTF-8 形式在 5/5 attempt 上都是字节级完整命中**，与断言相反；报告列出的三个最长前缀属于另一变体，且漏报 35 页（全中）与 37 页（1472/2839）。该节结论虽正确，但论证机制写反。

这两处都不改变任何结论或建议动作，但在一份用于授权后续实现的诊断报告中，核心路径上的虚构函数名与被实测否证的机制断言不可带病流转。

### 放行条件（仅需两步，均为报告正文改写，不涉及产品源码或账本）

1. 将第 95 行的 `extraction_api_transport.rs:23-42` / `44-98 的 read_http_response` 改为 `extraction_api_transport.rs:23`（`send`）与 `:105-120`（deadline 轮询产生 `EXTRACT_TIMEOUT`），测试引用改为 `388-430`。
2. 将第 81–82 行改写为：字面与单层转义 5/5 为 False；双层 UTF-8/UTF-8（两层 `ensure_ascii=False`）5/5 字节级完整命中；仅当外层以 `ensure_ascii=True` 重转义时在 `—`/`’`/`–` 处发散，最长前缀 34 页 92/2327、36 页 2006/3698、37 页 1472/2839、38 页 385/3228，35 页无发散。

同时建议（非阻塞）修正 P1-C（`offline-failure-audit.json:1-273` → 文件仅 175 行）、P1-D（`precise_evidence.rs:19-68 / 70-91` → `31-59`，文件仅 89 行）与 P2-E（交接文档 `mod.rs:347-365` 亦为过期位置，真实 `chunks(` 在 `mod.rs:308`、调用点 `575-580`）。

**在上述 P0 修正落地前，不得以本报告作为授权实现或放宽 60s/引文校验的依据。** 报告第 131–148 行的 P0/P1 建议（真实固定页接入生产 `prepare_with_source_page` 的离线 fixture、v6 失败与超时的隔离回归、仅在有实测理由时调整 60s/输出预算）方向正确，可作为修正后放行的实施输入。

## 6. 本轮实际执行的只读命令清单

```text
# 树与历史
git -C /home/lyinn/project/Noetome-mainline rev-parse HEAD
git -C /home/lyinn/project/Noetome-mainline status --porcelain=v1
git -C /home/lyinn/project/Noetome-mainline log --oneline -12
git -C ... rev-list --parents -n 1 5017b71 | eba61f2 | 71154b9 | 9985826
git -C ... diff --stat ee34d41 eba61f2
git -C ... diff --stat eba61f2 71154b9
git -C ... show --stat --oneline 5017b71 | eba61f2 | 71154b9 | 9985826
git -C ... show 71154b9:doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md | sha256sum
git -C ... show 5017b71:doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md | sha256sum
sha256sum / wc -c  <报告路径>
git -C ... diff --check

# 证据原件（/mnt/d 只读）
ls -la <runs>/attempts/*/
python3: hashlib.sha256 对 receipt.json / request-body.json / response.bin 逐个重算并与 audit 比对
python3: 解析 messages[1].content → request.unit.text，重算 SHA256 与 page.text[start:end] 切片
python3: 穷举 7 种编码变体的字面/转义命中与最长公共前缀
python3: 8 条 failed_quotes 的 exact/ws/断词/NFKC 四级计数 + 跨 23 页检索 + SequenceMatcher 覆盖与插入片段
python3: ev_1 / tmp_evidence_16 的原始字符区间、换行下标、首个差异位
python3: 五页 region 统计（非空 text region 数、最长字节、\n 串接相等性、ordinal 唯一性）
python3: 从 response.bin 独立解析候选，重算全部 quote 精确唯一/缺失/重复与 binding 逐字段比对
wc -l query/post-exit/status.json | offline-failure-audit.json | units.json | corpus/pages-34-56.json

# SQLite（先复制再查，不写原件）
cp <compile.sqlite> /tmp/b19review-compile.sqlite
python3 sqlite3: tables 计数 / runs.config_json+config_sha256 / attempts / units 状态 / issues 按码

# worker.py
wc -c / sha256sum sidecars/corpus_pdf/worker.py
python3: CRLF / LF / 裸 LF / CR 计数；CRLF→LF 后字节与 SHA256
git rev-parse HEAD:sidecars/corpus_pdf/worker.py | git rev-parse 917332b:...
git show HEAD:... | sha256sum （及 917332b、ee34d41）
git status --porcelain -- <file> ; git diff -- <file>
git check-attr -a -- sidecars/corpus_pdf/worker.py

# 源码引用核对（全部用 git show HEAD: 读提交树，不读工作树）
git grep -n 'read_http_response' （全树）
git show HEAD:<path> | sed -n 'a,bp' | cat -n   # mod.rs / model.rs / provider.rs / precise_evidence.rs /
                                                    # indexed_anchors.rs / compact_evidence.rs / store.rs /
                                                    # extraction_api_transport.rs / extraction_api_config.rs /
                                                    # workbench.rs / corpus/store.rs / indexed_tests.rs
git grep -n '2000' -- crates/noetome-cli/src crates/noetome-desktop/src
git grep -n 'MAX_ANCHOR_BYTES' | 'MAX_SPAN_ANCHORS' | 'MAX_SPAN_BYTES' | 'INDEXED_REQUEST_STRATEGY'
target/debug/deps/noetome_cli-bf0a5d603d6ce43f --list | grep -c indexed_tests

# 隔离实跑（独立 target，未覆盖既有产物）
CARGO_TARGET_DIR=/tmp/b19-review-target cargo test -p noetome-cli production_compile::indexed_tests --lib
  → 25 passed, 2 failed, 974 filtered out（当前工作树，含 2 个新增 real_berg 用例）
```

本轮未发起任何真实模型或网络请求，未重试/恢复/导出旧 run，未安装或卸载，未改产品源码与 dev-log 账本，未 git commit/push，未调用 OV。唯一写入的文件是本审查报告。
