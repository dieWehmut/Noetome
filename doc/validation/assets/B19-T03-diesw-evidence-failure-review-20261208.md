# B19-T03 diesw 真实 run 证据引文失败只读诊断（2026-12-08）

- 任务：task-13「只读定位真实 run 的证据引文失败」；Timeline tree=tree-f88050adc04f1e92；tasks=live。
- 执行者：evidence-diagnosis（qoder/Qwen4-Max，max）。
- 产品提交：`9760b3aa46ac61ce108e712e1fcb83f20bf2cee3`（安装版同源）；交接提交 `35716a3`。
- 主线 worktree：`/home/lyinn/project/Noetome-mainline`（分支 codex/b19-t03-local-provider @ 35716a3）。本会话 CWD 为 `/home/lyinn/project/Noetome`（codex/b15r-t01-packaging-audit @ a823588），交接文档与兄弟报告均只在主线树/35716a3 中，故本报告写入主线树。
- 失败 run：`add0e178-25f9-4ef1-8c04-d5fa0083f67b`；project `a1b57f0b-13c7-4718-b452-8eab0c2db580`；source `e7b6d358-b940-42f4-bdeb-1b41a36b40b6`（Biochemistry, Berg/Tymoczko/Gatto/Stryer，1227 页，sha256 129405d0…）。
- 数据根：`D:/Noetome/.artifacts/b19-t03/ui/runtime-data/projects-diesw-9760b3a-winps51/B19-T03-diesw-9760b3a`。

## 0. 只读合规声明

全程只读。未发任何真实模型请求；未重试/导出/删除；未修改生产库、账本、产品代码；未 commit/push；未用记忆工具。SQLite 一律以 `file:…?mode=ro&immutable=1` 打开（compile.sqlite / 单元文本），请求/响应原件以只读文件读取。代码引用一律取自 `git show 9760b3a:…`，未改动工作区产品文件。唯一写入即本报告。凭据字段在输出中一律脱敏，未读取/泄露明文密钥。

## 1. 结论速览

run 状态 `failed`，stage `extracting`，run 级错误 `COMPILE_UNIT_FAILURES`（连续 5 片段失败保护）。9 个 attempt 全部 HTTP 200、network_attempts=1、complete=true、finish_reason=stop；1 confirmed（p37）、8 failed。**这不是传输/协议线路故障，也不是 Unicode 规范化边界问题。** 失败分三族：

1. **6 单元 COMPILE_EVIDENCE（p34/35/36/38/39/42）**：模型引文不是固定单元文本的逐字字节子串。根因是**固定原文本身被 PDF 版面抽取污染**（侧栏/标题/图注/公式碎片插入句中、首字母下沉拆词），模型在引用时"清洗"了这些碎片或归一化了空白，导致 `unit.text.find(quote)` 精确匹配失败。
2. **1 单元 EXTRACT_API_CANDIDATES（p40）**：模型在 `measurement` 内多写了 `verification` 字段，违反 `deny_unknown_fields` 与 response_schema 的 `additionalProperties:false`，serde 反序列化拒绝。属模型 schema 违规，协议校验正确。
3. **1 单元 EXTRACT_API_CANDIDATES（p41）**：模型输出 JSON 语法错误（`"value_status":"known,"verification"` 缺右引号），strict_json 拒绝。属模型生成错误，协议校验正确。

提示词（ANCHOR_INSTRUCTION，strategy 3）要求"逐字复制、不规范化空白或符号、引文在单元内逐字唯一"，本身自洽；但它作用在被污染的固定文本上，与模型产出可读引文的倾向冲突。p37 全部 17 条引文逐字命中证明 anchor+重定位回退在干净文本上有效。

## 2. 校验代码锚点（均取自 9760b3a）

- `crates/noetome-cli/src/production_compile/precise_evidence.rs:31` `pub(super) fn verify_quotes(evidence: &mut [CandidateEvidence], units: &[RequestUnit]) -> Result<(), ProjectError>`。
  - :66 `let excerpt = if supplied == quote { supplied } else { … }`：先按模型给的字节半开区间切片，若切片≠引文则进入重定位。
  - :70–72 `let start = unit.text.find(quote).ok_or_else(|| error("COMPILE_EVIDENCE", "证据引文在固定原文单元中不存在。"))?`：**精确字节子串查找，无任何空白/Unicode 归一化回退**。
  - :74–79 重叠唯一性检查：`let next = start + first_char.len_utf8(); if unit.text[next..].contains(quote) { … "证据引文在固定原文单元中重复，无法唯一重定位。" }`。
  - :86 `entry.excerpt_sha256 = sha256(excerpt.as_bytes())`：以实际切片重算摘要。
- `crates/noetome-cli/src/production_compile/provider.rs:311` `fn decode(…)`；:367 `precise_evidence::verify_quotes(&mut candidates.evidence, &prepared.units)?`（在候选解析之后调用）。:259 strategy==ANCHOR 时选 `precise_evidence::ANCHOR_INSTRUCTION`。
- `crates/noetome-cli/src/extraction_api_wire/chat.rs:49` `fn candidate_value(…)`；:96 `strict_json(text.as_bytes()).map_err(|_| error("EXTRACT_API_CANDIDATES"))`；:103 `serde_json::from_value(candidate).map_err(|_| error("EXTRACT_API_CANDIDATES"))`。**解析/反序列化先于 verify_quotes**，故 p40/p41 记录为 EXTRACT_API_CANDIDATES 而非 COMPILE_EVIDENCE。
- `crates/noetome-cli/src/extraction_api_wire.rs:205` `fn strict_json(bytes) -> serde_json::from_slice::<Unique>(…)`（Unique 拒绝重复键/非有限数/尾随 JSON）。
- `crates/noetome-cli/src/extraction_model.rs:19–23` `macro_rules! object` 对每个结构加 `#[serde(deny_unknown_fields)]`；:123 `object!(CandidateAtom { atom: KnowledgeAtom, measurement: Option<Measurement> })`；:124 `object!(Measurement { value_status, value: Option<String>, unit: Option<String>, conditions: Vec<String> })`——**仅 4 字段，多写即拒**。
- `crates/noetome-cli/src/production_compile/mod.rs:512` `const MAX_CONSECUTIVE_UNIT_FAILURES: usize = 5`；:514 `fn unit_scoped_failure` 匹配 `COMPILE_REQUEST_FAILED | COMPILE_CANDIDATE_FAILED`；:521 `fn handle_unit_result`（Ok 重置计数，unit-scoped Err 累加，≥5 抛 COMPILE_UNIT_FAILURES）；:923 把 decode/verify 的内层错误（COMPILE_EVIDENCE / EXTRACT_API_CANDIDATES）经 `store.mark_unit_failed(…e.code()…)` 记入 issues 后，包装为 `COMPILE_CANDIDATE_FAILED`（"候选协议校验失败；停止新批次并保留原件：{e}"）。这解释了 issues 表存内层码、run 级错误链为 COMPILE_UNIT_FAILURES→COMPILE_CANDIDATE_FAILED→内层。
- `crates/noetome-cli/src/production_compile/model.rs:9` `ANCHOR_REQUEST_STRATEGY: u32 = 3`（本 run config request_strategy_version=3）。

## 3. 逐单元失败表（按 rowid/页序）

ev 统计列 = 总引文 / 切片即等 / 精确重定位成功 / 仅空白归一化可配 / 仅NFC可配 / 完全不匹配 / 重复。p40/p41 生产在 verify_quotes 之前即拒，其 ev 统计为本诊断 Python 重放结果（仅供参考）。

| 页 | request_id(前8) | unit_id(前8) | DB issue 码 | ev 统计 | 首个失败引文 vs 固定原文 | 成因族 |
|---|---|---|---|---|---|---|
| 34 | c11ec71e | f3e4551e | COMPILE_EVIDENCE | 7/0/4/0/0/3/0 | tmp_e4 引文 `Since the\ndiscovery that biological molecules such as urea could be synthesized\nfrom nonliving components in 1828`；固定原文 `Since the\nOUTLINE\ndiscovery that…` | 侧栏 OUTLINE 插入句中，模型删除 |
| 35 | f1ab13c8 | 2bc53eb1 | COMPILE_EVIDENCE | 10/0/7/0/0/3/0 | e4 引文 `biochemistry is the study of the chemistry of life\nprocesses.`；固定 `…life\nCH OH\n2\nprocesses.` | 公式碎片 CH OH 2 插入，模型删除 |
| 36 | 437dcf66 | 19e259a9 | COMPILE_EVIDENCE | 14/0/0/4/0/10/0 | e1 引文 `Key metabolic processes also are common to many organisms.`；固定 `K ey metabolic processes…` | 首字母下沉拆词 K ey；另 e2/e3 仅换行↔空格差异 |
| 37 | ec26e51b | 389b901f | （accepted） | 17/0/17/0/0/0/0 | 无；17 条全部精确重定位命中 | 唯一成功，证明 anchor 回退有效 |
| 38 | 286076b5 | ed55244a | COMPILE_EVIDENCE | 13/0/4/0/0/9/0 | ev2 引文 `In\n1953, James Watson and Francis Crick deduced…`；固定 `In\n1.2 DNA: Form and Function\n1953, James Watson…` | 节标题插入，模型删除 |
| 39 | c3ee06ce | 0ab28d93 | COMPILE_EVIDENCE | 14/0/9/0/0/5/0 | tmp_ev_06 引文 `The discovery that DNA from natural sources exists in a double-helical\nform with Watson–Crick base pairs…`；固定 `T he discovery that DNA…` | 首字母下沉拆词 T he |
| 40 | 7842d177 | ec4775b3 | EXTRACT_API_CANDIDATES | 23/0/17/0/0/6/0（重放） | 生产拒绝点：atom[18].measurement 多字段 `verification:"unverified"`（schema 仅 conditions/unit/value/value_status）。重放首引文 E3 `Because covalent bonds…expended\nto break them.` vs 固定 `…expended\n1.3 Chemical Concepts\nto break them.` | 模型 schema 违规（多字段）；另有页眉插入潜在引文不匹配 |
| 41 | 157bd518 | 16d858db | EXTRACT_API_CANDIDATES | JSON 无效 | strict_json 失败 @char5448：`"value_status":"known,"verification":"unverified"`（known 后缺右引号）。finish=stop，completion_tokens=4198，content 12882 字符，尾部完整 | 模型 JSON 语法错误（非截断） |
| 42 | 8526714f | f6157f3a | COMPILE_EVIDENCE | 13/0/12/0/0/1/0 | e6 引文 `The interactions of nonpolar molecules with water\nmolecules are not as favorable as are interactions between\nthe water molecules themselves.`；固定 `…water\nFIGURE 1.11 Structure of ice. Hydrogen bonds (shown as\nmolecules are not as favorable…dashed green lines) are formed between water molecules to\nthe water molecules themselves.` | 图注插入句中，模型删除 |

连续失败计数：p34/35/36 失败（3）→ p37 accepted 重置 0 → p38/39/40/41/42 失败（5）→ 触发 `COMPILE_UNIT_FAILURES`。页 43–56 共 14 单元仍 pending。confirmed 批次入库 4 concepts / 16 atoms / 17 evidence（与交接一致）。

## 4. 最小失败单元

- **单引文级最小复现**：p36 e1（unit 19e259a9，request 437dcf66）。引文 `Key metabolic processes also are common to many organisms.` 与固定原文 `K ey metabolic processes also are common to many organisms.` 仅差首词内一个空格（下沉首字母 K 被抽成独立 token）。`unit.text.find(quote)` 因这一个空格返回 None → COMPILE_EVIDENCE。这是不依赖任何多行/图注/公式的最纯净失败样本。
- **run 停止级触发单元**：p42（unit f6157f3a，request 8526714f）e6 图注插入，是第 5 个连续失败，直接触发 COMPILE_UNIT_FAILURES。
- **协议级最小样本**：p41 的 `"known,"` 缺引号（单字符级 JSON 语法错误）；p40 的 measurement 多一个 `verification` 键（单字段级 schema 违规）。

## 5. 根因分类与协议/提示词/模型区分

### 5.1 语料/抽取 fidelity（上游根因，使能 6 个 COMPILE_EVIDENCE）
固定单元文本（compile.sqlite units.unit_json.text，即送入模型的 request.unit.text）本身含版面污染：
- 侧栏/标题/图注/页眉插入句中：OUTLINE（p34）、1.2 DNA: Form and Function（p38）、FIGURE 1.11 Structure of ice…（p42）、1.3 Chemical Concepts（p40）。
- 公式碎片插入：CH OH 2（p35）。
- 首字母下沉拆词：K ey（p36）、T he（p39）、A s（p35）、d ouble（p38）、M ost（p38）。
- 反向文本碎片（p36 单元开头 `smsinagroorciM ielcun 3 sgnieb…`，对应 PDF_TEXT_ORIENTATION issue）。
- 字形编码残留 `(cid:2)`（p40，对应 PDF_TEXT_ENCODING issue）。
这些在存储的固定文本中直接可见，无需重解析 PDF。模型引用"干净句子"时必然与含碎片的固定文本不逐字相等。**这是 6 个 COMPILE_EVIDENCE 的共同上游根因。**

### 5.2 模型错误（DeepSeek-Flash，resolved_model=auto）
- 引文清洗/归一化：删除上述碎片（p34/35/38/40/42）、修复下沉拆词（p36/39）、换行↔空格归一化（p36 e2/e3，4 条 ws_only）。违反 ANCHOR_INSTRUCTION"逐字复制、不规范化空白或符号"。
- schema 违规：p40 measurement 多写 verification。
- JSON 语法错误：p41 known 后缺右引号。
模型并非全错：p37 全 17 条逐字命中，其它单元也有大量精确重定位成功（p42 12/13、p39 9/14、p40 17/23），说明模型在未被污染的句子上的逐字复制能力达标。

### 5.3 协议（wire/transport/schema 严格性）——按设计工作，非故障
- 传输：9/9 HTTP 200、complete、finish=stop、usage 齐全、network_attempts=1，无重试/超时/截断。
- strict_json + deny_unknown_fields 正确拒绝了 p40（多字段）与 p41（坏 JSON）。这是协议对模型错误的正确拦截，不是协议 bug。
- verify_quotes 的精确字节匹配 + 唯一性 + 实际切片重算 sha256 按设计执行；无归一化回退是**有意契约**（提示词明令禁止规范化），不是缺陷。

### 5.4 提示词——自洽但与污染数据冲突
ANCHOR_INSTRUCTION（strategy 3）要求逐字唯一引文、禁止手算偏移/SHA、照抄完整 anchor 起止。p37 证明该契约在干净文本上可被模型满足。问题不在提示词语法，而在它假设固定文本是"可直接逐字引用的连续原文"，但实际固定文本被版面碎片打断。模型在"可读引文"与"逐字契约"间选择了前者。

### 5.5 Unicode 匹配边界——本 run 非活跃失败边界
- 全部 9 单元 nfc_only=0：没有任何引文是"仅 NFC 归一化后才匹配"。
- 单元含非 ASCII（– — ' ' " " Å ⁻¹ 等），含这些字符的引文（如 Watson–Crick）要么逐字命中、要么因版面/空白失败，**无一因 NFC/NFD 差异失败**。
- 唯一空白类失败是 p36 的 4 条 ws_only（换行↔空格），属空白归一化而非 Unicode 范式。
- 结论：**Unicode 规范化不是本次失败的边界**；真正的边界是"字节精确子串 vs 被版面污染/拆词的固定文本 + 模型清洗"。未探测 NFKC/兼容折叠（数据未指示其必要）。

## 6. 剩余缺口与未验证项（诚实声明）

1. 本诊断以 Python **重放** verify_quotes 逻辑（字节切片 + str.find + 重叠唯一性 + ws/NFC 探针），**未运行生产 Rust 二进制**对这些响应做实测（那需要构建/运行产品代码，超出只读范围）。分类忠实于 9760b3a 源码，且 issues 表记录的 DB 码（COMPILE_EVIDENCE×6、EXTRACT_API_CANDIDATES×2）独立佐证了每单元失败族。
2. p40 根因（measurement.verification 多字段）由 deny_unknown_fields + 字段差集 + response_schema additionalProperties:false 推定，已确认该多字段存在且 schema 禁止；未做 Rust serde 实测复现。置信高。
3. p41 坏 JSON 由 Python json.loads 在精确 char 报错确认；strict_json(serde Unique) 同样会拒。置信高。
4. 固定文本污染源自 PDF 版面抽取（pdfplumber/pypdf）。本诊断读取的是 compile.sqlite 中**已抽取的固定单元**，未重跑抽取、未重解析 raw.pdf。污染在存储文本中直接可见，但"何种抽取设置/后处理能消除碎片"属实现者设计决策，不在本只读审查内。
5. 所有响应 resolved_model="auto"（请求 model="DeepSeek-Flash"）。无法确认网关后端实际服务模型（无网关内部访问）；此为供应商侧观察，非失败成因。
6. 账本数字（accounted=1,447,471 / remaining=7,798,461 / pending=754,068 / model_attempts=317）引自交接文档，本诊断**未读取/未核验账本**（避免触碰生产预算数据）。
7. 未评估"引入归一化容错匹配"是否科学安全——那是产品决策，非本审查结论。
8. 未发真实模型请求，故无法验证"换提示词/换模型/清洗固定文本后能否通过"；任何修复效果须由后续受控 live 验收证明，不能据本只读诊断宣称。

## 7. 给实现者的定位摘要（非指令，仅事实）

- 6 个 COMPILE_EVIDENCE 的共性是固定文本含版面碎片/拆词，模型引文清洗后不逐字。最小样本 p36 e1（K ey vs Key）。
- 2 个 EXTRACT_API_CANDIDATES 是模型输出违规（p40 多字段、p41 坏 JSON），协议拦截正确。
- 协议线路与 Unicode 范式均非本 run 失败边界。
- 唯一成功 p37 证明 anchor 重定位回退在干净逐字引文上有效。
