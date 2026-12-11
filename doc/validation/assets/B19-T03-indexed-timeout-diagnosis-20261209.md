# B19-T03 真实 Berg 固定页 v6 / 超时独立只读诊断（2026-12-09）

## 结论与证据范围

**真实失败 run 不是 v6，而是显式持久化的 v3。策略 6 的离线协议实现已存在，不能把它当作已真实执行、已通过或已证明能解决超时。** 本轮在权威树 `/home/lyinn/project/Noetome-mainline` 的 HEAD `ee34d412230e90df3b59344b5edae88f7b22aef5` 上只读检查；当前报告落盘时 HEAD 为 `9985826146a0baf90364b47a09050c4d452a42ad`，仅在上述诊断基线后追加文档提交；本报告中的源码引用仍固定按 `ee34d41` 核对；先读取 `doc/execution/B19-T03_PDF_LIVE_HANDOFF_20261209.md`、`doc/execution/B19-T03_EXECUTION_20261209_DIESW.md`、`dev-log/tasks.json` 与 `doc/standards/TESTING.md`。账本中 B19-T03 当前为 `in_progress`（`dev-log/tasks.json:5717-5721`），完整任务仍未完成。

没有发起网络或真实模型请求，没有启动、恢复、重试或导出旧 run，没有改产品、安装、生产 Vault 或账本。真实输入来自既有固定页导出、SQLite 查询的只读快照和 attempt 原件；本报告不是科学质量、真实模型或安装生命周期通过证据。

### 最短结论

1. **页 34、35 是 `EXTRACT_TIMEOUT`，页 36–38 是 HTTP 200 后的 `COMPILE_EVIDENCE`，严格分开处理。** 前者没有模型响应，不能归因为引文错误；后者是模型改写/拼接的 quote 在固定单元中不存在，不能归因为网络超时。
2. **v6 的最小方向是应用拥有的编号锚点，而非自动修复错误 quote。** 请求只发送带编号的固定页原文及可选保存的坐标；模型只返回 claim 与一基含端点 `first/last` 编号；应用恢复逐字连续切片、绝对 UTF-8 偏移与 SHA，再执行原有严格校验。
3. **原诊断基线的桌面没有显式 v6 或超过 60s 的配置入口。** live/local 均为 `request_strategy_version: None`、`request_timeout_ms: 60000`、`max_output_tokens: 8192`；live 另有 `reasoning_effort: "none"`。后续 424aaa1 只将 live 改为显式 Some(6)，local 仍为 None；非本地生产的 60s 上限未放宽。
4. **真实五页的文本/区域数据满足构造 v6 锚点的基础条件，但原诊断没有执行生产 `prepare_with_source_page` 对真实页的直接离线调用。** 后续 424aaa1 已加入 Berg fixture 和真实页离线测试（27/27），仅证明离线协议行为，不证明真实模型或安装版闭环。

## 1. 固定证据与两类失败

### 1.1 身份、版本和原件

- 项目 `8844840f-0e69-4be3-9eaa-e4f65adf4a11`；run `1281b9e5-5981-4fd4-877e-fa69681e59ed`；source_id `5b5d5b38-0081-4dfc-bc75-7e3d841d1fda`；Berg PDF SHA256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`。选择物理页 34–56，共 23 页；实际终态 failed，0 confirmed、5 failed、0 concepts/atoms/evidence（`query/post-exit/status.json:18-59`）。证据根是 `D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045`。
- 该 run 的 `request_strategy_version=3`，不是 6；原请求 body 的 model 为 `DeepSeek-Flash`，`reasoning_effort="none"`，`max_tokens=8192`，`stream=false`。`create_scoped` 对缺省策略归一化为 3（`crates/noetome-cli/src/production_compile/mod.rs:64-74`）；缺字段历史配置按 1 解释，显式 1–6 保留（`crates/noetome-cli/src/production_compile/model.rs:50-67`）。
- 新 run 的每单元 attempt 至少 1、至多 2（`crates/noetome-cli/src/production_compile/store.rs:31`）；服务/协议失败关闭继续调度，重开本身不解除（`crates/noetome-cli/src/production_compile/mod.rs:440-455`）。真实请求 5 次、连续失败保护 `COMPILE_UNIT_FAILURES`；不能通过恢复旧 run 或自动重发掩盖失败。

### 1.2 逐 attempt 的实际分类

| 物理页 | request_id | receipt / response | 原响应的可复核结果 |
| --- | --- | --- | --- |
| 34 | `099c6f42-2cee-48e0-b37c-f5ae910da352` | `EXTRACT_TIMEOUT`；`status:null`、`complete:false`、`network_attempts:1`、0 B | 无 HTTP 响应，不能声称 quote 或 claim 失败 |
| 35 | `b91989f9-2a4a-4fc2-85b0-081d007bceb3` | 同类 `EXTRACT_TIMEOUT`，0 B | 同上 |
| 36 | `d18af6f2-6320-4283-afa6-53e0ba7783cb` | HTTP 200，finish=stop | 16 evidence；13 quote 精确唯一；`ev_1/ev_11/ev_16` 0 次出现 |
| 37 | `35107420-2d67-4de5-9dbb-5715089e5896` | HTTP 200，finish=stop | 17 evidence；15 quote 精确唯一；`tmp_evidence_16/17` 0 次出现 |
| 38 | `1278dd8d-6398-4f0b-8775-aa4a9c295dd2` | HTTP 200，finish=stop | 14 evidence；11 quote 精确唯一；`e6/e12/e14` 0 次出现 |

原件位于 `D:/Noetome/.artifacts/b19-t03/ui/projects/pdf-fidelity-917332b-live/.noetome-compile/runs/1281b9e5-5981-4fd4-877e-fa69681e59ed/attempts/<request_id>/{receipt.json,request-body.json,response.bin}`；离线分类清单是 `D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045/query/post-exit/offline-failure-audit.json`（**整个文件共 175 行**，不是数组逐行映射：`attempts` 是 5 个对象，`wc -l` = 175；对象在数组中的实际顺序是页 **34、38、37、35、36**，因此本报告不按行号定位单个 attempt，只按 `page` / `request_id` 字段逐项对账）。36–38 页响应的 request_id 与 binding 均匹配各自请求，证据 ID 在各自响应内唯一；**但 v3 最终 gate 仍因缺失 quote 整单元失败**，不是可以用其他 ID 或 200 状态放行的成功。

### 1.3 八条失败引文的逐条归因

判定口径与网络无关：只看「固定单元文本里是否存在该连续逐字串」。严格 gate 是 `crates/noetome-cli/src/production_compile/precise_evidence.rs:31-89` 的 `verify_quotes`（该文件共 89 行）：`:43-52` 先要求证据是固定单元内的非空 UTF-8 字节半开区间、`:53-59` 要求偏移落在字符边界；`:66` 先比较应用提供的 anchor 切片是否已等于 quote，否则 `:69-72` 用 `find(quote)` 要求该逐字串在单元内确实存在，`:73-77` 以「前进一个字符（`start + first_char.len_utf8()`，`:74`）而非前进一个匹配」检测含重叠在内的重复出现（`:75`），再由 `:81-84` 计算绝对偏移 `excerpt_start_byte = unit.start_byte + start`、`excerpt_end_byte = unit.start_byte + end`；`:86` 从实际原文切片计算 SHA256，绝不替模型改写 quote。八条 `failed_quotes` 实际分成两类：

| 类型 | 条数 | 判定 | 可复核依据 |
| --- | ---: | --- | --- |
| 仅换行位置不同 | 2（36 页 `ev_1`、37 页 `tmp_evidence_16`） | `unit.text.count(quote) == 0`；空白归一化（`re.sub(r'\s+',' ')`）后命中 **1** 次 | 逐字对照见下，字节数与 SHA256 一致 |
| 单元内物理不连续 | 6（36 页 `ev_11`/`ev_16`、37 页 `tmp_evidence_17`、38 页 `e6`/`e12`/`e14`） | 空白归一化、断词连字符合并、NFKC 之后仍为 **0** 次 | 归一化后 quote 的全部字符都能在单元中找到（覆盖率 100%），但被插入文字切成不连续片段 |

#### （a）仅换行位置不同——不是内容改写，也不是 PDF 文本层污染

**36 页 `ev_1`**（quote 197 字节，SHA256 `c11fba39ff7468853570e97e3b6b2406a0b63a705c45a64b699ca0b2ae51f639`；单元 `9124d1ef-2081-4198-8556-8b0f84897765`，3525 字节，SHA256 `eb063e57084b09f7e909053401b82b70ed0d6b3f9b0797f074d9c7fbd369741a`）

- 模型 quote 原文（`\n` 表示换行）：`the set of chemical transformations that converts glucose and oxy-\ngen into carbon dioxide and water is essentially identical in simple bacteria such\nas Escherichia coli (E. coli) and human beings.`
- 单元原文对应段（字符 479–676，197 字节）：`the set of chemical transformations that converts glucose and oxy-\ngen into carbon dioxide and water is essentially identical in simple bacteria\nsuch as Escherichia coli (E. coli) and human beings.`
- **两者的 `oxy-\ngen` 完全一致**，断词连字符并未被改写。唯一差异是第二个换行的位置：quote 在 `such` **之后**换行（换行下标 `[66, 149]`），单元在 `such` **之前**换行（换行下标 `[66, 144]`）。
- 结论：模型重建的 quote 与单元原文**仅在换行位置不同**，精确匹配失败（`count=0`）、归一化空白后命中 1 次。**不得描述为「把 `oxy-\ngen` 改成 `oxygen`」——该转述与原件不符。**

**37 页 `tmp_evidence_16`**（quote 63 字节，SHA256 `8b0c7b41a2fe00b579b57349351748e004dc6a3a63934e64d2c754e755baf239`；单元 `15892012-b9c2-40a6-a1d9-cc525d1e5737`，2615 字节，SHA256 `03cc40e8523080a2542709c5e94b7dd19895130ec3b4a4cb24fefbe6d05ca36a`）

- 模型 quote 原文（`\n` 表示换行）：`These bases can\nbe arranged in any order along a strand of DNA.`
- 单元原文对应段（字符 2263–2326，63 字节）：`These bases can be arranged in any order along a strand of DNA.`
- 单元该段**内部没有任何换行**（`unit_nl_idx=[]`），quote 在 `can` 之后多出一个换行（`quote_nl_idx=[15]`）。词序、标点、字节数完全一致。
- 单元上下文对照：前文为 `…Thus, each monomer of DNA\nconsists of a sugar–phosphate unit and one of four bases attached to the\nsugar. `；后文为 `\nbase\nbase\nbase\n1\n2\n3\nO\nO\nO\nFIGURE 1.4 Covalent structure of\nDNA. Each unit of the polymeric structure\nO\nO\nO\nO\nO\nO\nO\nis composed of a sugar (deoxyribo…`。该句在原书跨行，模型按阅读习惯重建了换行。
- 同样精确 `count=0`、空白归一化后命中 1 次。

#### （b）单元内物理不连续——pdfplumber 双栏/图注插入所致，不是引到别页

六条在空白归一化、断词连字符合并、NFKC 之后仍为 0 次。归一化后 quote 的全部字符都出现在同一单元内（覆盖率 100%），但被**本单元内部**的其它文字切成不连续片段；三页 `wrong_unit` 均为 0，说明模型没有引到别页。

| 页 / evidence_id | quote 字节 / SHA256 | 单元内被插入的文字（归一化后偏移） | 覆盖 |
| --- | --- | --- | ---: |
| 36 / `ev_11` | 117 / `88d19025c08cc9b306c8486d91059876047272ae21143b2ffd3d00038f941d05` | `BACTERIA EUKARYA ARCHAEA `（`[2226:2251]`） | 117/117 |
| 36 / `ev_16` | 193 / `f9d762d1aa91d772dea2d06adc51a95482b60c6662d0d17cded9f1a6c518fd8e` | ` to examine the three-dimensional structures of biological`（`[3279:3337]`）、`macromolecules in great detail. Some of these structures `（`[3404:3461]`） | 193/193 |
| 37 / `tmp_evidence_17` | 229 / `5a444396228f9d064d9e2810acf530a266bfc3f73db691bc499008015f260eb7` | `– – – `（`[2572:2578]`） | 227/227 |
| 38 / `e6` | 260 / `0b64aa9707707784140c249da5d4b08b2aad574538099eb10ec952d3e4dce07d` | ` DNA proposed by Watson and Crick. The sugar–phosphate`（`[845:899]`） | 260/260 |
| 38 / `e12` | 150 / `43b5e5d91a3cc69ee7851dae188b7be2b0aefe559ddb89c03bc68549916f5335` | ` A T`（`[2459:2463]`）、`G C `（`[2537:2541]`） | 150/150 |
| 38 / `e14` | 121 / `5dbbb6618a18e3fca62c35fde9f9d23b804369c2b79d632d58b57d4c753283fd` | ` molecule is separated into two strands,`（`[2768:2808]`）、`each strand can act as the template for `（`[2883:2923]`） | 121/121 |

典型对照：38 页 `e12` 的 quote 是 Watson–Crick 那句连续原文，而单元内该句被图内碱基配对标注 `A T` / `G C` 切断；38 页 `e14` 被另一栏的 `molecule is separated into two strands,` 与 `each strand can act as the template for ` 切断；36 页 `ev_11` 被图 1.3 的 `BACTERIA EUKARYA ARCHAEA` 标签切断。**模型输出的是语义上正确、但在本页平面文本层里物理不存在的连续串**，因此严格 gate 判 `COMPILE_EVIDENCE`。这既不是模型「编造」，也不能笼统断言为 PDF adapter 错误；两类失败不得互相归因。

#### （c）`unit_text_in_request: false` 是离线清单的假阴性，单元文本确实完整在线上请求中

离线清单对 5 个 attempt 都记 `unit_text_in_request: false`，但这不是「单元文本未发出」。实测：

- `request-body.json` 是双层 JSON 编码：外层 body 的 `messages[1].content` 是一个 **JSON 字符串**，其内容才是内层 request JSON，单元文本位于 `request.unit.text`。因此对 `request-body.json` 原始字节做字面子串匹配必然失败：`t.encode('utf-8') in raw` 在 5/5 attempt 上为 False，单层转义（`json.dumps(text, ensure_ascii=False)`）在 5/5 上同样为 False。
- 原始 `request-body.json` 可复现两类字节表示：`json.dumps(text, ensure_ascii=False)` 的长度为 34/35/36/37/38 页分别 2261/2309/3610/2718/3107，5/5 均不直接出现在 raw；双层 `json.dumps(json.dumps(text, ensure_ascii=False), ensure_ascii=False)` 剥离最外层引号后，长度分别 2324/2346/3695/2821/3195，5/5 均在 raw 完整命中。保留最外层引号时长度为 2326/2348/3697/2823/3197，因边界不匹配而不命中。
- 同样可复现的是完整内层请求字符串的外层表示：`json.dumps(inner, ensure_ascii=False).encode()` 在 5/5 raw 完整命中，长度分别 6805/6807/8181/7302/7676；外层改用 `ensure_ascii=True` 后仅 35 页命中，34/36/37/38 页因非 ASCII 转义而失败。这里 inner 是 `outer["messages"][1]["content"]` 的字符串，不是解析后的对象。
- 更强且不依赖字节搜索的证据是：解析 `inner` 后，5/5 的 `sha256(text.encode())` 与清单 `unit_text_sha256` 一致，且 5/5 满足 `page.text[excerpt_start_byte:excerpt_end_byte] == text`。因此 `unit_text_in_request:false` 仍是离线清单字面子串口径的假阴性，不能据此说正文未发出。字节比较须按 JSON 字符串实际书写形式剥离最外层引号，不能把未剥离形式的不命中误作正文缺失。

## 2. 真实固定页与生产 v6 prepare

### 2.1 本轮对固定页的实际离线检查

只读读取 `D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045/corpus/pages-34-56.json`，对每页直接以 Python 标准库 JSON、UTF-8、hashlib 计算；核对 `query/post-exit/units.json` 的 `items` 身份与固定正文 SHA。五页原 v3 单元都是 `start_byte=0`、覆盖整页，身份为：

| 页 | 原 unit_id | page_sha256 | 页正文字节 | 非空 text region / 最长 region（字节） |
| --- | --- | --- | --- | ---: |
| 34 | `2408ab7e-f5ef-4611-abdc-f3ea6d913e2e` | `e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44` | 2198 | 62 / 76 |
| 35 | `c640aef4-312b-46f8-aba0-8c10250aba7a` | `b85b67e5c8fde7b739934be4a0a32642fde7568f6ab4894e289432511cd43103` | 2272 | 36 / 95 |
| 36 | `9124d1ef-2081-4198-8556-8b0f84897765` | `45879337b8b84f93d6854d5fc2ae028311991c9b6a2a10f4fc15bcae1945e971` | 3525 | 84 / 91 |
| 37 | `15892012-b9c2-40a6-a1d9-cc525d1e5737` | `82d006863b59043bf2cd7ecd931c209af3c2889cb457630117990e0e0bfe079f` | 2615 | 102 / 80 |
| 38 | `d3319ee5-a345-44fa-87ac-2325b7d25651` | `fd5f25ed6319123b08f6ae2e8584741d6904546a24a6e15ad4b948741b0f5f27` | 3019 | 87 / 92 |

`page_sha256` 是页身份摘要，不等于 `sha256(page.text UTF-8)`，两者不可互换。例如页 34 的 `page_sha256` 为 `e087d2b7…`，其正文 UTF-8 SHA256 为 `548e53fa…`；后者对应固定单元的 `excerpt_sha256`。

实际检查结果：五页 `source_id/page_number` 均与上述固定身份一致；`page_sha256` 与 unit 固定摘要一致；正文 SHA 分别与 unit `excerpt_sha256` 一致。每个 region 有唯一 ordinal；非空 text region 以 `\n` 串接后逐字等于 page_json.text；最长 region 小于 `MAX_ANCHOR_BYTES=128`（`indexed_anchors.rs:5`）。这只证明输入及对齐基础，**不是生产 prepare 已运行或模型能遵守编号的证明**。

### 2.2 `prepare_with_source_page` 的真实生产路径

- 新请求从 `corpus::page_revision` 按 source_id、物理页和固定 page_sha256 取固定页（`production_compile/mod.rs:656-697`；`corpus/store.rs:410-440` 不静默切换当前页），再调用同一个 `provider::prepare_with_source_page`（`mod.rs:678-686`）。请求体/响应原 SHA、单元身份、固定输入字节核对在 `mod.rs:689-697` 与 `store.rs:1104-1141`。
- 原响应接收和提交重验同样调用 `prepare_with_source_page`（`mod.rs:869-904`；`store.rs:1360-1417`）。准备字节变化会拒绝，候选需重新 decode 且与原请求一致，不能只在测试里构造另一套协议。
- `provider.rs:160-217` 是统一入口：v6 缺固定页直接 `COMPILE_EVIDENCE`；v1–v5 保留原请求字节/binding/strategy/units。固定页锚点构造在 `indexed_anchors.rs:23-99`：核对页号、source_id、单元是固定页原始 UTF-8 切片；按 UTF-8 字符边界和 128 字节上限切分，保留原始空白/符号/LF，跨 region 边界仅保留已有几何提示。
- `aligned_regions` 先尝试历史 text regions，再尝试原非空 regions；`align_regions` 逐 region 核对 `\n` 和精确原文切片（`indexed_anchors.rs:156-212`）。bbox 只在有限数值、合法面积和页边界内时保留；`bbox_scope` 不冒充精确几何（`indexed_anchors.rs:215-237`）。错误几何降级为无 bbox，**不能修复文字或推断图像含义**。
- `provider.rs:227-240` 构造 `source_lines:[[编号,逐字文本,(可选 bbox)]]`；`compact_evidence.rs:25-28` 是 v6 的 `INDEXED_INSTRUCTION` 提示词，要求只返回 request_id 和 atoms，claim 的 evidence 只给 relation、first、last；它不是 schema 定义位置。真实 `indexed_schema` 在 `:123-133`（required `:126`、properties `:127-131`），严格反序列化 `parse` 在 `:202-209`，请求绑定在 `:222-224`，唯一固定单元与字节边界在 `:225-239`，`expand_indexed` 在 `:166-200` 按编号恢复 quote/offset/SHA。编号引用经 `indexed_anchors.rs:104-154` 验证：从 1 开始、含端点、连续相邻、至多 4 锚、384 字节、非空；多锚不能覆盖整单元；不搜索、不重定位、不自动纠正。最终仍运行 `precise_evidence::verify_quotes` 与既有候选校验（`provider.rs:347-376`），不是放宽 quote。
- v6 沿用句末边界切分，配置 `max_chunk_bytes` 原样传入生产 `chunks`（函数 `production_compile/mod.rs:308-386`，实际调用 `:575-581`）；本树没有 2000 字节硬上限。桌面该值为 6000，大于五页各自 2198–3525 字节，所以按这些固定页和当前桌面配置，**不能宣称 v6 会每页拆成两个单元或产生十个请求**。若用 `indexed_tests.rs:13-27` 的 2048 synthetic 配置，五页才可能拆成两个单元，实际切点仍由句末/换行规则确定。交接文档的 2000 字节/十请求说法与当前生产实现不符，不能作为预期。`:237-239` 是固定单元边界错误的返回尾部；应用负责 claim/atom 与局部临时 evidence ID 的机械映射主体为 `compact_evidence.rs:240-298`；编号只定位证据，不是语义真实性或科学核验结论。

## 3. 桌面策略、60s 与重试门

- 桌面 `workbench.rs:325-339` 的 `compile_create_scoped` 只把 `compile_config(ledger, provider)` 传给 CLI。live/local 两个分支见 `workbench.rs:847-884`：strategy 都是 `None`，timeout=60000，max_output_tokens=8192；live 为 `reasoning_effort="none"`。`Some(6)` 的显式选择会保留（`model.rs:50-67`），但桌面原诊断基线没有该选择，不能由旧 run 的缺省 v3 推出桌面已经是 v6；后续 424aaa1 将 live 显式设为 Some(6)，local 仍 None。
- `provider.rs:116-132` 对 live/test 还限制 `max_output_tokens<=8192`、`request_timeout_ms<=60000`；`extraction_api_config.rs:346-380` 的已保存模型选择配置门也限制 timeout 1–60000、max_output_tokens 16–8192。60000 是硬配置门，不是提示词或 UI driver 可以绕过的超时。
- 34/35 是 v3 旧单元且未完成，不能以“加大超时后重放旧 response”验收。若批准延长，需同步更改桌面和 CLI/配置门的显式限制，并测试仍拒绝自动重试；60s 是否应改为某具体值不能由本轮两个样本推断。
- 36–38 均 finish=stop，completion_tokens 分别 3712/3954/3660，无 length 截断；因此这三例不能靠盲目加 output token 解决缺失 quote。8192 是否足够覆盖新的 v6 分页请求仍必须实测，且不能恢复旧的未知预算预留。
- 现有桌面断言只检查 live/local 的 8192、60000、strategy None（`workbench.rs:1366-1412`），以及 launcher/ledger 路径保护（`workbench.rs:1460-1511`）。没有覆盖显式 v6 或超时配置变更。

## 4. 最小实现与离线测试建议（尚未实施）

### P0：先把真实固定页接入生产准备器的离线 fixture

1. 在`production_compile` 内部增加窄的 `#[cfg(test)]` fixture 测试模块，直接调用 `provider::prepare_with_source_page`，不复制生产 prompt、不通过 HTTP、不调用模型。读取上述五页**只读副本**和既有 unit 身份；保存 page/unit/region/请求体的 SHA、字节数、绝对区间和 `source_lines` 索引。真实教材 fixture 的许可/存放由主代理另行确认；不要把整本 PDF 或私人生产 Vault 提交仓库。
2. 先验证旧整页 Unit 输入可构造合法编号锚，随后测试由真实生产 `chunks(...,6)` 在明确配置下得到的单元：页内 offset 正确、请求只含编号文本、无原文备份或旧 concept 上下文泄漏、模型端看不到伪造页身份。桌面 6000 字节配置应保留五个整页单元；另以明确 2000 字节测试配置覆盖拆页，保存实际请求哈希和切分点，不预设单元数或请求数。
3. 对真实页增加 claim 编号解码的**人工 authored 响应**：合法连续 first/last、重复文本的明确 occurrence、0/越界/reverse/gap、超过 4 锚/384 字节、跨单元、错 request_id/binding、缺 supports、伪造 ID/quote/verification 均须拒绝。既有 synthetic 已覆盖这些类别的多数协议约束，但真实 Berg fixture 的直接生产调用仍缺失。

### P0：v6 失败与超时的隔离回归

- 保留现有 `EXTRACT_TIMEOUT` 语义测试（`extraction_api_transport.rs:388-430`，`timeout_and_cancel_drop_future_and_keep_partial_body`），用本地测试 transport 在 1ms 截止产生无响应与部分响应；断言不进入 claim decode、不写 confirmed、不释放未知预算。不得以 synthetic 结果宣称真实超时已解决。
- 用本地 test transport 构造合法 HTTP 200 但 quote 改写/缺失的旧式候选，断言 `COMPILE_EVIDENCE`；用编号型合法响应断言恢复切片/SHA 后仍跑严格 gate。把这两种 case 与连续失败、attempt<=2、停止调度、重开不自动重试组合测试，避免“修复引文却绕过超时保护”。
- 若本轮结论是先在桌面显式选 v6：给 `compile_config` 或受控测试 profile 增加明确 `request_strategy_version=Some(6)` 入口，而不是将缺省 None 静默改名。桌面 live/local、配置序列化、旧缺省/历史 run 保持不变各加测试。`None` 新 run 仍为 v3，显式 Some(6) 才启动 v6。

### P1：只有有实测理由才调整 60s/输出预算

- 先做**不发模型**的配置单测：允许值、上限/下限、非法值、重开持久配置不变、live/local 都验证；若产品决定放宽 60s，必须同时审视 `provider.rs:125-126`、`extraction_api_config.rs:377-380` 和桌面固定值，并保留预算和未知状态。不能仅改 driver 或测试环境变量。
- 真实 v6 的时延、finish/usage、编号合规率、召回/准确保留为后续新固定源、新 run 的验收项。只有 running 且至少 2 confirmed 才允许暂停；恢复、同快照导出和安装/阅读验收仍按 `B19-T03_EXECUTION_20261209_DIESW.md:18-25` 的依赖执行。

## 5. 本轮实际执行的检查

| 检查 | 实际结果 | 能证明 / 不能证明 |
| --- | --- | --- |
| `git rev-parse HEAD && git status --short` | HEAD=`ee34d412230e90df3b59344b5edae88f7b22aef5`；检查期间没有已显示的产品源码差异 | 核对权威树，不证明其他代理无并发变化 |
| `CARGO_TARGET_DIR=/tmp/noetome-indexed-diagnosis-target cargo test -p noetome-cli production_compile::indexed_tests --lib` | **25 passed, 0 failed**（974 filtered；0.01s） | 仅 synthetic v6 协议/字节行为；不证明真实 PDF、模型、网络或科学质量 |
| 标准库读取五份 receipt、request-body、response.bin；核对 request_id/binding、HTTP/response 长度、固定 unit quote | 34/35 timeout+0 B；36/37/38 200+stop；缺失 quote 和 exact-unique 数量如上；三页响应 binding 匹配 | 只读确认旧 v3 失败机制；不证明 v6 响应能通过 |
| 标准库读取 `pages-34-56.json`、`units.json`；计算 UTF-8 SHA、region 拼接/长度/ordinal | 五页身份和正文 SHA 匹配；62/36/84/102/87 非空 text regions；最大 76/95/91/80/92 字节 | 证明有构造锚点的数据基础；没有调用生产 prepare |
| `git diff --check` | 通过、无输出 | 不是编译或行为验收 |
| 5 个 attempt 的 `request-body.json` 解析 `messages[1].content` → `request.unit.text`，计算 SHA256 并与清单 `unit_text_sha256` 对账 | 5/5 精确一致；5/5 `page.text[start:end] == unit.text`；原始字节字面子串匹配 5/5 为 False | 证明单元文本完整在线上请求中，`unit_text_in_request: false` 是双层 JSON 编码造成的假阴性；不证明模型遵守引文约束 |
| 8 条 `failed_quotes` 的 exact / 空白归一化 / 断词连字符 / NFKC 四级出现次数与 `SequenceMatcher` 片段定位 | 仅 `ev_1`、`tmp_evidence_16` 归一化空白后命中 1 次；其余 6 条四级全为 0，覆盖率 100% 但被本单元内文字切断；三页 `wrong_unit=0` | 证明两类失败引文机制不同；不证明 adapter 应当如何修改 |
| `sidecars/corpus_pdf/worker.py` 的工作树字节、git blob 与 `.gitattributes` 核对 | 工作树 43932 字节 / SHA256 `0600ca92f842fdd45862cd7fbd8e3989c07253e05842c1ec2efff06beb49a5dc`（842 个 CRLF、0 个裸 LF）；`git show HEAD:…` 与 `git show 917332b:…` 的 blob SHA256 均为 `a20b3b7ab9fd22a5aeabe406b2172ef62dd026d2acf6e8cde7c3205d9be250a5`；`git status --porcelain` 与 `git diff` 对该文件均为空；`git check-attr -a` 为 `text: set`、`eol: lf`；工作树字节 CRLF→LF 后为 43090 字节且 SHA256 恰为 `a20b3b7a…` | 证明工作树与提交版的差异**只是行尾物化形式**，git 的 clean filter 归一化后判定为未修改，**不是未提交改动**；不证明安装运行路径实际执行的是哪种字节形式 |
| 既有二进制 `target/debug/deps/noetome_cli-bf0a5d603d6ce43f --list` | 同模块列出 25 个 `indexed_tests` | 用于交叉确认测试集合，不替代本轮隔离 target 实跑 |

## 6. 未验证边界与交接

- 本轮没有直接执行真实 Berg 页的 `prepare_with_source_page`；这是后续最小离线实现/测试的明确缺口。也没有真实 v6 run、没有编号响应、没有真实时延分布或延长超时的因果证据。
- 没有把 v3 响应重放进 v6，没有修改旧 run，没有释放 unknown/pending reservation，没有自动重试。v6 历史整章 `doc/validation/B19-T02.md:3-15,65-81` 的 100 confirmed/25 failed 与未达科学门属于另一 pin/run，不能证明当前 34–38 页通过。
- 没有验证 PDF adapter 是否应修改，没有统一修复换行、断词或图注；任何原文变更都需单独版本化并重新固定页 SHA。
- 工作树 `sidecars/corpus_pdf/worker.py` 为 CRLF 行尾（43932 字节 / `0600ca92…`），而提交 blob 为 LF（43090 字节 / `a20b3b7a…`），`git status` 判定为未修改。本轮**未能核实安装运行路径实际执行的是哪一种字节形式**，也未能核实为何在 `*.py text eol=lf` 下工作树仍为 CRLF；离线清单与 `corpus/pages-34-56.json` 记录的 `adapter_sha256` 均为 `a20b3b7a…`（LF 归一化后的提交版）。
- 没有运行完整 Rust/Python、Windows 原生、安装卸载/重装、暂停恢复、七类查询、一致导出、Obsidian 阅读或科学评测。旧构建/安装记录和 synthetic 25/25 都不替代这些验收。
- 本报告仅供主代理核验后派发小步实现与独立对抗审查。B19-T03 尚未完成；严格逐字、连续、唯一、字节区间引文校验不放宽。

## 7. 独立审查后的修订记录（历史范围与后续修订）

本节回映独立对抗审查报告 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-review-20261209.md`（其审查对象是提交 `71154b9` 的 27,393 B / SHA256 `91f7852fe937a0352ebbca060b49ec1a4f62da3eefc9afe51084618817d88415` 版）。此前记录的审查报告指纹 `30,093 B / 1f1d21ec…` 不代表本报告自身的提交对象；当前可验证的审查报告 Git 对象见本节末尾。

**本版只修正报告正文中的事实表述与源码/JSON 定位，未改动任何原始证据、原始请求/响应指纹或核心诊断结论；恢复此前修订中误省略的原第 2–4 节，并明确原诊断基线与 424aaa1 后续实现的区别；P0-B 的编码口径已修正，并经独立复审再次纠正剥离引号边界；仍待独立复审，不构成真实 live 运行证据，也不构成任何实现或验收通过。**

| 项 | 审查发现 | 本版实际修订 | 复核依据 |
| --- | --- | --- | --- |
| P0-A | 超时路径引用了仓库中不存在的 `read_http_response` 及行范围 `44-98`；测试引用 `388-441` 越过下一个测试起点 431 | 改为 `extraction_api_transport.rs:23` 的 `send`（该文件共 579 行，全树源码无 `read_http_response`），`:68-96` 累积已接收字节，`:105-120` 的 deadline 轮询在 `:109` 与 `:116` 返回 `EXTRACT_TIMEOUT`；测试引用改为 `388-430` | `git show ee34d41` 的 `extraction_api_transport.rs` 配合 `nl -ba` |
| P0-B | 原报告错误声称双层转义全量均为 False；主代理复核时曾把未剥离最外层引号的不命中误读为双层编码不可命中；复审已纠正该判断 | 独立复审实测：双层 json.dumps(text) 剥离最外层引号后 5/5 raw 完整命中（2324/2346/3695/2821/3195），未剥离不命中；完整 inner 外层表示 5/5 命中（6805/6807/8181/7302/7676）。解析 inner 后 text SHA 与固定单元 5/5 一致；字节证据与解析后 SHA 分别陈述。 | 原始 outer/inner/text 解析与完整 inner 外层序列化字节比对 |
| P1-C | `offline-failure-audit.json:1-273` 超出文件实际 175 行 | 改为整个文件共 175 行，并写明 `attempts` 数组对象顺序为页 34、38、37、35、36，不按行号定位单个 attempt | `wc -l` 与逐对象 `page` / `request_id` 解析 |
| P1-D | `precise_evidence.rs:19-68` 与 `70-91` 越界（文件共 89 行） | 改为 `precise_evidence.rs:31-89` 的 `verify_quotes`，逐段标注 `:43-52`、`:53-59`、`:66`、`:69-72`、`:73-77`、`:81-84`、`:86` | `git show ee34d41` 的 `precise_evidence.rs` 配合 `nl -ba` |
| P2-E | 交接文档 `mod.rs:347-365` 也是过期位置 | 已补注真实 `chunks(` 在 `production_compile/mod.rs:308`、调用点 `mod.rs:575-581` | `git show ee34d41` 的 `mod.rs` 配合 `nl -ba` |
| P2-F | 未说明 `page_sha256` 不等于 `sha256(page.text)` | 已在正文补注两者不可互换（34 页 `e087d2b7…` 对正文 `548e53fa…`） | 五页 `page_sha256` 与正文 SHA 独立重算 |
| P2-G | 轻微引用偏差（span 差 1 行、测试 `388-441`） | `span` 保持 `indexed_anchors.rs:104-154`（`pub(super) fn span(` 起于 104）；测试范围改为 `388-430`；审查报告自身给出的 `precise_evidence` `42-58` 不准确，未采纳，本报告的 `:71`（`find(quote)`）、`:75`（`unit.text[next..].contains(quote)`）、`:86`（`sha256(excerpt.as_bytes())`）逐行核对成立 | `git show ee34d41` 对应文件配合 `nl -ba` |
| 补充（主代理复核） | 第 121 行把 `compact_evidence.rs:25-28` 当作 evidence schema 位置 | 现明确 `:25-28` 是 `INDEXED_INSTRUCTION`（v6 提示词正文），不是 schema；真实 `indexed_schema` 在 `:123-133`（required `:126`、properties `:127-131`），基础 `schema()` 在 `:67-121`（基础 evidence `:86-98`），`expand_indexed` 在 `:166-200`（编号切片 `:166-187`、恢复 `:187-197`），严格反序列化 `parse` 在 `:202-209`，绑定与单元边界在 `:222-239`，应用映射主体在 `:240-298` | `git show ee34d41` 的 `compact_evidence.rs` 配合 `nl -ba` |

修订时对主代理给出的 `compact_evidence.rs` 定位全部用 `git show ee34d41:crates/noetome-cli/src/production_compile/compact_evidence.rs | nl -ba` 复核，正文采用复核值：

- 基础 schema `:65-94` → 第 65 行为空行，`schema()` 实际起于 67、收于 121，基础 evidence 的 `relation`/`quote` 为 `:86-98`。
- indexed schema `:123-132` → `indexed_schema()` 起于 123、`:132` 返回 `value`、`:133` 为收尾花括号；required 在 `:126`、properties 在 `:127-131`。
- `expand_indexed` 为 `:166-200`，其中编号切片为 `:166-187`（`:180` 调 `indexed_anchors::span`）、恢复块为 `:187-197`、`:198-200` 收尾。
- 严格反序列化 `parse` 实际在 `:202-209`；`request_id` 绑定在 `:222-224`，唯一固定单元与字节边界在 `:225-239`，二者合写为 `:222-239`。
- 应用映射 `:237-298` → `:240-298`（`ApiCandidates` 初始化 `:248-255`、循环 `:256-297`、`:298` 返回）。

以上差异只影响行号定位，不改变核心结论或原始证据。P0-B 的编码边界已由独立复审确认：双层 text 剥离最外层引号后 5/5 命中；此前主代理的否定性表述已删除。P2-F 的页身份摘要/正文 SHA 区分已在 §2.1 表格后补注：34 页 `page_sha256 = e087d2b7…`，而 `sha256(page.text UTF-8) = 548e53fa…`。原报告所指的 `chunks(` 基础切片函数为 `crates/noetome-cli/src/production_compile/mod.rs:308-386`，固定页实际调用点为 `:575-581`。

独立审查报告 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-review-20261209.md` 的 Git 提交对象（`b2c18ff`）为 30,092 B / SHA256 `09dcaf355bbb184ec5ea3c8cf19960df595466c1b3a04df0dd68e6f68ef551ec`。对象自身已有结尾 LF。该对象再追加一个 LF 后为 30,093 B / `1f1d21ec6498ebd6a40fb24a774b9af4951e539066824f6ef0157be31fb1ae38`，对应此前记录口径；两者是不同字节序列，报告未把 +LF 指纹冒认为提交对象自身的指纹。

复审报告 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-rereview-20261209.md` 的 Git 提交对象（`424aaa1`）为 30,908 B / SHA256 `0b0054ad8be5b277091adbaa29f62028f57a705a78692bf6b6f08d0494f35143`；该对象再追加一个 LF 后为 30,909 B / `831105c77397a90627ff4097a2a2393f6448f7576230852f1ee50877ee191561`，对应此前记录口径。该复审对其所述 24,027 B / `dc415252…` 修订版给出 GO；该诊断对象不在本仓库 Git 历史中，不将其冒认为本次提交的诊断版本。双层 text 剥离最外层引号的表述修正、P2-R3/R4 的历史 HEAD 与配置门定位补正，均不改变本报告的真实失败分类与严格校验边界。

修订后本报告的字节数与 SHA256 由主代理验收时重新计算，本节不预先声称任何哈希。原始请求/响应指纹、核心结论与未核实边界保持不变；P0-B 的编码边界已修正；60s / 6000 / 8192 配置门、严格逐字 quote 校验与旧 run 保护均未放宽。