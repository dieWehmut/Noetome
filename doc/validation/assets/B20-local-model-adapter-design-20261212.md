# B20 本地 OCR / SVG 双模型适配设计建议

日期：2026-12-12。性质：独立只读规划建议；不是已创建任务卡、实现、运行时兼容证明或科学验收。

范围：把用户可选的本地 Unlimited-OCR-2 OCR 与 Unlimited-SVG 图表重绘服务纳入现有 B20-T01/T02/T03 草案，不新增第四张卡，不自动启动任何卡。除本文件外未修改产品源码、账本或旧验收；未读取或写入任何 API key，未调用外部模型或服务。

## 1. 结论与不可突破的边界

1. 建议新建**双用途、严格限定输入输出**的 `local_multimodal` 适配层，不复用知识抽取的 `CompileConfig` 或严格 `noetome_candidates_v1` 响应格式。OCR 接受页图并返回候选文字/区域；SVG 接受原图及必要上下文并返回候选 SVG。服务地址、模型名、认证方式按用途分别配置，密钥经引用取得。
2. 当前 `local_openai` 的 `credential_mode=none` 是显式安全约束，不应为了让本地服务使用 key 而全局删除。新的可选 `none|bearer` 只作用于上述双用途配置，并保留端点、用途、模型和响应的绑定。
3. 兼容必须来自所选真实服务的握手与选定真实输入调用，记录实际模型、响应形态和字节摘要。`/v1/models` 存在、HTTP 200、mock 测试通过、SVG 可渲染、OCR 文本非空都不是语义通过。协议/认证/响应不兼容时，该适配能力为 `blocked`；保留原始错误与回退原因，不伪造成功。
4. OCR 的 `ocr_ready` 只能表示识别流程产出可用候选，不能表示全文无遗漏、科学正确或坐标正确。SVG 的 `svg_redraw` 只能表示候选呈现方式，不能自动替换作者确认语义、知识原子或原图。
5. 新服务不可用或质量不合格时，OCR 回退现有 MinerU 候选路径（若仍可用且经同一来源质量门）；否则页保持 `needs_ocr`/`failed`/`needs_review`，不变成空白成功页。SVG 保留原图加待复核问题。回退是明确标记的安全出口，不计入新模型语义通过数。
6. 顺序、持久账本和知识质量范围仍服从 `doc/execution/B20_GAP_REVIEW_AND_PLAN_20261212.md:110-148`：B20-T01→T02→T03；每批最多三卡、同时只有一个 `in_progress`。本建议只是把适配工作装入三卡，不能据此前进 B21、整书或生产 Vault。

## 2. 实际代码核对与差距

以下是当前代码事实，不是对新接口已经存在的声明。

| 现有位置 | 已核对的行为 | 对新适配的影响 |
| --- | --- | --- |
| `crates/noetome-cli/src/corpus/ocr.rs:12-46,60-108` | profile 固定 `engine=mineru`、`engine_version=4.2.1`、`adapter_version=noetome-corpus-ocr-v1`；要求已验证 profile 和匹配指纹；Linux 默认无 runtime 路径。 | 不应伪装成 MinerU profile 注入 Unlimited-OCR-2。新增独立服务 profile、握手回执与适配身份，保留 MinerU 回退。 |
| `crates/noetome-cli/src/corpus/worker.rs:48-126,134-179,209-289` | 按小批页调用独立进程，保留每批事务，超时、取消、输出缺失/非法会留下失败。 | 可复用有界重试、页级隔离思想，但 HTTP 请求不等同于现有 worker 协议；需明确取消、断线与响应保存。 |
| `crates/noetome-cli/src/corpus/command.rs:62-83` | corpus 命令只有预检、导入、处理、重试、暂停、页查询等，没有模型配置入口。 | 新增仅供候选处理的配置/探测命令及脱敏状态，不能用 CLI 参数携带 key。 |
| `crates/noetome-cli/src/production_compile/model.rs:31-48` | `CompileConfig` 含 endpoint/model/credential_env/credential_mode、预算和抽取策略。 | 不把 OCR/SVG 的图像输入和可选 key 强行塞入知识编译配置，也不计为知识抽取 token 预算。 |
| `crates/noetome-cli/src/production_compile/provider.rs:38-46` | `local_openai` 必须 `credential_mode=none` 且 `credential_env` 为空；非本地模式必须有合法凭据环境变量。 | 这是第一处真实限制。新用途使用独立枚举与校验，不把现有无密钥条件改成“任意本地服务均可带 key”。 |
| `crates/noetome-cli/src/production_compile/provider.rs:82-91` | 本地模式只接受模型字符串中的 `local`，其余报 `COMPILE_CREDENTIAL`。 | 这是第二处限制。OCR/SVG 模型名按 profile 非空、长度和回显白名单校验，不进入旧知识编译模型校验。 |
| `crates/noetome-cli/src/production_compile/mod.rs:454-486` | `local_openai` 运行时直接给空 credential，其他模式才从环境读取。 | 这是第三处限制。新适配应在受限 secret resolver 中按用途解引用，不复用这里的空字符串分支。 |
| `crates/noetome-cli/src/production_compile/provider.rs:139-144` | 本地请求使用严格 JSON Schema 的知识候选响应。 | 不将该格式用于 Unlimited-OCR-2 或 SVG；图像消息、返回 SVG/图像分别版本化。 |
| `crates/noetome-desktop/src/workbench.rs:1-33,279-318,728-780` | 桌面握手固定模型和本地 Responses 端点；状态直接复制其 endpoint/model；凭据只在独立原生窗口取得，进入内存后存 DPAPI 文件，前端只得到 configured/missing/error。 | 复用“前端不接收明文”的边界，但状态须来自双用途真实 profile，不能继续用固定握手冒充新服务状态。 |
| `crates/noetome-desktop/src/workbench/local_probe.rs:4-64` | 当前本地请求体没有 Authorization 头。 | 这是桌面侧实际限制。新请求构建器按 `credential_mode` 注入 header；旧无 key 编译握手保持不变。 |
| `apps/desktop/src/AppModel.tsx:5-12`、`apps/desktop/src/useWorkbench.ts:63-72` | 只有一个模型/端点/凭据状态及加密凭据按钮，没有服务编辑和用途区分。 | 增加 OCR/SVG 独立设置、遮蔽输入、只读脱敏状态和真实探测结果；不能在前端持久化 key。 |
| `crates/noetome-cli/src/corpus/store.rs:345-386` | 当前持久页要求非 failed 页有有效几何，且每个 region 都有有限、界内四元 bbox；这仍是结构校验。 | `bbox=null` 的新候选只能留在隔离候选/待复核层，不能直接成为现有 `ocr_ready` 页；坐标缺失的受控持久化需另行版本化 schema 和验收。 |
| `crates/noetome-cli/src/corpus/store.rs:520-560` | 重试只把 `mineru|paddleocr` 失败页还原为原始 `needs_ocr`，保存失败尝试和原始页。 | 将 Unlimited-OCR-2 纳入显式失败恢复分支，避免未知引擎走错普通文本重试；不把回退写成新模型成功。 |
| `crates/noetome-cli/src/corpus/store.rs:562-645` | 页 Schema1 校验非空文本、几何和有限 bbox，并重新生成 region/page revision；未证明文字或 bbox 语义。 | 新候选必须绑定原始页 revision、图像 SHA 和坐标变换；范围合法不等于坐标正确。 |
| `crates/noetome-cli/src/image_fidelity.rs:458-530,630-692` | SVG 决策仅处理 `author_image_declaration`，规定形状/方向/语义和几何；报告仍为 `knowledge_status=pending`、`scientific_quality=not_run`、`published=false`。 | Unlimited-SVG 只能新增候选输入，不可冒充作者声明或把 `geometry_review` 自动升级为语义通过。 |
| `crates/noetome-cli/src/image_model.rs:25-33,80-83,125-153` | `author_image_declaration` 专用反序列化，表示只有 `svg_redraw|original_image`。 | 不把模型输出直接反序列化成 `Semantics`。保存独立候选，经过人工映射/确认后再形成受控作者声明。 |
| `doc/requirements/DECISIONS.md:70-76` | 本地模型是可选 provider，需要独立配置、账本、错误码和实测范围；云端仍是验收基线。 | 双用途配置和回执独立，不能用本地候选取代当前章/云端科学验收。 |

### 2.1 凭据不应产生的要求冲突

**现行本地多模态设计阶段（内部称T04，不是新增B20主卡）**：以下约束在T01先重放旧认证基线后实施，仍只有B20-T01一个in_progress。旧认证/新旧路径联合回归（内部称T05）先在本T01入口用现有fixture/mock冻结并签署，再在T03或主批出口复跑；不得另起详细卡或并行任务。

- 现有知识编译 `local_openai` 继续要求 `none`；新 `local_multimodal` 显式支持 `none` 或 `bearer`，默认 `none`。这不宣称任意远程 OpenAI 服务安全，也不改变已有生产编译授权。
- `none` 表示该用途不需要认证，不是“忽略用户已保存的 key”；`bearer` 必须存在有效 `credential_ref`，缺失时报 `LOCAL_MODEL_CREDENTIAL_MISSING`，不得回退为空 Authorization 头发送。
- 参考 `CredentialStore`（`crates/noetome-desktop/src/workbench.rs:810-851`）把 key 只经原生遮蔽输入交给后端。建议按 `ocr|svg` 和随机 `credential_ref` 分文件或等效命名空间保存；沿用当前用户 DPAPI 与独立 entropy，权限和 ACL 实测不通过则拒绝启动。只能读取本profile用户输入的key，不隐式回退`NOETOME_DIESW_API_KEY`、云端env或云端DPAPI引用。
- key 不进入 profile、GUI 状态、JS/React、命令行、URL、日志、ProbeReceipt、OCR/SVG JSON、IR、失败正文、诊断包或导出的 Vault。后端只返回 `credential_state` 和 `has_credential`；失败信息使用固定错误码和脱敏 host，不原样回显服务端正文。
- 沿用本地配置的拒绝规则：不接受带用户名/密码的 URL、query、fragment、默认端口或含糊主机名。默认只允许字面 loopback；LAN/远程主机、证书和图像外发须单独明确授权，非 loopback 带 key 必须 HTTPS，禁自动重定向及 DNS 重绑定。未获授权不得因为“模型是本地的”就发送整页或原图。
- 若实施阶段决定统一旧编译与新适配的 secret resolver，须保留上述旧模式的拒绝测试；这是一项有回归风险的独立改造，不能顺手全局放开 `local_openai`。

## 3. 双用途架构与建议接口

以下是建议的模块边界，文件名是设计目标而非当前已存在实现。

```text
桌面用途设置（OCR / SVG）
  -> LocalModelProfileV1 + CredentialRef（无明文 key）
  -> RuntimeProbe -> ProbeReceiptV1（真实服务、真实输入、能力而非质量）
  -> MultimodalTransport（有界 HTTP、认证注入、脱敏错误、取消）
       |
       +-- OcrAdapter -> OcrCandidateV1 -> 来源/质量门
       |       -> 接受为新的未核验页候选，或 MinerU 回退，或待处理/失败
       |       -> 不直接写 KnowledgeIR / 知识事实 / published
       |
       +-- SvgAdapter -> SvgCandidateV1 -> 原图映射/科学人工门
               -> 接受的受控语义声明 + SVG，或 original_image + needs_review
               -> 不自动改写知识事实、作者语义或已发布笔记
```

建议的 Rust 接口形状（具体命名可在 T01 卡内冻结）：

```rust
trait MultimodalTransport {
    fn probe(&mut self, request: &ProbeRequest) -> Result<ProbeReceiptV1, ProjectError>;
    fn recognize_page(&mut self, request: &OcrRequest) -> Result<OcrCandidateV1, ProjectError>;
    fn redraw_image(&mut self, request: &SvgRequest) -> Result<SvgCandidateV1, ProjectError>;
}

trait CandidateSourceAdapter {
    fn commit_candidate(&self, candidate: OcrCandidateV1) -> Result<SourceAttempt, ProjectError>;
    fn fallback_miner_u(&self, failed_attempt: &SourceAttempt) -> Result<SourceAttempt, ProjectError>;
}
```

- `MultimodalTransport` 只负责协议和字节，不返回“科学通过”。HTTP 客户端不复用全局认证/预算状态；有独立尝试账本、墙钟/字节/页数限额、取消句柄及显式错误码。
- OCR 的提交者只能在一个明确事务中写新的来源尝试与 revision。已确认原页不可覆盖，模型响应和规范化结果分开存储；失败不删除先前成功邻居页。
- SVG 候选先进入隔离预览，不直接成为 `author_image_declaration`。受控人工映射界面只让用户确认已有来源元素、关系、单位和未知项，不能由 SVG 中的文本反向自动制造知识事实。
- 现有 `noetome-corpus-ocr-v1` 进程适配器与新的 HTTP 适配器应实现共同的页候选边界，而不是互相伪装。若现有持久页 Schema1 不足以保存坐标变换、模型响应身份或候选状态，应先版本化迁移；不能用额外 JSON 塞进 `text`。
- `ModelStatus` 可抽公共显示结构，但必须携带 `purpose`、`profile_id`、`probe_id`、`compat_status`；UI 显示“已保存 key”不等于“握手通过”，“握手通过”不等于“质量通过”。

## 4. 最小数据契约

所有结构建议 `deny_unknown_fields`，含 `schema_version`、随机 `request_id`、时间、程序/适配器版本和输入输出 SHA-256。所有外部文字均是不可信数据，绝不成为工具指令。下列字段是最低要求，不是科学正确性声明。

### 4.1 `LocalModelProfileV1`

| 字段 | 约束 |
| --- | --- |
| `profile_id`, `purpose` | 稳定随机身份；`purpose=ocr|svg`，不可跨用途复用。 |
| `endpoint`, `model` | 完整允许端点与非空模型名；显示前脱敏。保存请求模型的原始值仅用于请求，不回显 key 或任意响应头。 |
| `credential_mode`, `credential_ref` | `none` 时 ref 为空；`bearer` 时 ref 必填且只能指向本机加密存储。永远没有 `api_key` 字段。 |
| `protocol` | 经实测固定的版本，例如候选 `openai_chat_image_v1`；名字不证明服务兼容。 |
| `limits` | 单图/响应字节、超时、并发、重试、每批页/图数和允许重定向=0。 |
| `network_scope`, `program_fingerprint` | 网络授权范围和实际程序指纹；变更使旧 probe 失效。 |
| `ledger_path` | 独立、可校验的本地多模态尝试账本；不与知识编译 token 账本混淆。 |

### 4.2 `ProbeReceiptV1`

必须含 profile/config SHA、用途、请求模型、响应模型（若有）、HTTP/协议类别、实际支持的图像消息形态、SVG 返回形态、结构化输出支持与否、样例输入 SHA、响应 SHA、错误码、墙钟时间和适配器指纹。密钥、完整 Authorization、可回显敏感内容的响应正文不得进入回执。原始响应若必须保存，放受限隔离区、限长、脱敏后摘要，默认不随诊断导出。

`compat_status=passed|unsupported|blocked`：`passed` 仅指已验证的请求/响应契约；`unsupported` 指明确不支持所需图像或 SVG 形态；`blocked` 指认证、端点、权限、服务不可用或无法证明协议。对“本次运行必须使用该模型”的任务，后两者均使该能力 blocked。允许执行 MinerU/原图回退时，回退结果单列，不能将 blocked 改写成 passed。

### 4.3 OCR 请求与 `OcrCandidateV1`

- 请求绑定 `project_id/source_id/version_id/page_number/original_page_revision/rendered_image_sha256`，原图字节不可变。渲染 DPI、色彩、旋转、CropBox、像素到显示 pt 的完整矩阵和发送配置摘要不可省略。
- 候选至少含 `raw_response_sha256/parser_identity/probe_id/text:Option<String>/regions[]/issues[]/quality_status`。`quality_status=unreviewed|needs_review|rejected`，默认 unreviewed；`knowledge_status=pending`、`scientific_quality=not_run`、`published=false`。
- 每个区域含稳定候选 `region_id`、原文文字、原图像素 bbox、变换矩阵引用、区域类别、可选图注/表格关联和 `coordinates_status=model_reported|derived|unknown`。有限且在页面范围内只是结构校验，不是 `coordinate_accuracy=passed`。
- 模型不返回坐标或变换不可靠时，`bbox=null`、坐标状态为 unknown，不能补零或拿全页 bbox 冒充精确区域。文字顺序、表格单元格、图注归属及省略内容都要保留 issues；不能靠自动拼接“修复”为事实。
- 候选与原页 revision、响应、回退、每次重试均有血缘。只有通过来源门的结果才创建新的 `ocr_ready` 候选 revision；不会改写旧 IR、证据区间、知识原子或已发布笔记。T02 若使用新 revision，必须按现有精确证据流程重新编译/复核。

### 4.4 SVG 请求与 `SvgCandidateV1`

- 请求绑定 `case_id/original_image_sha256/original_semantics_sha256/caption_context_sha256/profile_id/probe_id`。是否发送图注或局部上下文需按资料授权记录，不能把教材原文写入公共回执。
- 候选至少含原始 SVG/图像响应 SHA、viewBox/尺寸、资源清单、`source_mappings[]`、`unresolved_items[]`、渲染器/消毒器版本、输出 SHA，以及 `geometry_review=unreviewed`、`semantic_review=unreviewed`、`knowledge_status=pending`、`scientific_quality=not_run`、`published=false`。
- 映射指向原图区域及已有作者声明中的 element/relation/legend id，不允许仅由输出 SVG 自动创建这些 id 的科学含义。无法识别的箭头、图例、条件、单位和坐标保留 unknown。
- 只接受本地静态、可消毒的 SVG：去脚本、事件、外链资源、危险 URL、未允许交互及外部字体；原始响应不可覆盖。消毒和可渲染只算工程门，仍须原图并排人工核对。任何语义或必需几何不符均为 `original_image + needs_review`，原图永远可回查。

### 4.5 状态与错误传播

`configured → probe_passed → candidate_unreviewed → source_accepted → human/scientific_reviewed` 是不同状态，不可合并为一个 ready。任一步失败只能保持当前安全状态或回退，不能跨级。运行 `status`、`error`、`needs_review` 保持用户可见，重试创建新 attempt 而不抹除失败。

## 5. 装入现有三卡的互斥工作分工

“并行”指同一卡内隔离文件/工作树后由主执行者串行合并验收，不是多卡并行或多个 `in_progress`。每个实现分工至少由独立只读审查核对边界、反例和真实回执；不能以静态审查替代运行。

| 现有卡 | 主执行者独占的写边界 | 可互斥并行的卡内工作 | 明确不做 |
| --- | --- | --- | --- |
| B20-T01 | profile/凭据/错误码契约和最终集成；保留旧参考冻结。 | A：公共 transport/probe/端点/脱敏；B：OCR 图像请求与响应归一化；C：SVG 请求与候选归一化/静态消毒；D：桌面双用途设置（不接触他人 Rust 文件）。 | 不启动全书 OCR、不重写现有生产编译授权、不用 mock 宣称兼容、不新增卡。 |
| B20-T02 | 持久 revision、事务、重试与主链集成；继续章节编译主任务。 | A：OCR 页候选与 MinerU 回退；B：来源质量检查/对账工具（只读）；C：桌面候选问题/回退状态（只读投影）；D：独立故障/安全测试。 | 不让未审 OCR 候选改写 IR/事实；既有文本路径不依赖T03。来源门后的新revision只能进入后续明确范围，不借回退宣称 Unlimited-OCR-2 通过。 |
| B20-T03 | 原图/作者语义/人工报告与最终发布控制。 | A：SVG 隔离预览与映射；B：OCR 文字/表格/图注/坐标人工对账工具；C：独立科学评估（只读，不改实现）；D：原图回退、恶意 SVG 和恢复测试。 | 不自动确认 40 视觉、36 公式、20 未知或坐标；不把 AI 复评当具名人工；不进入整书。 |

共享契约只由主执行者或指定契约负责人修改，其余分工通过版本化 DTO 对接。若多人必须改 `workbench.rs`、持久 store 或 `image_fidelity.rs`，串行处理，避免同时覆盖。开工前为A–F分配具体新模块/测试路径，主执行者独占共享文件；重叠排队。最终 diff 须由主执行者复核，且不因分工而省略完整适用回归。

## 6. 真实运行时探测计划

当前环境未提供服务版本、实际 endpoint 或协议文档，故 Unlimited-OCR-2/Unlimited-SVG 均为**候选名称而非已验证能力**。T01 开始前应把具体服务版本、安装方式、用户选择的测试来源和协议文档写入该卡实际执行说明；本建议不虚构其端点或响应 schema。

1. **配置/握手前置**：校验 profile、主机授权、DPAPI/权限和 secret ref，不显示明文；探测 DNS/重定向/HTTPS 限制。服务不运行、版本未知、权限失败时记录 blocked，不发图像。
2. **元数据只作线索**：可选查询 `/v1/models` 或实际服务健康接口，核对模型名。没有该接口不自动判死；有该接口也不能证明图像或 SVG 能力。
3. **真实 OCR 最小调用**：使用用户选定、允许外发的一页真实扫描图，发送其实际支持的图像消息。记录 requested/returned model、耗时、响应 SHA 和候选 schema；验证页身份、图像 SHA、终止状态、文本/区域可解析、限制和取消。
4. **真实 SVG 最小调用**：使用用户选定原图及必要最小上下文，验证返回是内联 SVG、base64 图像还是声明的结构化内容。远程返回 URL 不自动二次下载。记录精确返回形态，再冻结适配器；不能把任意文本当 SVG。
5. **能力声明**：`supports_image_input`、`supports_ocr_regions`、`supports_svg_output`、`supports_structured_output` 均须实测；缺坐标就标 unknown，缺结构化输出就用真实响应的受限解析，不假定 Strict JSON Schema。
6. **负面对照**：错误模型、错误/缺失 key、401/403、超时、断流、非法 JSON、错误 MIME、非 SVG、超大响应、取消及服务中途停止均保存错误码和 attempt；这些负面对照不写成成功请求或付费知识抽取。
7. **失败即阻断该能力**：协议无法可靠归一化、实际模型不符、返回不能绑定来源、认证未通过或关键输入不支持，标 `LOCAL_MODEL_UNSUPPORTED`/`LOCAL_MODEL_PROBE_BLOCKED`。除已明确允许的 MinerU/原图回退外，不运行后续新模型任务。
8. **指纹失效**：endpoint、模型、程序 SHA、协议、渲染参数或凭据用途改变时重新 probe；旧回执不可给新服务背书。真实兼容回执与离线 mock 测试分文件、分结果计数。

## 7. 失败与回退矩阵

下表的“回退”不会清除失败，也不会增加新模型质量通过数；没有可用 MinerU 时 OCR 只能保持待处理/失败。

| 触发 | 检测/错误示例 | 用户可见处置 | 对知识/后续门的影响 |
| --- | --- | --- | --- |
| endpoint 非法、DNS/重定向到未授权地址 | `LOCAL_MODEL_ENDPOINT` / `LOCAL_MODEL_NETWORK` | 不发请求；要求修正配置或明确授权。 | 适配 blocked；无知识写入。 |
| bearer 缺 key、加密文件不可读、ACL 不安全 | `LOCAL_MODEL_CREDENTIAL_MISSING` / `LOCAL_MODEL_CREDENTIAL_STORE` | 原生窗口重设，不显示旧 key；不以空认证继续。 | 适配 blocked；无知识写入。 |
| 401/403/模型不匹配 | `LOCAL_MODEL_AUTH` / `LOCAL_MODEL_MODEL` | 保留脱敏状态，允许修正后新 probe。 | 适配 blocked；不能用 HTTP 其他成功抵销。 |
| 超时、断流、服务停止、取消 | `LOCAL_MODEL_TIMEOUT` / `LOCAL_MODEL_CANCELLED` | 当前 attempt 可重试，取消不再发新请求；OCR 可回退 MinerU，SVG 回原图。 | 原 revision 和邻居页不动；不生成空成功结果。 |
| 413、响应过大、磁盘满/权限失败 | `LOCAL_MODEL_LIMIT` / `LOCAL_MODEL_IO` | 停止当前批次或保留已完成前缀；不截断伪造完整响应。 | 事务未提交则候选无效；恢复后显式重试。 |
| 非 2xx、非法 JSON、缺字段、错误 MIME | `LOCAL_MODEL_RESPONSE` | 保存受限摘要和指纹；不原样记录敏感响应。 | OCR 回退或待复核；SVG 原图待复核。 |
| OCR 空文本、异常重复、乱码、语言/阅读顺序明显错误 | `OCR_CANDIDATE_QUALITY` | 拒绝候选，尝试一次限定重试或 MinerU；显示页号与原因。 | 不进入 `ocr_ready`，不更新知识事实。 |
| OCR 缺 bbox、越界、页面/旋转映射不一致 | `OCR_COORDINATE_UNKNOWN` / `OCR_COORDINATE_INVALID` | unknown 不补零；必要时仅保留受控文字候选并待人工；严重错误回退。 | 坐标门未通过，不宣称精确定位。 |
| 表格、图注、公式、条件、单位遗漏或错配 | `OCR_SOURCE_SEMANTICS` | 标出问题区域并回退/人工处理；不能用整体字符串相似度抵销。 | 该页/区域质量门失败；相关证据不可用。 |
| MinerU 也不可用或结果不合格 | `CORPUS_OCR_UNAVAILABLE` / 现有页错误 | 保留原 `needs_ocr` 或失败/待复核，明确“两个候选均未通过”。 | 页不能变成 blank/parsed；不推进依赖编译。 |
| SVG 非 XML、消毒后结构缺失、脚本/外链/危险 URL | `SVG_CANDIDATE_INVALID` / `SVG_CANDIDATE_UNSAFE` | 隔离候选，原图加问题；不打开主动内容。 | 无 SVG 语义通过，无知识写入。 |
| SVG 可渲染但箭头/方向/标签/图例/单位/曲线含义错误 | `SVG_SEMANTIC_MISMATCH` | 原图优先，记录逐项差异；必要时人工修正受控声明后重绘。 | 不得把渲染通过当科学通过。 |
| 候选无法映射原图/作者声明或来源已变化 | `SOURCE_REVISION_CHANGED` / `SVG_MAPPING_MISSING` | 丢弃当前提交资格，重新选源和 probe。 | 不覆盖旧 revision；不附着到别的图/页。 |
| 独立 AI 与人工判断不一致 | `REVIEW_DISAGREEMENT` | 分列判断，保持待复核并由具名人工处置。 | 不取较高分，不自动发布。 |
| 新服务恢复后重试 | 新 `attempt_id`、新 probe（若配置变化） | 可见“上次回退、本次新服务”，保留完整血缘。 | 只审本次候选；历史失败不可删除。 |

## 8. 科学、坐标与人工门

### 8.1 门分层

- **S0 安全/身份**：选定资料、原图不可变、程序/profile/probe/响应指纹一致，密钥零回显零日志，网络与文件权限实际通过。
- **S1 工程协议**：真实服务响应满足适配 schema、大小/时限/取消要求；mock 仅验证本地分支，不计 S1 真实通过。
- **S2 来源质量**：OCR 逐页/区域核对正文、表格、图注、公式占位与 bbox；SVG 原图与重绘并排、来源映射完整。机器指标只作筛查，不替代人工。
- **S3 科学知识**：只有经过 S2 的来源才能进入 T02 候选知识编译；新 OCR 文本产生的原子仍须精确证据、独立 AI 科学复评和具名人工。T02既有文本修复不消费未审OCR revision；若S2/S3人工门在T03完成，新OCR revision只能作为后续新一轮T02或显式重开的卡输入，不能让当前T02依赖未来T03。SVG 不从图片像素自动创建知识事实。
- **S4 发布/阅读**：状态、原图/回退、来源索引、问题列表、导出的字节及 Obsidian 阅读一致。`pending/not_run/unreviewed/false` 不得因 UI 无报错被改为完成。

### 8.2 OCR 的最低人工范围

沿用 B20-T03 草案的当前章 23 页逐页/区域对账；32页旧OCR对照只作为4页先验+28页后验的工程观察/回归证据，不能整体倒签为独立gold。新23页、40视觉、36公式、20未知的分母、交集/并集、排除项和具名签字在实际执行前冻结（`B20_GAP_REVIEW_AND_PLAN_20261212.md:143-148`）。至少覆盖文字、表格、公式邻近区、图注归属、页面旋转和阅读顺序；报告每项通过/失败/未运行及原图证据位置，不在公共文档复制教材内容。

自动检查可包括非法 UTF-8、空文本、异常重复、bbox 有限性/范围、坐标矩阵一致性、缺页、页图 SHA 和 source revision。相似度/置信度不能证明科学无遗漏；服务不给 confidence 时必须为 null，不能填 1。只有人工明确核对的具体区域才可标坐标已核对，不能由整页抽样外推所有区域。

### 8.3 SVG 的最低人工范围

沿用待签署的 40 视觉（39 必需）、36 公式、20 未知清单，保存分母、版本、排除理由和署名。逐项核对标签、箭头方向、正负效应、单位、条件、图例、曲线/空间关系及未知项；关键项错误不能用美观、平均相似度或 XML 可渲染抵销。

原图加待复核是合法回退但不是语义通过；人工修正作者声明后重新生成是一个新候选，需重新核对。SVG 输出、作者语义、知识原子和笔记发布分别签署。独立 AI 可提供第二意见，但永远不能代签具名人工。

## 9. 每卡验证与出口

以下是建议写入现有三张卡内部验收，不增加任务卡或改变其原顺序。

| 卡 | 必做验证（实际执行时记录版本、命令、输入 SHA、结果和未运行项） | 卡内出口/阻断 |
| --- | --- | --- |
| B20-T01 | 适配 DTO/拒绝未知字段、端点/密钥反例、旧 `local_openai` 无 key 回归；真实 OCR 与 SVG 各自 probe 和负面对照；桌面无明文 key、状态分用途；敏感日志扫描。 | 离线准备可先交付，但只有真实双 probe 通过才可声明对应协议兼容。任一实际所需协议不兼容则该能力 blocked，保留回退，不进入它的真实批量处理。T01 总体验收仍受旧参考冻结约束。 |
| B20-T02 | 在固定选定页上验证 OCR 候选、失败、取消、重试、缺页、磁盘故障、MinerU 回退、revision 血缘；新旧来源对账及精确证据回归；完整适用 Rust/桌面回归。 | 只交付固定范围来源候选/持久化和主链证据，不称本章科学合格。候选不合格保持 needs_review 或回退；新 OCR 未通过来源门不得进入后续知识发布。 |
| B20-T03 | OCR 23 页及冻结 OCR 参考逐项对账；SVG/视觉/公式/未知冻结分母和人工签字；恶意 SVG、原图回退、发布字节/来源/阅读验证；独立 AI 与人工结果分列。 | 39 必需视觉、36 公式及必要知识按原门逐项通过、合规回退或阻断；回退不算语义通过。任何必要项未解决即 needs_review/部分完成，不进入 B21 或整书。 |

每批的统一退出条件还包括：实际运行而非只写计划的回归；测试 Vault 与生产 Vault 隔离；旧 run/失败历史不被覆盖；报告明确 skipped、环境失败、未运行、回退和科学未验。当前 B20 基线正式质量目标（知识召回、准确、证据、定位等）不因 OCR/SVG 工程适配而降低。

## 9A. 主代理实测补充（2026-12-12）

本报告在第6/10节保留设计时的未调用前提。主代理随后完成了真实LM Studio有限探测；以下事实以 [B20-lmstudio-local-model-probes-20261212.md](B20-lmstudio-local-model-probes-20261212.md) 为准：

- 使用DSH已保存本地key安全鉴权成功；key未输出或进入项目。正式Noetome不复用DSH凭据仓库，而由用户在独立profile原生入口配置。
- Unlimited-OCR-2当前本机LM Studio后端报 `unknown model architecture: 'unlimited-ocr2'`，真实OCR未成功，需隔离专用运行时；不阻断SVG/离线parser工作。
- Unlimited-SVG经PNG/JPEG data URL真实调用成功，两次真实教材图均XML有效、隔离Edge可渲染；但有标签重复/拼写/缺失、图标重叠和几何偏移，科学未通过。
- 两次教材调用temperature=0、max_tokens=8192，输出SHA不同；未修改LM Studio默认temperature=0.6/contextLength=32768，已卸载本轮加载的SVG实例。
- 原图没有人工签署参考SVG；本轮只证明有限协议和工程预览，不能补足S2/S3人工质量门。

## 10. 执行依赖、风险与未验证边界

### 实施前依赖

1. 真实 Unlimited-OCR-2 与 Unlimited-SVG 的服务版本、启动方式、协议文档、所选 endpoint/model、输入限制与网络授权。
2. 用户通过原生安全入口选择是否配置 key；本规划未也不能验证本机是否已有凭据。禁止在聊天、任务卡、截图或公共报告中粘贴 key。
3. 真实服务、选定测试页/图及冻结原图指纹；Windows 桌面/DPAPI 实际验收环境，必要时的 MinerU 可运行回退环境。
4. T01 的卡负责人冻结公共 DTO、错误码和模块写边界；T02 前冻结 OCR 参考与坐标判定规则；T03 前完成视觉/公式/未知具名人工冻结。
5. 实施时按项目纪律建立实际任务、分支、隔离测试目录、日志和独立审查；本建议没有执行这些动作。

### 未验证/不得外推

- 未探测 Unlimited-OCR-2/Unlimited-SVG 是否真实支持 OpenAI 兼容接口、图像输入、区域坐标、结构化输出或直接 SVG；未验证其模型权重、版本、价格、吞吐、资源占用或隐私行为。
- 未调用真实服务、未读取服务响应、未做 Windows 安装版/DPAPI 实测、未运行 Rust/前端测试；本规划本身没有证明代码修改可行或现有系统全量通过。
- 未证明 MinerU 在指定资料上可用或质量合格，回退仍需相同质量门；Linux 默认 OCR profile 路径为空是已见约束，不等于当前机器没有其他已配置 runtime。
- 未证明 OCR 全文、表格、公式、图注、bbox、坐标变换或阅读顺序正确；未证明 SVG 的科学、几何、来源映射、可访问性或 Obsidian 渲染正确。
- 未证明当前章 23 页、32 页 OCR 参考、40 视觉/36 公式/20 未知已人工签署；未证明任何知识事实改善、当前章合格或整书完成。
- 23 页与固定小图只是有限工程/科学样例，不能外推 710 页扫描书、1000 页规模、跨平台、24h、成本或所有 Obsidian 版本。
- 本次尝试用只读 Git 命令检查状态时遇到 Git `dubious ownership`，未修改全局 safe.directory；这不影响源码阅读，但实施者应在不降低安全性的前提下核实权威工作树和所有权后再操作 Git。

## 11. 建议主执行者下一次实际动作

由主代理决定是否正式签署/启动 B20-T01；本建议不自动开卡。若启动，先记录真实服务版本和协议未知项，将第 4 节 DTO、第 5 节写边界、第 6 节 probe 和本节的未验证边界并入该卡；服务尚未就绪时可以完成离线契约与反例，但真实适配验收必须等待真实探测，不兼容即 blocked。
