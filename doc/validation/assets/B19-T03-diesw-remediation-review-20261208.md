# B19-T03 diesw 历史冻结兼容修复 — 独立复核（task-12）

- 审查者：diesw-review（独立子代理，非实现者；与 task-6 NO-GO 审查同一人，环境已重建）
- 日期：2026-12-08（Asia/Shanghai）
- Timeline：tree=tree-f88050adc04f1e92；tasks=provider-completion,close；task-12
- 工作树：/home/lyinn/project/Noetome-mainline；分支 codex/b19-t03-local-provider；HEAD c9e7edf（未提交）
- 方法：只读审查修复 diff + 自跑有界 focused 测试 + 独立对抗性探针（临时目录克隆，未写仓库夹具）。未发真实模型请求；未读明文密钥；未用 OpenViking/记忆工具；除本报告外未写仓库文件、未 commit/push。
- 解释器：/tmp/diesw-review-venv（CPython 3.12.14 + pillow 13.0.0，uv 建）；Rust ~/.local/bin/cargo。

## 结论：GO（限本次历史冻结兼容修复范围）

task-6 的 P0 已正确修复，P1-b 已修复，diesw-only live 边界与所有冻结/预算/严格 JSON 约束经独立核验未弱化。目标套件全部自跑通过：prepare_visual 21、verify_scan 52、Rust 30、desktop 122/0。
⚠️ 但 P1-a（Windows 原生 text-api credential 验证）仍未闭合——WSL 下 11×launch-failed 依旧、native_cli 2 skip，无原生复跑证据。本次 GO 仅覆盖历史冻结兼容修复本身，不代表 B19-T03 diesw live 路径全平台验收完成。P1-a 必须在选定构建 runtime 上原生复跑后方可宣称闭合，不得以 WSL skip/fail 冒充通过。

---

## 修复范围（仅 3 文件，与 lead 指派一致）
`git diff --numstat`：
- scripts/verify_scan_formula.py +64/-6
- tests/test_verify_scan_formula.py +82/-7
- tests/test_text_api_native_cli.py +3/-0
Rust（scan_api.rs / extraction_api_config.rs）、packaging-frozen.json、invoke_*.ps1、prepare_visual 测试/脚本、visual-compatibility 夹具均相对 task-6 审查时未再改动（修复未触碰产品 Rust/PS1/冻结）。

## P0 修复核验 — 上下文感知，diesw-only 未弱化

### 实现（scripts/verify_scan_formula.py）
- :54-57 新增 `HISTORICAL_VISUAL_COMPATIBILITY_FREEZES`（两包→manifest SHA 锚）与 `HISTORICAL_LIVE_ROUTE=('https://ai.1343263.xyz/v1/chat/completions','deepseek-flash','NOETOME_TANGMAO_API_KEY')`。
- :325-333 `api_config_schema` **保持 diesw-only**：live 仍 `exact(triple,(LIVE_ENDPOINT,'DeepSeek-Flash','NOETOME_DIESW_API_KEY'))`；local 仍数字环回+noetome-test-+NOETOME_TEST_SCAN_CREDENTIAL。未全局放宽。
- :336-371 新增 `historical_frozen_route(api_path,config,config_raw,vault)`：仅当 (a) transport=live 且 triple==历史路由；(b) api_path 与 vault 同处一个已知冻结根下；(c) 该根 frozen-sha256.json 的 SHA==锚 且 producer==independent_visual_compatibility_freeze；(d) config 字节 pin 匹配；(e) vault 内每个现存文件字节 pin 匹配——才返回 True。混合/未知路由直接 assert diesw-only 失败；异常一律 return False（fail-closed）。
- :705-714 `verify_output`：历史路径命中→`api_config_structure`（保留全部限额/预算/能力边界）+ exact 历史 triple；否则→`api_config_schema`（diesw-only）。**其余语义检查（author_match、源保全、inventory 集合相等、预算、unknown）全部不变继续跑**。

### 锚真实性（sha256sum 实测，非引用）
- fixtures/visual-compatibility/frozen-sha256.json = `9d65fc4ae8b3d4b70608c0453b894675aff0d61e2d317acf31b442c54c57915c` ✓ 匹配 :55
- fixtures/visual-compatibility-corrected-v2/frozen-sha256.json = `c174f543947b6e72c7ef7e786624c4d2fa870342df79abcd9d0fc7fbb90cc60d` ✓ 匹配 :56
- 两锚在 HEAD 的 tests/test_prepare_visual_compatibility.py:27,364 已存在（非本次新造），夹具相对 HEAD 未改 → 锚定的是真实历史冻结，非为放行而临时编造。

### 独立对抗性探针（临时克隆 + 重定向 V.REPO，仓库夹具 0 改动）
| 探针 | 结果 | 判定 |
|---|---|---|
| A1 authorized-stop 换历史路由 → api_config_schema | ASSERT only authorized live route | ✓ 新 live 仍 diesw-only |
| B0/B1 真实历史夹具 historical/verify_output | True / passed | ✓ 历史证据恢复可读 |
| C 篡改 vault scan.json(published=true) | historical False；verify_output ASSERT | ✓ 篡改拒 |
| D 混合路由(历史 model+diesw endpoint) | ASSERT only authorized live route | ✓ 混合拒 |
| E 历史路由配置移到冻结根外 | historical False | ✓ 根外拒 |
| F 编辑 freeze manifest(scope 改) | historical False（锚不匹配） | ✓ 锚篡改拒 |
| G diesw 路由走 historical | False；api_config_schema 接受 | ✓ diesw 不经历史路径 |
| H 删 scan.md / I 加 extra.bin | historical False（I）；verify_output 拒（H） | ✓ 见下 P2 |
| J 第三未知 live 路由(evil.example) | ASSERT only authorized live route | ✓ 未知拒 |
| K local_http_test 配 https diesw | ASSERT numeric loopback only | ✓ local 边界未弱化 |
| L5 vault 内 symlink | historical False（guard_path 拒链接） | ✓ 链接拒 |
| M 逐个删除 18 个 pinned vault 文件 | verify_output 18/18 全拒（0 ACCEPTED） | ✓ 下游完整性兜底 |
| N1 clear 配置 + sign vault（同根跨案例） | guard True；verify_output ASSERT source-case 保全 | ✓ 下游拒（见 P2） |
| O corrected-v2 基线/篡改 | 基线 True；篡改 recognized.tex 拒 | ✓ 第二包同样锚定 |

结论：历史路由放行被严格限定在“字节锚定的已知冻结证据”，新授权 live 配置永远走 diesw-only `api_config_schema`，与 Rust scan_api.rs:93-96 的 diesw-only pin 保持 parity。未用一个安全弱化换另一个。

### 新增回归测试（tests/test_verify_scan_formula.py，5 个，自跑通过）
- test_default_schema_still_rejects_historical_and_mixed_live_routes
- test_byte_anchored_frozen_history_is_accepted_in_both_freezes
- test_tampered_or_unanchored_evidence_never_uses_historical_route
- test_verify_output_rejects_mixed_route_even_inside_frozen_package
- test_unpinned_vault_file_blocks_historical_acceptance
这些测试独立钉住“diesw-only 不弱化 + 历史仅锚定放行 + 篡改/混合/未锚定拒”，与我的探针一致。

## P1-b 修复核验 — native_cli scrub
tests/test_text_api_native_cli.py:206-209 capture() scrub 列表新增 `NOETOME_DIESW_API_KEY`，并保留 `NOETOME_TANGMAO_API_KEY`（defense in depth，注释明确）+ NOETOME_TEST_TEXT_CREDENTIAL。与姊妹 test_text_api_credential.py:192 一致。真实 diesw key 不再被继承进 native 测试子进程。✓

## 自跑 focused 测试（独立验收，真实退出码/计数）
- `cargo test -p noetome-cli --test extraction_api` → **7 passed / 0 failed**
- `cargo test -p noetome-cli --test scan_formula` → **16 passed / 0 failed**
- `cargo test -p noetome-cli --lib extraction_api_config` → **7 passed**（992 filtered）
- Rust 合计 **30** ✓（与 lead 期望一致）
- venv `python -m unittest tests.test_prepare_visual_compatibility` → **Ran 21, OK**（task-6 的 6 失败已消除）
- venv `python -m unittest tests.test_verify_scan_formula` → **Ran 52, OK**（47→52，+5 新历史 pin 测试）
- venv `python scripts/verify_desktop_package.py` → **合计 122 项检查：失败 0、提示 0**

## 冻结/边界回归护栏（重核未弱化）
- sha256sum：invoke_compile_credential.ps1=7e57ce67…/12426B、authorized-stop.json=316e180d…/587B、frozen-sha256.json=0937c221… 均匹配 packaging-frozen.json / frozen-sha256.json / API_PROFILE_FREEZE_SHA。
- verify_scan_formula.py:48 FROZEN_SHA=99789373…（原作者冻结）未改；:296-298 STRATEGY=tangmao-vision-scan-v1 / RESERVATION=request_utf8_bytes_plus_1024_v1 / LIVE_ENDPOINT=diesw 未改。
- Rust scan_api.rs:93-96 live 三元组仍 diesw-only（endpoint==LIVE_ENDPOINT && DeepSeek-Flash && NOETOME_DIESW_API_KEY）；extraction_api_config.rs:402-408 chat 端点仍要求 DeepSeek-Flash 精确大小写、legacy responses 仍小写 deepseek-flash。修复未触碰这两文件。
- api_config_structure（:303-322）保留全部限额：input≤12MiB、response≤1MiB、output 16..8192、timeout≤60000、max_requests≤1、max_total_tokens≤2^64-1、price 正有限。历史路径仍跑这些边界。
- authorized-stop.json limits/budget/capabilities 与 HEAD 一致（max_requests=0、max_total_tokens=1）。

---

## P1-a — 仍未闭合（Windows 原生覆盖缺口，必须如实记）
- 我自跑 venv `python -m unittest tests.test_text_api_credential` → **Ran 11, FAILED (failures=11)**，全部 `text-credential-invoke: launch-failed`（exit 2/3）。根因 scripts/invoke_text_api_credential.ps1:63-71（ProcessStartInfo 重定向 stdio + EnvironmentVariables 注入，WSL interop 限制）；该脚本相对 HEAD 未改，属既有 WSL 限制非本次修复引入。
- venv `python -m unittest tests.test_text_api_native_cli` → **Ran 2, OK (skipped=2)**（BINARY=target/debug/noetome.exe 在 WSL 不存在，设计 skip）。
- doc/execution/B19-T03_DIESW_RECOVERY_STATUS_20261208.md 与 doc/validation/assets/ 下**无 Windows 原生 text_api_credential/native_cli 复跑证据**。lead 所称“原生复跑 P1-a”尚未落盘可核验产物。
- 判定：P1-a **OPEN**。diesw 迁移触及的 text-api credential invoke 路径（NOETOME_DIESW_API_KEY）在 WSL 不可验、原生未验。须在选定构建 runtime（recovery doc 记安装根 C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-9760b3a；构建 runtime python.exe 路径需 lead 提供）上原生复跑该 11 测试 + native_cli 2 测试，确认 launch-failed 消除、真实 key 不回显，方可闭合。我权限固定不能自行扩权跑原生；需 lead 给 runtime python.exe 绝对路径与 NOETOME_TEST_NATIVE_CLI 二进制路径。

## P2（防御纵深观察，不阻断本次 GO）
- **historical_frozen_route 完整性非自足**：该 guard 只正向遍历 vault 现存文件查 pin（:367-369），不做反向“所有 pinned 文件均在场”检查。故删除某 pinned 文件（L1 scan.md / L2 plan.json）或同根跨案例混配（N1 clear 配置+sign vault）时 guard 仍返回 True。**但唯一生产调用方 verify_output 下游兜底**：M 探针逐个删 18 个 pinned 文件 → verify_output 18/18 全拒（inventory 集合相等 :773 + pins(source) + author_match）；N1 跨案例 → verify_output ASSERT source-case 保全。故验收面安全，无 exploitable 放行。建议（非阻断）：guard 内补反向完整性（set(vault 现存)==set(该 vault 的 pinned 名)）使其自足，避免未来新增调用方仅依赖 guard 而漏判；并把部分删除导致的 KeyError/FileNotFoundError 收敛为清晰 assert（当前仍 fail-closed，仅错误信息不够整洁）。
- task-6 其余 P2 卫生项仍在（本次修复范围外，未要求修）：tests/test_chapter_scope.py:28 scrub 仍 NOETOME_TANGMAO_API_KEY（合成配置不读 diesw key，功能无影响）；workbench.rs:1421 负例夹具 credential_env 旧名（deny_unknown_fields 拒因未知字段，测试通过，惰性）。建议后续同批清理。
- 范围纪律：工作树仍含 sidecars/corpus_pdf/worker.py(+356)、tests/test_corpus_pdf.py(+286)、dev-log/*、handoff 等超 diesw 范围改动。recovery doc 已明确“只提交 diesw/审查/交接范围，不混入 corpus-PDF/账本历史”。提交时须拆分。

## 未覆盖 / 边界
- Windows 原生 text_api_credential / native_cli 未复跑（P1-a OPEN）。
- 真实 PDF / 真实模型抽取 / 科学正确率 / 章节闭环 / Obsidian 阅读验收未做（任务禁真实请求；recovery doc 记真实 run add0e178 在暂停前 failed，B19-T03 章节闭环未完成不能 complete）。
- sidecars/corpus_pdf/worker.py、tests/test_corpus_pdf.py 属独立工作流，未审（超范围）。
- scripts/validate_extraction_chat.py 未跑（不在 focused 集，仅环回负例）。

## 给 lead 的下一步
1. 本次历史冻结兼容修复 **GO**：可纳入 diesw 提交范围（3 文件 + 审查/交接文档），P0/P1-b 已闭合且 diesw-only 未弱化。
2. **P1-a 仍 OPEN**：在构建 runtime 上 Windows 原生复跑 text_api_credential(11) + native_cli(2)，落盘真实退出码证据后再宣称 diesw live 路径全平台验收。给我 runtime python.exe 与 NOETOME_TEST_NATIVE_CLI 路径我可代为独立复跑。
3. P2 guard 反向完整性建议酌情同批修；提交拆分 diesw 范围与 corpus-PDF/dev-log。
4. B19-T03 整体在章节闭环/真实 run 恢复完成前不能 complete（recovery doc 纪律）。

—— diesw-review（独立复核；历史冻结兼容修复 GO；P1-a Windows 原生缺口 OPEN，不得冒充通过）