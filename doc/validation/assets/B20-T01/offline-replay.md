# B20-T01 保存请求/响应的离线重放与最小修复

日期：2026-12-12。性质：离线工程回归报告。未调用任何模型、未修改旧 run/旧数据库、不是科学质量或人工 gold 声明。

## 1. 输入与方法

- 旧 run：`210dde0b-2f51-4012-8ed5-d2ed64325b9b`（v6，物理页 34–56，125 attempts = 100 accepted + 25 failed）。
- 原始 request/response 在仓库外：`/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project/.noetome-compile/runs/<run>/attempts/<request_id>/`。
- 重放夹具由 `scripts/b20/extract_t01_fixtures.py` 只读抽取到仓库外 `/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures`，每个失败 unit 含 `case.json`、`unit.json`、`page.json`、`request-body.json`、`response.bin`、`receipt.json`；教材正文与模型响应不进入 Git。抽取器拒绝写入仓库内目录，要求精确页 revision，并比对 request/response 与 receipt 的 SHA-256。
- `crates/noetome-cli/src/production_compile/replay_tests.rs` 用真实的 `provider::prepare_with_source_page` 重建请求，并断言：
  - `messages[0]`（系统指令）允许漂移但打印 `B20_T01_PROMPT_DRIFT`；
  - `messages[1]` 的 `request_id` 与 `source_lines` 必须逐字节相等（科学载荷/锚点不变）；
  - 其余请求信封字段相等，且保存的 `model` 只能是当前固定模型的 ASCII 大小写别名；不接受任意模型名；
  - 保存的 `request-body.json` 字节 SHA-256 必须等于 case/receipt 的 `request_sha256`；
  - 空响应必须同时满足 `receipt.complete=false`、`failure_code=EXTRACT_TIMEOUT`、`response_bytes=0`、`response_sha256=空串哈希`，才记为 `TRANSPORT_EMPTY`；
  - 非空响应走真实 `provider::decode`；解码通过记为 `DECODE_ACCEPTED`（只代表解码层通过，不代表 `store.commit_batch` 生产提交通过）。
- 运行命令：`B20_T01_FIXTURES=/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures cargo test -p noetome-cli --lib b20_t01_replay -- --ignored --nocapture`。

## 2. 真实 RED（修复前）

在 `5e1f333`（本报告的测试提交）上，25 个保存响应重放得到：

| 实际结果 | 数量 | 与旧 run failure_code 对账 |
| --- | ---: | --- |
| `TRANSPORT_EMPTY`（response.bin 0 字节） | 13 | `EXTRACT_TIMEOUT` 13，一致 |
| `EXTRACT_API_INCOMPLETE`（finish_reason=length） | 9 | 一致；9 个响应均 `completion_tokens=8192`，`reasoning_tokens=8192` 仅 5/9（1 条 8116、3 条 usage 缺该明细）；8 条 content 为推理散文，1 条为 175 字节截断 JSON |
| `COMPILE_NO_ATOMS`（合法空 atoms） | 1 | 一致 |
| `COMPILE_EVIDENCE` | 1 | 一致（模型引用覆盖整个 2 锚点片段，违反现行“多编号不能全选”规则） |
| `EXTRACT_KNOWLEDGE` | 1 | 一致；候选内容 `[H+][OH−]/[H2O]` 被 `domain::plain_text` 的 `][` 链接保护误判 |

专门断言 `41e292fd-b44b-46ed-8513-05cddb756222` 应被接受的重放测试在修复前失败，错误码 `EXTRACT_KNOWLEDGE`；这是本卡记录的真实 RED。

另发现一项版本事实：25 个保存请求的系统指令与当前构建的系统指令全部不同（`B20_T01_PROMPT_DRIFT` 25/25），但 `source_lines` 锚点逐字节相等。因此本重放证明“解码路径可复现”，不能证明“旧提示词下旧失败的成因已全部消除”。

## 3. 最小修复（三轮，前两轮被对抗审查否决）

1. `ea0ad14`：直接允许 `][`，只保留 `](`/`]:` 拒绝。解码层 RED→GREEN，但破坏既有 `fixture_plan` 规则 `[幽灵][target]` 必须拒绝；该提交单独不可接受。
2. `84f2145`：只校验 `][` 左侧括号组，要求 ASCII 大写开头、长度≤12、含数字或 +/−。仍可绕过：`[A1][B]`、`[H+][x]`、`[H+][target]`、`[C6H12O6][x]` 均被放行，而它们是 CommonMark full reference link 语法；独立代码审查判 P0。
3. `240901a`：同时校验左右两组。只有两侧都满足“字母/数字 + 电荷符号、首字符大写、含数字或 +/−、长度≤12”的 `][` 才放行。当前允许 `[H+][OH−]`、`[H+][H2O]`；拒绝 `[幽灵][target]`、`[label][target]`、`[A][B]`、`[A1][B]`、`[H+][x]`、`[H+][target]`、`[H+][OH−][x]`、`[C6H12O6][x]`、`[H+][]`；`](`、`]:`、`![`、`[[` 仍拒绝。
   - 保守限制：`[ATP][ADP]`、`[pH][x]` 这类不含数字/电荷的相邻方括号仍会被拒；本卡不把该启发式宣称为完整 Markdown 解析器。

没有修改 `indexed_anchors::span()` 的“整片段证据”限制：现行请求指令已明示“本次请求有多个编号时，不能选取全部编号”，该失败是模型输出违反契约，不是校验器误拒。对应重放测试 `b20_t01_replay_whole_unit_model_violation_stays_red` 明确要求它继续返回 `COMPILE_EVIDENCE`。

## 4. 修复后 GREEN（`240901a` 及之后）

- `b20_t01_replay_saved_failure_taxonomy`：逐 case 断言 expected 与 actual 的映射；13 `TRANSPORT_EMPTY`（对应 `EXTRACT_TIMEOUT`）、9 `EXTRACT_API_INCOMPLETE`、1 `COMPILE_NO_ATOMS`、1 `COMPILE_EVIDENCE`、1 `DECODE_ACCEPTED`，总 25。
- `b20_t01_replay_plain_text_false_reject_is_green`：`41e292fd...` 从 `EXTRACT_KNOWLEDGE` 变为 `DECODE_ACCEPTED`。
- `b20_t01_replay_whole_unit_model_violation_stays_red`：`4e759fff...` 仍为 `COMPILE_EVIDENCE`。
- `domain::tests::plain_text_allows_adjacent_concentration_brackets`：通过，含上述正反例。
- `fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions`：通过。
- 3 个 replay 集成测试全部通过（`test result: ok. 3 passed`）。

## 5. 旧 local_openai / 云端 env / 错误配置基线（T01 入口）

在实施新的 local_multimodal profile 前，先重放既有保护；全部离线，无模型调用：

- `cargo test -p noetome-desktop workbench::local_probe_tests -- --nocapture`：4 passed。覆盖 loopback 未监听拒绝、错误模型/HTTP 错误/超大 metadata 拒绝、真实 loopback metadata 握手、凭据与授权闸。
- `cargo test -p noetome-cli --lib local_tests -- --nocapture`：3 passed。覆盖 local_openai 严格 JSON schema、账本缺失、非 loopback/HTTPS/路径/query 拒绝、超时与输出上限、credential_mode 必须为 none；云端 live 拒绝非 env 模式、错误 env 名、空 env、http endpoint、错误 model/超时/输出上限。
- 结论：现有 `local_openai` 的 none/loopback/固定路径保护和云端 env 拒绝基线在改动前为绿；新 profile 不得放宽这些保护。该基线不证明新 profile 已实现，也不证明任何模型科学质量。

## 6. 适用边界与环境记录

- 只覆盖 25 个历史失败 unit，不是 413 候选全量，也不是本章或整书质量通过。
- 13 个超时与 9 个推理截断属于网络/模型服务行为；本卡不重发付费请求，因此不能证明重试或新提示词已消除它们。
- 本卡不改旧 run；旧 run 的 `needs_review`、25 failed、IR revision 100 保持原样。冻结清单记录的 compile DB `369671a0...`、corpus DB `fd2bd980...` 与 mtime（2026-11-26/2026-11-20）在重放后未变。
- 重放只到 `provider::decode`，不执行 `store.commit_batch`；25/25 prompt drift 会使保存请求在生产提交时先触发 `COMPILE_REQUEST_CHANGED`，因此不能把 `DECODE_ACCEPTED` 写成“生产提交通过”。
- 全量 WSL lib 测试未绿：`NOETOME_TEST_PYTHON=python3 cargo test -p noetome-cli --lib` 为 897 passed / 106 failed / 4 ignored。已抽查的失败依赖测试夹具期望的 `target/debug/noetome.exe` 或 sidecar 进程夹具；`domain`、`fixture_plan`、`production_compile` 当前无失败。没有把 106 项逐个证明为环境原因，故只记录为“未通过”，不当作绿。T01 的验收只使用本卡聚焦测试与重放测试。
