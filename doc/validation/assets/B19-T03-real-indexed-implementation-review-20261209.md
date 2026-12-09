# B19-T03 真实 Berg 页 v6 离线实现独立对抗审查

日期：2026-12-09
代理：b19-impl-review（shared task-5，revision 2）
审查对象仓库：/home/lyinn/project/Noetome-mainline，HEAD 9985826（诊断报告修正版由 71154b9 提交）

## 0. 审查指纹

| 对象 | 路径 | 实测指纹 |
| --- | --- | --- |
| 实现报告 | doc/validation/assets/B19-T03-real-indexed-implementation-20261209.md | 6518 B / SHA256 217c7f99dd8caf541928518fb3179253bef71cd462555b1385ba0bdb3b664740（与派发值逐字符一致） |
| CLI 测试 diff | crates/noetome-cli/src/production_compile/indexed_tests.rs | +246/-1，唯一删除行是模块 doc 注释；无断言被删改 |
| 桌面 diff | crates/noetome-desktop/src/workbench.rs | +5/-2，仅 compile_config live 分支与一处测试期望 |
| fixture 目录 | crates/noetome-cli/tests/fixtures/b19-t03-berg-pages-34-38/ | 9 个文件；manifest 声明 8 条 files 全部字节数+SHA256 复算通过 |
| 固定证据集 | D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045 | 只读访问，用于独立复核 fixture 真实性 |

结论：**GO**（P0 = 0；P1 = 1；P2 = 3）。详见第 7 节问题清单。

## 1. 实际运行的命令与结果

全部为只读/离线；未发任何真实模型或网络请求，未重试/恢复/导出旧 run，未安装卸载，未改产品源码与账本，未 commit/push，未调用 OV。

```
CARGO_TARGET_DIR=/tmp/noetome-b19-t03-review-cli cargo test -p noetome-cli production_compile::indexed_tests --lib
→ test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 974 filtered out

CARGO_TARGET_DIR=/tmp/noetome-b19-t03-review-desktop cargo test -p noetome-desktop workbench::tests --bins
→ test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out

cargo fmt --all -- --check   → 无 Diff，退出码 0
```

本审查使用独立 CARGO_TARGET_DIR，未覆盖主代理或实现代理的构建产物。

## 2. 审查项 1：测试是否真的调用生产路径；真实页是否被改写

### 2.1 生产函数确实被调用，无伪造/绕过

- 新测试 `real_berg_pages_34_to_38_prepare_decode_and_reject_tampering` 直接调用 `provider::prepare_with_source_page(...)`、`provider::decode(...)`、`indexed_anchors::build(...)`。
- `real_berg_page_identity_and_saved_sha_mismatches_are_rejected` 直接调用 `corpus::page_revision(...)`。
- 已核实生产调用点真实存在且同源：`crates/noetome-cli/src/production_compile/mod.rs:678`（先 `corpus::page_revision` 取固定页，再 `prepare_with_source_page`）、`mod.rs:889`、`store.rs:1393`。测试不是对孤立副本断言。
- `prepare_with_source_page` → `prepare_request`（provider.rs:160-201）在 v6 下强制 `page.ok_or_else(COMPILE_EVIDENCE)`，即 v6 没有固定页就无法构造请求；测试覆盖的正是该路径。

### 2.2 真实页文本 / region 拼接 / SHA 保持原样（独立复核）

本审查不依赖 manifest 自述，直接对只读证据集复算：

| 复核内容 | 方法 | 结果 |
| --- | --- | --- |
| origin.raw_files 哈希 | 重算 corpus/source.json、corpus/pages-34-56.json | 4963/243e05b1…、3193986/adfacbbb… 与 manifest 一致 |
| origin.unit_snapshot_database | 重算 compile.sqlite | 446464/ad8e729f… 与 manifest 一致 |
| origin.unit_snapshot_sha256 | 直接读只读 compile.sqlite 的 pages.units_json | 34–38 五页 SHA 全部逐项一致 |
| origin.saved_page_sha256 | 直接读只读 corpus.sqlite 的 pages.page_json/page_sha256 | 34–38 五页字节数与 SHA 全部一致，且列 page_sha256 等于 sha256(page_json) |
| units.json 内容 | 与只读 compile.sqlite units_json 逐字段比对 | 5 页 diffkeys 为空，完全一致（未改写） |
| page-34.json 文本 | 与只读 pages-34-56.json 比对 | page.text 等于 unit.text 等于真实页文本；geometry/rotation/issues/width/height/status/page_number/source_id 全部相等 |
| region 拼接 | 对 5 页重算「非空 region 以 LF 拼接」 | 全部严格等于 page.text |
| region 子集保真 | fixture regions 与真实非空 regions 整体字典比较 | 5 页全部逐字相等；region_fields（bbox/kind/ordinal/region_id/text）未改 |
| region ordinal | 比对 ordinal 序列 | 5 页全部等于真实非空 region 的 ordinal（含 35/37/38 的非连续空洞），未重编号 |
| 精简页对锚点几何的影响 | 用 Python 复刻 `aligned_regions` 对 saved 与精简页分别求 hint | 页 34 两侧 62 条 hint、62 个 bbox 完全相同（differing indexes 为 0） |

说明：manifest 声明省略 `parser`/`page_revision` 与空文本 vector/image region。独立核对证实真实页 34 有 132 个 region（67 text/4 image/61 vector），fixture 保留的 62 个正是「非空且被 v6 消费」的那一批；省略项不进入 `indexed_anchors` 的任何分支。

### 2.3 v6 wire 输入 request_id 绑定

- 测试断言 `input(&prepared)[request_id]` 等于 `unit.unit_id`，且 `unit.unit_id` 是来自真实 compile.sqlite 的 UUID v4（生产用 `Uuid::new_v4()`），绑定形态真实。
- 正例 `decode` 断言 `decoded.binding == prepared.binding`，并逐项核对 binding 的 source_id / content_sha256 / parse_id / manifest_sha256 均等于 unit 字段。
- 负例把 request_id 改成 `not-this-request`，断言 `COMPILE_BINDING`。生产依据 `compact_evidence::expand_with`（compact_evidence.rs:222-224）`compact.request_id != request_id → COMPILE_BINDING`，测试与生产同源。

### 2.4 候选编号切片与严格 quote 未被放宽

- **编号切片未放宽**：`indexed_anchors::span` 的 `MAX_SPAN_ANCHORS=4`、`MAX_SPAN_BYTES=384`、逆序拒绝、越界拒绝、「多锚点不得覆盖整个片段」、空白-only 拒绝均不在本次 diff 中（indexed_anchors.rs 未被修改）。
- **严格 quote 未放宽**：v6 在 `expand_indexed`（compact_evidence.rs:180-197）由锚点反查 `unit.text.get(lo..hi)` 生成 quote，模型无法自带引文；`provider::decode`（provider.rs:347-368）对 v6 仍走 `precise_quotes = true` → `precise_evidence::verify_quotes`。diff 未改这两处。
- 测试正例断言 `evidence.quote == expected[0].text`、`excerpt_start_byte/end_byte` 等于锚点字节区间、`excerpt_sha256 == sha256(quote)`，即 quote 确实来自固定原文而非响应。
- 实现报告第 1.1 条 4 记录的改动经独立复核为**正确修正而非放宽**：原 `payload(1,2)` 在真实页上是合法区间（`span()` 允许最多 4 个连续锚点，且 2 个锚点不可能覆盖 2196 字节整页），原断言前提本身错误；改为 `(2,1)` 逆序与 `(1, len+1)` 越界后仍断言 `COMPILE_EVIDENCE`，拒绝强度未降低。
## 3. 审查项 2：桌面 live/local v6 配置

- `compile_config`（workbench.rs:849-886）：live 分支 `request_strategy_version: Some(6)`；local 分支 `None` 并附注释说明保留旧默认。
- **两个测试同时断言**，无遗漏：
  - `absent_local_provider_config_keeps_live_compile_config_verbatim` 期望完整 JSON 含 `request_strategy_version: 6`（整体 `serde_json::to_value` 相等，非单字段）；
  - `local_provider_config_produces_local_openai_compile_fields` 断言 `config.request_strategy_version == None`。
- **未改动常量**：diff 仅 6 行，`max_chunk_bytes: 6000`、`max_output_tokens: 8192`、`request_timeout_ms: 60000` 在 live 与 local 两分支均逐字保留；`schema_version`、`endpoint`、`model`、`credential_mode`、`credential_env`、`transport_mode`、`reasoning_effort`、`usage_ledger` 均未变。
- **重试与旧 run 保护未改**：workbench.rs 除上述 6 行外无其它改动；预算/unknown/旧 run 保护相关代码不在 diff 内。
- **语义正确性**：`None` 并非「无策略」。`production_compile::create_scoped`（mod.rs:70-73）对**新建** run 把 `None` 提升为 `ANCHOR_REQUEST_STRATEGY`(v3)，而 `CompileConfig::strategy_version()`（model.rs:50-67）对**历史保存**配置把 `None` 解释为 v1。因此 local 保持 `None` 是「不改变既有语义」的保守选择，live 显式 `Some(6)` 才是真正启用 v6。该区分与实现报告描述一致。
- 已核实 `INDEXED_REQUEST_STRATEGY = 6`（model.rs:12），`strategy_version()` 接受 1..=6、拒绝 0/7/99/u32::MAX，既有测试 `indexed_v6_is_explicit_and_missing_historical_strategy_stays_v1` 覆盖。

## 4. 审查项 3：page-34-saved.json 与页 35-38 覆盖缺口

### 4.1 page-34-saved.json 确与 unit.page_sha256 对应（已独立证实）

本审查直接从只读 `corpus.sqlite` 取出页 34 的 `page_json` 做三方比对：

```
corpus.sqlite pages.page_json (页 34) : 28824 字节，无结尾换行，sha256 = e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44
fixture page-34-saved.json          : 28825 字节（多一个结尾 LF），去尾换行后 sha256 = e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44
units.json unit[34].page_sha256     : e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44
逐字节比较：db page_json 等于 fixture 去尾换行 → True
```

即 `page-34-saved.json` 就是真实保存字节本身（仅文件末尾多一个 LF），SHA 与 `unit.page_sha256` 严格对应。测试用 `saved.strip_suffix` 去尾换行后断言 `sha256 == unit.page_sha256`，再写入合成 corpus 并调用生产 `corpus::page_revision`，通过 `checked_page`（store.rs:309-386）的字节摘要守卫。**该断言不是自证**：摘要值来自真实 DB，且 `checked_page` 会独立重算 `sha256(raw.as_bytes()) != sha → CORPUS_PAGE_CHANGED`。

### 4.2 页 35-38 无 saved-byte 覆盖——已如实列为未验收

- 实现报告第 3 节明确写出：「仅页 34 有真实保存字节 fixture；页 35-38 的 `corpus::page_revision` 摘要守卫未单独用真实保存字节覆盖。」
- manifest 亦如实记录 35-38 的 `saved_page_sha256`（400709/34043/49607/53492 字节），但未声称已用其做测试。
- 本审查复核：真实 corpus.sqlite 中页 35-38 的 `page_sha256` 列确实等于各自 `sha256(page_json)`，即摘要守卫在真实数据上成立；缺的是**测试内**的覆盖，不是数据本身有问题。
- 该缺口属可接受边界（见 P1-1），且报告未把它包装成已验收。

## 5. 审查项 4：是否为通过而改语义 / 换错误码 / 漏负面用例

### 5.1 无语义放宽、无错误码替换

- 对 indexed_tests.rs 执行 `git diff -U0 | grep ^-` 仅输出一行，且是被替换的模块级 doc 注释（由「Authored, in-memory v6 fixtures only」改为加入 `and frozen real-page`）。**没有任何既有断言被删除或弱化。**
- 错误码均为生产真实码，未替换为更易通过的值：
  - `COMPILE_EVIDENCE`（锚点身份/编号区间）、`COMPILE_BINDING`（request_id）、`CORPUS_NOT_FOUND`、`CORPUS_PAGE_REVISION_NOT_FOUND`、`SOURCE_INVALID_ID`（既有测试）。
  - 生产对应实现已逐条核对：`indexed_anchors::build` 的 source_id/page_number 不符 → COMPILE_EVIDENCE；`span()` 逆序/越界 → COMPILE_EVIDENCE；`expand_with` request_id 不符 → COMPILE_BINDING；`check_page_number` 查不到来源 → CORPUS_NOT_FOUND；`page_revision` 无匹配摘要 → CORPUS_PAGE_REVISION_NOT_FOUND。
- 实现报告第 1.1 条 5 记录的 `SOURCE` 改 `Uuid::new_v4()` 经复核为**必要且正确**：`check_page_number` 首行 `crate::source::invalid_id(id)` 会以 `SOURCE_INVALID_ID` 拒绝非 UUID v4 的 `authored-indexed-source`，原断言永远走不到 `CORPUS_NOT_FOUND`；改用合法但未登记的 UUID v4 后才能真实覆盖「来源不存在」分支。这是**加强**而非放宽。

### 5.2 负面用例盘点

真实页新增覆盖：逆序区间、越界区间、request_id 不符、page.source_id 冲突、摘要不符、未登记来源。既有 25 个测试另覆盖：编号重复文本的显式出现选择、gap/overlap/长度变化不重定位、384 字节上限（含端点）、整单元多锚点拒绝、空白-only 拒绝、非字符串 source_id、legacy 页无 source_id、OCR block label 对齐、JSON 截断/非末包络、必填字段/多余 quote/非法数值类型严格性、relation 闭合性、schema 序列化无 quote 残留。

未发现「为了通过而删掉负面用例」的痕迹。

### 5.3 真实页负面覆盖的薄弱点（见 P2）

真实页测试只对页 34 做 `corpus::page_revision` 负面（摘要不符/未登记来源），未对页 35-38 做；且真实页未覆盖「多锚点覆盖整单元」「空白-only 编号」两类拒绝（这两类由合成 fixture 覆盖）。属覆盖分布问题，非正确性问题。
## 6. 审查项 5：实现报告是否夸大

逐条核对实现报告的措辞，未发现夸大：

| 报告表述 | 核实结果 |
| --- | --- |
| 「未发任何真实模型或网络请求」 | 属实。本审查复跑亦为纯离线；测试内 endpoint 为 `http://127.0.0.1:1/v1/chat/completions`，无 send 调用 |
| 「不证明真实 PDF 解析、模型抽取正确率或科学正确性」 | 明确写出，且 fixture 的 atom 内容为自造文本（「自造概念」「自造、尚未科学核验的解释」），不含任何科学断言 |
| 「仅页 34 有真实保存字节 fixture；页 35-38 未单独覆盖」 | 如实（见 P1-1） |
| 「桌面仅验证配置构造与断言，未运行真实桌面安装版流程；live v6 的真实端到端行为未在本轮验收」 | 如实。桌面测试全部为 `compile_config` 纯函数与本地文件系统断言，无真实 GUI、安装版或网络 |
| 「page-34-saved.json 由并发代理加入 fixture 目录（本轮未重新生成、未改 manifest 哈希）」 | 如实披露来源，且 manifest 哈希经本审查复算与实际文件一致 |
| 报告第 2 节贴出的测试输出 | 与本审查独立复跑结果一致（27/27、20/20） |

报告未把离线测试表述为真实模型通过、科学质量通过或安装版通过。

## 7. 问题清单

### P0（阻断）

无。

### P1（应在下一轮补齐，不阻断本次离线实现验收）

**P1-1 页 35-38 的真实保存字节摘要守卫未被测试覆盖。**

- 现状：只有 `page-34-saved.json` 进入合成 corpus 并被 `corpus::page_revision` 校验；页 35-38 的 `checked_page` 字节摘要守卫在真实保存字节上无测试覆盖。
- 独立复核结论：真实 `corpus.sqlite` 中页 35-38 的 `page_sha256` 列确实等于 `sha256(page_json)`（400709/34043/49607/53492 字节），数据本身自洽；缺的只是测试内覆盖。
- 风险：若未来 `checked_page` 对大体积页（例如页 35 的 400 KB，含 2217 个 region）出现与 16 MiB 上限、region 坐标越界或 `assets()` 相关的回归，页 34（28 KB）无法暴露。
- 建议：补 `page-35-saved.json`（或 36-38 中至少一页大体积页）进 fixture 与 manifest，并对 5 页统一走一遍 `corpus::page_revision` 正例与摘要不符负例。manifest 已记录 35-38 的 `saved_page_sha256`，补测时可直接据此校验，无需重新访问证据集。
- 归属：已在实现报告第 3 节如实列为未验收，故不构成「隐瞒」，仅作为下一轮验收项。

### P2（记录性，不影响结论）

**P2-1 第二个测试手工搭建了简化 corpus schema。**

`real_berg_page_identity_and_saved_sha_mismatches_are_rejected` 用 `db.execute_batch(CREATE TABLE …)` 自建 `metadata`/`sources`/`pages`/`page_revisions`，其中 `sources` 只有 `(source_id, page_count)` 两列，而生产 `sources` 有 12 列（含 `display_name NOT NULL`、`selected_path NOT NULL`、`byte_length NOT NULL`、`status NOT NULL`、`created_at NOT NULL`）。

- 影响评估：被测路径 `Repository::page_revision` → `check_page_number` 只查 `SELECT page_count FROM sources`，`page_revision` 本身只查 `pages` 与 `page_revisions`；而 `pages`/`page_revisions` 两表在本测试中与真实 schema 的列**完全一致**（已对照只读 corpus.sqlite 的 `sqlite_master` 核实）。`summary()` 的 9 列查询不在该路径上。故断言有效，但 schema 保真度低于真实库。
- 建议：改用生产 `corpus::Repository::open(project, true)` 初始化，或至少把 `sources` 建表语句与生产对齐，避免未来 `check_page_number`/`page_revision` 增加列或 JOIN 时测试静默失效。

**P2-2 `page-34.json` 精简 fixture 自带的 `page_sha256` 字段不等于其自身字节摘要。**

`page-34.json`（22123 B，SHA 4930d6a4…）内含 `page_sha256: e087d2b7…`，后者是**真实保存字节**的摘要，不是该精简文件自身的摘要。

- 影响评估：v6 的 `indexed_anchors::build` 与 `prepare_request` 都不重算页字节摘要（该守卫只在 `corpus::checked_page` 内），因此不会造成错误通过；实现报告第 1.1 条 2 与 manifest `selection.omitted` 已明确说明该语义。测试也未对该字段做「文件字节摘要」断言。
- 建议：可在 manifest `selection` 里加一句「精简页的 `page_sha256` 字段沿用真实保存摘要，不代表本文件字节」，以免后续维护者误用。

**P2-3 `unit_snapshot_sha256` 的 `bytes` 字段是 UTF-8 字节数，与 SQLite `length()` 的字符数不同。**

manifest 记 34 页 `bytes: 2720`，而只读 DB 中 `length(units_json)` 返回 2718（字符数）；UTF-8 字节数为 2720，与 manifest 一致。SHA256 两者一致（a9a8edb7…）。

- 影响评估：manifest 数值正确，但字段名 `bytes` 易被误读为 SQL `length()` 结果。建议改名为 `utf8_bytes` 或加注。

## 8. GO / NO-GO

**GO**

依据：

1. 测试确实调用生产 `prepare_with_source_page` / `decode` / `corpus::page_revision`，与 `mod.rs:678`、`mod.rs:889`、`store.rs:1393` 的生产调用点同源，无伪造、无绕过、无 mock 替身。
2. 真实页输入未被改写：5 个 unit 与只读 `compile.sqlite` 逐字段完全一致；5 个精简页的 text/geometry/rotation/issues/尺寸/status/身份与只读 `pages-34-56.json` 完全一致；region 为真实非空 region 的逐字子集，ordinal 未重编号；LF 拼接严格等于 page.text；页 34 精简页与真实保存页产生的 62 条 region hint 及 bbox 完全相同。
3. v6 wire 输入 request_id 绑定成立（正例 binding 全等、负例 COMPILE_BINDING）。
4. 候选编号切片与严格 quote 未被放宽：`indexed_anchors.rs`、`compact_evidence.rs`、`provider.rs` 的 quote 与锚点逻辑均不在 diff 中；v6 仍 `precise_quotes = true`。
5. 桌面 live `Some(6)`、local `None` 均由测试同时断言；60000ms / 6000 / 8192 及重试、旧 run 保护逐字未改。
6. `page-34-saved.json` 经三方比对确为真实保存字节（去尾 LF 后与只读 `corpus.sqlite` 的 `page_json` 逐字节相同，SHA 等于 `unit.page_sha256`）。
7. 页 35-38 的 saved-byte 缺口被实现报告如实列为未验收，未包装成通过。
8. 无语义放宽、无错误码替换、无负面用例删除；报告未把离线测试夸大为真实模型、科学质量或安装版通过。
9. 本审查独立复跑：CLI 27/27、桌面 20/20、`cargo fmt --all -- --check` 退出码 0。

P1-1（页 35-38 saved-byte 覆盖）作为下一轮验收项，不阻断本次离线实现验收；P2-1/2/3 为记录性改进建议。

## 9. 未核实项

以下内容本审查**未**核实，不构成通过声明：

- **真实模型端到端行为**：未发任何真实模型或网络请求；live v6 在真实 DeepSeek-Flash 端点上的抽取结果、quote 命中率与科学正确性均未验证。
- **桌面安装版流程**：未安装或卸载、未启动真实桌面 GUI；仅验证 `compile_config` 纯函数与本地文件系统断言。
- **旧 run 1281b9e5 的重试/恢复/导出**：未执行，按指令禁止；本审查只读取其只读快照（corpus、pages、compile.sqlite 与 manifest）。
- **PDF 解析链路**：fixture 来自已解析的 corpus 快照，未重新解析 Berg PDF，因此解析正确性不在本次范围。
- **页 35-38 的 `checked_page` 完整校验**：仅在只读 DB 上核对了 `page_sha256` 等于 `sha256(page_json)`，未在测试内用真实保存字节跑一遍 `corpus::page_revision`（P1-1）。
- **页 39-56**：fixture 只覆盖 34-38；其余 18 个被选页未纳入本轮离线测试。已核对 23 个被选页的最大页文本为 4538 字节（页 46），均未超过 `max_chunk_bytes = 6000`，故 v6 分片不会因页体积触发预算错误；但该结论基于只读快照文本长度，未做 prepare 实跑。
- **`cargo check --workspace` 与 `cargo test --workspace`**：本审查按派发范围只复跑了两个指定测试目标与 `cargo fmt`，未做全工作区回归。
- **dev-log 账本改动**：`dev-log/DONE.md`、`STATUS.md`、`TODO.md`、`tasks.json` 在工作区有未提交改动，不属于本审查对象，未核实其内容与合规性。

## 10. 审查边界声明

- 本审查只写入本文件 `doc/validation/assets/B19-T03-real-indexed-implementation-review-20261209.md`，未修改任何产品源码、实现、fixture、账本或其它文档。
- 未执行真实模型或网络请求、旧 run 重试/恢复/导出、安装卸载、git commit/push、OV 调用。
- 对只读证据集的访问仅使用 `mode=ro` 打开 SQLite 与只读文件读取，未改变其状态。
