# B19-T03 真实 Berg 固定页 v6 / 超时独立只读诊断（2026-12-09）

## 结论与证据范围

**真实失败 run 不是 v6，而是显式持久化的 v3。策略 6 的离线协议实现已存在，不能把它当作已真实执行、已通过或已证明能解决超时。** 本轮在权威树 `/home/lyinn/project/Noetome-mainline` 的 HEAD `ee34d412230e90df3b59344b5edae88f7b22aef5` 上只读检查；先读取 `doc/execution/B19-T03_PDF_LIVE_HANDOFF_20261209.md`、`doc/execution/B19-T03_EXECUTION_20261209_DIESW.md`、`dev-log/tasks.json` 与 `doc/standards/TESTING.md`。账本中 B19-T03 当前为 `in_progress`（`dev-log/tasks.json:5717-5721`），完整任务仍未完成。

没有发起网络或真实模型请求，没有启动、恢复、重试或导出旧 run，没有改产品、安装、生产 Vault 或账本。真实输入来自既有固定页导出、SQLite 查询的只读快照和 attempt 原件；本报告不是科学质量、真实模型或安装生命周期通过证据。

### 最短结论

1. **页 34、35 是 `EXTRACT_TIMEOUT`，页 36–38 是 HTTP 200 后的 `COMPILE_EVIDENCE`，严格分开处理。** 前者没有模型响应，不能归因为引文错误；后者是模型改写/拼接的 quote 在固定单元中不存在，不能归因为网络超时。
2. **v6 的最小方向是应用拥有的编号锚点，而非自动修复错误 quote。** 请求只发送带编号的固定页原文及可选保存的坐标；模型只返回 claim 与一基含端点 `first/last` 编号；应用恢复逐字连续切片、绝对 UTF-8 偏移与 SHA，再执行原有严格校验。
3. **桌面目前没有显式 v6 或超过 60s 的配置入口。** live/local 均由 `compile_config` 固定 `request_strategy_version: None`、`request_timeout_ms: 60000`、`max_output_tokens: 8192`；live 另有 `reasoning_effort: "none"`。非本地生产的 60s 上限不能由 UI 绕过。
4. **真实五页的文本/区域数据满足构造 v6 锚点的基础条件，但本轮没有执行生产 `prepare_with_source_page` 对真实页的直接离线调用。** 该私有生产函数目前没有 Berg fixture；25 个 synthetic 测试通过不等于真实页已验收。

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

原件位于 `D:/Noetome/.artifacts/b19-t03/ui/projects/pdf-fidelity-917332b-live/.noetome-compile/runs/1281b9e5-5981-4fd4-877e-fa69681e59ed/attempts/<request_id>/{receipt.json,request-body.json,response.bin}`；离线分类清单是 `D:/Noetome/.artifacts/b19-t03/ui/evidence/pdf-917332b-live-0045/query/post-exit/offline-failure-audit.json:1-273`。36–38 页响应的 request_id 与 binding 均匹配各自请求，证据 ID 在各自响应内唯一；**但 v3 最终 gate 仍因缺失 quote 整单元失败**，不是可以用其他 ID 或 200 状态放行的成功。

缺失例：36 页 `ev_1` 把固定原文中的 `oxy-
gen` 改成 `oxygen`（离线清单 `offline-failure-audit.json:143-148`）；其余缺失涉及换行/图注等差异，均需要逐条与原件对照，不能统一断言为 PDF adapter 错误。严格 gate 在 `crates/noetome-cli/src/production_compile/precise_evidence.rs:19-68` 要求逐字、含重叠在内的唯一出现；`70-91` 从真实 UTF-8 切片计算偏移/SHA，绝不替模型改写 quote。

- **超时路径：** `extraction_api_transport.rs:23-42` 读取原 HTTP framing；`44-98` 的 `read_http_response` 在期限内不完整即保留部分字节并返回 `EXTRACT_TIMEOUT`。本次两页 response=0 B、status 空，连可解码 HTTP 200 都没有。`production_compile/mod.rs:698-739` 将该失败持久化，随后 `521-537` 计入连续失败；`store.rs:1268-1295` 保留 unit/attempt failed 和 issue。
- **证据路径：** `provider.rs:311-345` 先检查 request_id/binding；v3 再定位 quote、恢复真实字节区间并校验（`provider.rs:347-376`）；`production_compile/mod.rs:904-926` 将 `COMPILE_EVIDENCE` 写入单元 issue，run 的错误汇总才是 `COMPILE_CANDIDATE_FAILED/COMPILE_UNIT_FAILURES`。这不是 `EXTRACT_TIMEOUT` 的另一种叫法。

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

实际检查结果：五页 `source_id/page_number` 均与上述固定身份一致；`page_sha256` 与 unit 固定摘要一致；正文 SHA 分别与 unit `excerpt_sha256` 一致。每个 region 有唯一 ordinal；非空 text region 以 `\n` 串接后逐字等于 page_json.text；最长 region 小于 `MAX_ANCHOR_BYTES=128`（`indexed_anchors.rs:5`）。这只证明输入及对齐基础，**不是生产 prepare 已运行或模型能遵守编号的证明**。

### 2.2 `prepare_with_source_page` 的真实生产路径

- 新请求从 `corpus::page_revision` 按 source_id、物理页和固定 page_sha256 取固定页（`production_compile/mod.rs:656-697`；`corpus/store.rs:410-440` 不静默切换当前页），再调用同一个 `provider::prepare_with_source_page`（`mod.rs:678-686`）。请求体/响应原 SHA、单元身份、固定输入字节核对在 `mod.rs:689-697` 与 `store.rs:1104-1141`。
- 原响应接收和提交重验同样调用 `prepare_with_source_page`（`mod.rs:869-904`；`store.rs:1360-1417`）。准备字节变化会拒绝，候选需重新 decode 且与原请求一致，不能只在测试里构造另一套协议。
- `provider.rs:160-217` 是统一入口：v6 缺固定页直接 `COMPILE_EVIDENCE`；v1–v5 保留原请求字节/binding/strategy/units。固定页锚点构造在 `indexed_anchors.rs:23-99`：核对页号、source_id、单元是固定页原始 UTF-8 切片；按 UTF-8 字符边界和 128 字节上限切分，保留原始空白/符号/LF，跨 region 边界仅保留已有几何提示。
- `aligned_regions` 先尝试历史 text regions，再尝试原非空 regions；`align_regions` 逐 region 核对 `\n` 和精确原文切片（`indexed_anchors.rs:156-212`）。bbox 只在有限数值、合法面积和页边界内时保留；`bbox_scope` 不冒充精确几何（`indexed_anchors.rs:215-237`）。错误几何降级为无 bbox，**不能修复文字或推断图像含义**。
- `provider.rs:227-240` 构造 `source_lines:[[编号,逐字文本,(可选 bbox)]]`；`compact_evidence.rs:25-28` 要求只返回 request_id 和 atoms，claim 的 evidence 只给 relation、first、last。`compact_evidence.rs:166-199` 严格反序列化封闭 claim schema，检查请求绑定，并按编号恢复 quote/offset/SHA。编号引用经 `indexed_anchors.rs:105-153` 验证：从 1 开始、含端点、连续相邻、至多 4 锚、384 字节、非空；多锚不能覆盖整单元；不搜索、不重定位、不自动纠正。最终仍运行 `precise_evidence::verify_quotes` 与既有候选校验（`provider.rs:347-376`），不是放宽 quote。
- v6 沿用句末边界切分，配置 `max_chunk_bytes` 原样传入生产 `chunks`（`production_compile/mod.rs:331-374,575-581`）；本树没有 2000 字节硬上限。桌面该值为 6000，大于五页各自 2198–3525 字节，所以按这些固定页和当前桌面配置，**不能宣称 v6 会每页拆成两个单元或产生十个请求**。若用 `indexed_tests.rs:13-27` 的 2048 synthetic 配置，五页才可能拆成两个单元，实际切点仍由句末/换行规则确定。交接文档的 2000 字节/十请求说法与当前生产实现不符，不能作为预期。应用负责 claim/atom 与局部临时 evidence ID 的机械映射（`compact_evidence.rs:237-298`）；编号只定位证据，不是语义真实性或科学核验结论。

## 3. 桌面策略、60s 与重试门

- 桌面 `workbench.rs:325-339` 的 `compile_create_scoped` 只把 `compile_config(ledger, provider)` 传给 CLI。live/local 两个分支见 `workbench.rs:847-884`：strategy 都是 `None`，timeout=60000，max_output_tokens=8192；live 为 `reasoning_effort="none"`。`Some(6)` 的显式选择会保留（`model.rs:50-67`），但桌面目前没有该选择，不能由旧 run 的缺省 v3 推出桌面已经是 v6。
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

- 保留现有 `EXTRACT_TIMEOUT` 语义测试（`extraction_api_transport.rs:388-441`），用本地测试 transport 在 1ms 截止产生无响应与部分响应；断言不进入 claim decode、不写 confirmed、不释放未知预算。不得以 synthetic 结果宣称真实超时已解决。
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
| 既有二进制 `target/debug/deps/noetome_cli-bf0a5d603d6ce43f --list` | 同模块列出 25 个 `indexed_tests` | 用于交叉确认测试集合，不替代本轮隔离 target 实跑 |

## 6. 未验证边界与交接

- 本轮没有直接执行真实 Berg 页的 `prepare_with_source_page`；这是后续最小离线实现/测试的明确缺口。也没有真实 v6 run、没有编号响应、没有真实时延分布或延长超时的因果证据。
- 没有把 v3 响应重放进 v6，没有修改旧 run，没有释放 unknown/pending reservation，没有自动重试。v6 历史整章 `doc/validation/B19-T02.md:3-15,65-81` 的 100 confirmed/25 failed 与未达科学门属于另一 pin/run，不能证明当前 34–38 页通过。
- 没有验证 PDF adapter 是否应修改，没有统一修复换行、断词或图注；任何原文变更都需单独版本化并重新固定页 SHA。
- 没有运行完整 Rust/Python、Windows 原生、安装卸载/重装、暂停恢复、七类查询、一致导出、Obsidian 阅读或科学评测。旧构建/安装记录和 synthetic 25/25 都不替代这些验收。
- 本报告仅供主代理核验后派发小步实现与独立对抗审查。B19-T03 尚未完成；严格逐字、连续、唯一、字节区间引文校验不放宽。
