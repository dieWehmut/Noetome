# B19-T03 diesw 迁移独立对抗性审查（2026-12-08）

- 审查对象：工作树 `/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`，提交范围 `c45c6be..9760b3a`（5 个提交：f283242 / da6d039 / f2184fa / 735d312 / 9760b3a）及相关测试。
- 审查时 HEAD=`c9e7edf`（9760b3a 的后继，仅追加交接文档与一处测试断言回退 0296708，产品 diff 已核对）。按 lead 指示，构建钉为 `9760b3a`，`0296708` 的文档/测试回退排除在构建基点之外；本报告行号以当前工作树为准（与 9760b3a 的产品代码一致，唯一差异是 workbench.rs:1421 测试 fixture 在 HEAD 回退为 TANGMAO，见 F4 备注）。
- 方法：只读静态审查 + 离线测试复现。**未发送任何真实模型请求，未读取/显示任何明文密钥**（测试仅使用仓库内公开合成值与 DPAPI 公共测试夹具）。未修改任何产品代码；唯一写入为本文件。未提交用户改动（dev-log/*、sidecars/corpus_pdf/worker.py、tests/test_corpus_pdf.py、doc/execution/B19-T03_HANDOFF_20261201.md、未跟踪 WSL_CONTINUATION 文档）审查前后 `git status` 一致，全部保留。
- 任务：team task-1（tree=tree-f88050adc04f1e92），已按 revision 1 claim。

## 总结论

**迁移半完成，存在两处 P1 功能死锁与一处 P1 打包冻结漂移；compile（整本 PDF 编译）路径迁移一致且 fail-closed 语义完好。不能宣称真实 diesw 模型已验收。**

| 编号 | 严重度 | 结论 |
| --- | --- | --- |
| F1 | P1（高） | text-api live 抽取路径死锁：PS1 闸门/桌面配置已迁 diesw，Rust 校验器仍旧 pin，任何 live 文本抽取都无法发出请求 |
| F2 | P1（高） | scan-formula live 扫描路径死锁：同构矛盾（scan_api.rs 未迁移 vs invoke_scan_api_credential.ps1 已迁移） |
| F3 | P1（高，lead 问询确认） | packaging-frozen.json 对 invoke_compile_credential.ps1 的旧 hash 导致桌面冻结审计失败（已复现 exit 1），并卡 CI 安装器工作流 |
| F4 | P2（中） | 三个 Windows 凭据/profile 测试套件与已迁移 helper 矛盾，本机复现 28 项失败；CI 全量 Python 门禁会红 |
| F5 | P2（中） | verify_scan_formula.py 仍构造旧 live 路由并断言其为唯一授权路由，与迁移后的产品矛盾 |
| F6 | P3（低） | test_native_winps_hash… 在 WSL 互操作下失败：先于本范围存在（f491ec7），非迁移引入，但会卡 CI 安装测试步骤 |
| PASS | — | compile 路径三处一致；凭据路径切换正确；旧 run 钉死配置不可被重试切到 diesw；未知预算不释放、不自动重试；严格 JSON 全链路保持 |

## F1（P1）text-api live 抽取死锁

已迁移的一侧：
- `crates/noetome-desktop/src/workbench.rs:25-26`：`const ENDPOINT = "https://ai-ext.diesw.tech/v1/chat/completions"`、`const MODEL = "DeepSeek-Flash"`。
- `crates/noetome-desktop/src/workbench.rs:230`：`extract()` 写出的 text-api-config.json 使用 diesw 端点 + `DeepSeek-Flash` + `NOETOME_DIESW_API_KEY`。
- `scripts/invoke_text_api_credential.ps1:31`：live 闸门 `-cne 'NOETOME_DIESW_API_KEY' -or … -cne 'https://ai-ext.diesw.tech/v1/chat/completions' -or … -cne 'DeepSeek-Flash'` 则 `throw 'stop'`。

未迁移的一侧（本范围 diff 未触及该文件）：
- `crates/noetome-cli/src/extraction_api_config.rs:271`：`const SELECTED_CHAT_ENDPOINT: &str = "https://ai.1343263.xyz/v1/chat/completions";`（旧网关）。
- `crates/noetome-cli/src/extraction_api_config.rs:382-388`：live + openai_chat_completions 必须 `config.endpoint == SELECTED_CHAT_ENDPOINT`，否则 `EXTRACT_API_ENDPOINT`（:389-395）。
- `crates/noetome-cli/src/extraction_api_config.rs:396-402`：命中网关端点时 `config.model != "deepseek-flash"`（小写）即 `EXTRACT_API_CONFIG`。diesw 配置即使端点放行也会被模型大小写拒绝。

可达链（UI 真实入口，非死代码）：
1. `apps/desktop/src/AppLegacySources.tsx:59`「生成候选（调用模型）」按钮 → `apps/desktop/src/useWorkbench.ts:235` `invoke("source_extract")`（AppSources.tsx:17「文本与旧资料」tab 渲染）。
2. `crates/noetome-desktop/src/main.rs:378` `source_extract`（:678 注册于 generate_handler）→ `workbench.rs:189 extract()`。
3. `workbench.rs:230` 写 diesw 配置 → `scripts/invoke_text_api_credential.ps1:65` 启动 `noetome extract api …`（:31 闸门要求 diesw）。
4. `crates/noetome-cli/src/main.rs:332` → `extraction_api.rs:334 SelectedConfig::open` → `extraction_api_config.rs:451 validate` → 拒绝 diesw 端点/模型。

矛盾闭环：过 PS1 闸门的配置（diesw）必被 Rust 拒；过 Rust 的配置（旧网关+deepseek-flash+TANGMAO）必被 PS1 拒。**live 文本抽取不可能发出任何请求**。`request_run.rs:620-634` 仅允许 local_http_test，不受影响；`extraction_api_config.rs` 的 responses 路由（:270 SELECTED_GATEWAY_ENDPOINT 旧网关）同样未迁移，但桌面 text 路径走 chat。

失败形态与预算后果（fail-closed 但非无害）：
- helper 在启动 CLI **之前**已写预留：`invoke_text_api_credential.ps1:50-60`（reservationApplied=true，pending_reserved_tokens += cap）。CLI 在 `SelectedConfig::open` 即失败（main.rs:346-348 仅 stderr + exit code，无 JSON stdout），helper :85-105 解析不到 report → `confirmed_total_tokens=null` → :106-109 不退款 → 记录停留 `usage_unknown`（:86），exit 2（:119）。
- 即每次点击「生成候选」都会在共享账本上留下一笔 **0 网络尝试却按未知保留** 的预留（cap=min(remaining,524288)，workbench.rs:229）。这不违反「未知不释放」的产品语义（helper 无法区分未发送与已发送），但会把可用余额逐步锁死；恢复只能走显式确认的 RestoreLedger（workbench.rs:441-446，text_model_profile.ps1:79-92 固定 33185/十条快照校验），而该快照恢复会抹掉 diesw 新历史——与交接文档「不擅自清空 unknown 预留」的边界一致但操作上互相牵制。
- 复现依据（离线、无模型请求）：`python3 -m unittest tests.test_text_api_credential` → 11 failures，典型 `AssertionError: 2 != 0 : text-credential-invoke: configuration-invalid`（tests/test_text_api_credential.py:295 等；该套件用旧配置构造 live，被新 PS1 闸门拒）。反向（diesw 配置过闸门后被 Rust 拒）由上述代码链静态证明；未实际启动 CLI 发请求。

## F2（P1）scan-formula live 扫描死锁

- 未迁移：`crates/noetome-cli/src/scan_api.rs:16` `LIVE_ENDPOINT = "https://ai.1343263.xyz/v1/chat/completions"`；`scan_api.rs:93-96` live 必须旧端点 + `model == "deepseek-flash"` + `credential_env == "NOETOME_TANGMAO_API_KEY"`，否则 `SCAN_API_ENDPOINT`（:102-108）。
- 已迁移：`scripts/invoke_scan_api_credential.ps1:370` live 闸门要求 `NOETOME_DIESW_API_KEY` + diesw 端点 + `DeepSeek-Flash`。
- 可达链：helper :404 启动 `noetome knowledge scan-formula …` → `crates/noetome-cli/src/main.rs:169` → `scan_formula.rs:291 SelectedConfig::open` → `scan_api.rs:26 validate`。同 F1 死锁。
- 预算后果同 F1：helper :389-399 先写预留，CLI 配置失败无 JSON → :443-446 不退款 → `usage_unknown`（:455），exit 2（:457）。
- 该路径当前无桌面 UI 入口（workbench.rs 无 scan 调用；仅 CLI/helper 可达），故影响面小于 F1，但 helper 是 B06V 验收链的正式入口，迁移后同样不可用。
- 复现依据：`python3 -m unittest tests.test_scan_api_credential` 在 WSL 下整类 skip（tests/test_scan_api_credential.py:516 仅 os.name=="nt" 注册），静态代码链证明；Windows 下该套件旧 live fixture（:39-40）将被新闸门拒。

## F3（P1，lead 问询）packaging-frozen.json 旧 hash → 桌面冻结审计失败

**确认：会失败，且已复现。定级 P1（阻断 CI 安装器/验证工作流与「检查通过后推送」门禁），不是 P2。**

- `crates/noetome-desktop/packaging-frozen.json:55-58` 仍钉 `scripts/invoke_compile_credential.ps1` 的**迁移前**字节：sha256 `c3d9ba2487ae61fa49cb993bde0f07f2524cc55e2c2ed49084c5e39ad8eff841`、byte_length 12428。已验证 `git show c45c6be:scripts/invoke_compile_credential.ps1` 的 SHA 恰为该值（即冻结清单停留在基线提交，最后修改 c45c6be）。
- 9760b3a 把该文件 :139 的注入变量改为 `NOETOME_DIESW_API_KEY`，现文件 sha256 `7e57ce67a863250d55f86a7a03ffcb0e8df49a9ea3b1daf8b6196340417cadcd`、12426 字节。
- 审计器 `scripts/verify_desktop_package.py:566-587 check_frozen` 对每个冻结成员重算 SHA，不符即 `report.fail("frozen-digest", …)`（:587）；`main` :647 `return 1 if report.failures else 0`。
- 复现（只读）：`python3 scripts/verify_desktop_package.py --json .` → failures=1：`frozen-digest scripts/invoke_compile_credential.ps1 与冻结摘要不符：冻结 c3d9ba24…，实际 7e57ce67…`；非 JSON 模式输出「合计 122 项检查：失败 1、提示 0」，exit 1。其余 15 个冻结成员全部 OK（逐一重算比对）。
- CI 门禁：`.github/workflows/windows-installer.yml:70-73` 与 `.github/workflows/windows-validation.yml:141-146` 都要求该审计 **0 failures 且 0 warnings**，否则 throw。因此钉 9760b3a 的构建在「Validate source and packaging contracts」步骤必红。
- 连带：`python3 -m unittest tests.test_verify_desktop_package` → 6 failures（test_frozen_tree_passes_every_check、test_frozen_drift_after_freeze_is_detected、test_freeze_is_reproducible_and_excludes_itself（12428 != 12426）、test_audit_exit_code_follows_failures（1 != 0）、test_json_output_is_machine_readable、test_missing_dist_is_a_warning_not_a_pass），全部由同一漂移引起。
- 修复路径（合同规定，非本审查执行）：`doc/technical/WINDOWS_INSTALLER_CONTRACT.md:35` 要求打包面变更用 `python3 scripts/verify_desktop_package.py --freeze` 显式重冻结并在验证注记中记录。9760b3a 改了冻结成员却没有重冻结，属迁移遗漏。注意：重冻结必须与 F1/F2 的修复一起评审，避免把死锁状态固化进新基线。

## F4（P2）Windows 凭据/profile 测试与已迁移 helper 矛盾

- `tests/test_text_model_profile.py:130-131`：`status()` 断言 payload endpoint==旧网关、model=="deepseek-flash"；但 `scripts/text_model_profile.ps1:72` 已输出 diesw/DeepSeek-Flash。**本机（WSL+Windows PowerShell 互操作）复现：Ran 10 tests, FAILED (failures=17 含 subTest)**，典型 `AssertionError: 'https://ai-ext.diesw.tech/v1/chat/completions' != 'https://ai.1343263.xyz/v1/chat/completions'`（:130）。
- `tests/test_text_api_credential.py:125-127`：live fixture 仍旧端点/小写模型/TANGMAO env；helper :31 闸门已改 diesw → 复现 11 failures（`text-credential-invoke: configuration-invalid`，exit 2）。该套件还内嵌 fake CLI 读 `NOETOME_TANGMAO_API_KEY`（:45,:51），即使闸门放行也与新注入变量名错位。
- `tests/test_scan_api_credential.py:39-40,:59`：同构旧 fixture；WSL 下整类 skip（:516），Windows 下必红。
- CI `.github/workflows/windows-validation.yml:99` 跑全量 `test_*.py`，上述套件在 Windows runner 上会失败。
- 备注：HEAD（0296708）把 `workbench.rs:1421` 的 local_openai 负例 fixture 回退为 TANGMAO——该断言只验证「local 模式带非空 credential_env 必拒」，变量名无关紧要，回退本身无害；但它说明执行方已意识到测试与迁移错位，却只回退了无关断言，未修复真正矛盾的三套测试。构建钉 9760b3a 时该行是 DIESW（同样通过）。

## F5（P2）verify_scan_formula.py 旧 live 路由断言

- `scripts/verify_scan_formula.py:289` `LIVE_ENDPOINT = 'https://ai.1343263.xyz/v1/chat/completions'`；:314 断言 `(endpoint, model, credential_env) == (LIVE_ENDPOINT,'deepseek-flash','NOETOME_TANGMAO_API_KEY')` 为「only authorized live route」。
- 该验收器的离线 audit 模式（:1036 直接调 CLI，numeric-loopback）不受影响；但其 live 路由定义与迁移后的产品（scan_api.rs 若修复后应为 diesw）矛盾。若按 F2 修复 scan_api.rs 而不更新此文件，验收器会把正确的 diesw 配置判为非法。属迁移清单遗漏，需与 F2 同步修复。

## F6（P3）先于本范围存在的 WSL 互操作测试失败

- `python3 -m unittest tests.test_verify_pdf_source tests.test_verify_windows_installation` → 28 tests，1 failure：`test_native_winps_hash_uses_builtin_modules_despite_inherited_core_path`（tests/test_verify_windows_installation.py:428，`1 != 0`，内嵌 PS 报「无法对 Null 数组进行索引」于 `$info.EnvironmentVariables['PSModulePath']=…`）。
- 归因：该测试由 f491ec7 引入（`git merge-base --is-ancestor f491ec7 c45c6be` 成立，先于审查基线），本范围 diff 未触及该测试或 PSModulePath 逻辑；失败是 WSL→Windows PowerShell 互操作下 ProcessStartInfo.EnvironmentVariables 为 null 的环境问题，**非 diesw 迁移引入**。但 windows-installer.yml:76-77 会跑该套件，真实 Windows runner 上是否通过未验证（本审查不在 Windows 原生执行）。
- `tests/test_verify_pdf_source.py` 单独运行 6 tests OK（含本范围新增的 isolated 缺失 runtime 用例）。

## 通过项（PASS，带证据）

1. **compile 路径三处一致**：`provider.rs:116-119 validate_config` live 必须 diesw 端点+DeepSeek-Flash+NOETOME_DIESW_API_KEY；`workbench.rs:869-884 compile_config` 用同一 ENDPOINT/MODEL 常量（:25-26）与 DIESW env（:877）；`scripts/invoke_compile_credential.ps1:139` 注入 `NOETOME_DIESW_API_KEY`。`cargo test -p noetome-cli --lib production_compile::provider` → 2 passed（local_config_matrix 含 live diesw 正例与 model="other" 负例，provider.rs:520-533）。`cargo test -p noetome-desktop --bin noetome-desktop workbench` → 25 passed（含 :1364 absent_local_provider_config_keeps_live_compile_config_verbatim 断言完整 diesw JSON）。
2. **请求字段与严格 JSON（compile live）**：`provider.rs:280-293` payload = model/messages(system+user)/thinking{type:disabled}/response_format/max_tokens/stream:false，live 追加 enable_thinking:false（:292），reasoning_effort 来自配置（:285-286，桌面固定 "none"，workbench.rs:876）。live response_format 为 `{"type":"json_object"}`（provider.rs:141-147），strict json_schema 仅 local_openai——与迁移前语义一致，未因换供应商放宽。响应侧 `extraction_api_wire/chat.rs:49-70` strict_json（Unique 反序列化拒绝重复键，extraction_api_wire.rs:151-197,:205-207）+ object=="chat.completion" + choices 恰 1 + index==0 + finish_reason 白名单；`extraction_api.rs:693-700` 独立解码的 metadata 与 parsed 逐字段对账（response_id/actual_model/service_tier/usage），不符即 EXTRACT_API_RESPONSE。**响应 model 字段不与配置模型做相等断言**（chat.rs:54 仅类型检查；extraction_api.rs:695 是两次独立解码互核）——这是迁移前既有语义，diesw 返回的 actual_model 将被如实记录而非拒绝；属可接受设计，但意味着上游若静默换模型不会被协议层拦截，列为剩余风险。
3. **凭据路径**：`workbench.rs:777-784 profile_paths_in` → `credentials/diesw-deepseek.dpapi`（新）+ `model-services/tangmao-deepseek.usage.json`（LIVE_LEDGER_NAME :666 刻意保留，注释 :779-780「Keep the ledger and all event identities」）。账本名不变 → 旧预算权威/事件链延续，符合交接「不重置累计预算」。DPAPI 仍 CurrentUser（set_text_api_credential.ps1 对话框服务标签由 text_model_profile.ps1:102 传入 diesw URL/DeepSeek-Flash）。凭据读取仅经 SecureString→BSTR→子进程环境（invoke_compile_credential.ps1:126-139），finally 清零（:124-128 同构 text helper），stdout/stderr 经 Hide-Credential 过滤（invoke_text_api_credential.ps1:113）。本审查未读取任何真实 dpapi 文件。
4. **旧 run 不被重试/恢复切到 diesw**：`store.rs:27,:469` runs 表持久化 config_json+config_sha256；`store.rs:487-506 config()` 经 `pinned()`（:76，SHA 对账）读回；`mod.rs:454-455 run()` 与 `mod.rs:178-179 preflight_run_launch` 都先 `provider::validate_config(&config)`。旧 run 钉的是旧网关配置 → 新二进制下 validate_config 必拒（COMPILE_CONFIG），**不可能借「重试失败片段」把旧 run 切到 diesw**；必须新建 run（交接文档 B19-T03_DIESW_HANDOFF_20261208.md:27 同结论）。`mod.rs:448-452`：带 error 的 run 重开只返回 status，不清停止原因，需显式 retry。
5. **未知预算不释放、不自动重试**：`production_budget.rs:804-811 settled_state`：network_attempts>0 且无 usage → Unknown；`mod.rs:608-620`：Sent/Unknown 且无 receipt → mark_unit_failed(COMPILE_USAGE_UNKNOWN)「保留旧预留；显式重试另建 attempt」，**不 settle、不退款**。仅 Reserved（mark_sent 未提交）且 request-body SHA 对账通过才允许 network_attempts=0 的 not-sent 结算（mod.rs:622-643），SHA 不符即 COMPILE_REQUEST_CHANGED 不释放（:626-630）。`store.rs:1098-1103 begin_attempt`：存在未结算 attempt 即 COMPILE_ATTEMPT_RECOVERY_REQUIRED；:1112-1113 每单元至多 2 次 attempt；`store.rs:1060 retry_failed` 只重置 attempts<2 的 failed 单元。传输层 `extraction_api_transport.rs:42 .retry(reqwest::retry::never())`，401/403 → EXTRACT_API_HTTP_AUTH 单次失败（:99），无同因自动重试。与真实证据文档（B19-T03_REAL_MODEL_EVIDENCE_20261208.md:15，五次 403 后 reserved→sent→settled(unknown)、pending 754068 保留）语义一致。
6. **黑盒环境隔离**：`scripts/check_production_compile.py:189` 同时清除 NOETOME_TANGMAO_API_KEY 与 NOETOME_DIESW_API_KEY（及代理变量），fake 路径不会误触真实凭据。`scripts/check_compile_credential.ps1:80` fake CLI 校验子进程环境名为 DIESW（合成值 synthetic-child-value，非真实密钥）。
7. **NSIS 卸载修复（f283242，范围内非协议项）**：`verify_windows_installation.py:380-396 silent_uninstall_command` 拒绝引号/换行/..\/非规范绝对路径，`_?=` 最后且不加引号；:399-411 finish_owned_nsis_uninstall 仅当目录只剩唯一 uninstaller 且 SHA 与预钉一致才删除。新增 3 个测试（tests/test_verify_windows_installation.py）本机通过。等待循环改为 registrations/shortcuts（:1005-1010），不再把 NSIS 自删除残留误判为失败。

## 剩余风险与未验收声明

1. **真实 diesw 模型未验收**：本审查禁发模型请求；上游凭据分组 403（GROUP_DELETED）是否已恢复未知。compile 路径即使协议一致，真实 DeepSeek-Flash 对 thinking.disabled/enable_thinking:false/reasoning_effort:none/json_object 的遵从性只能凭真实回执逐次观察（provider.rs:289-291 注释同此立场）。不得以本审查或离线测试宣称真实模型/科学质量/安装版闭环通过。
2. **F1/F2 未修复前，钉 9760b3a 的构建只有 compile 路径可用**；「文本与旧资料」tab 的模型整理与 scan-formula helper 均不可用，且每次尝试会在共享账本留下 unknown 预留（F1 预算后果）。建议修复顺序：先补 extraction_api_config.rs/scan_api.rs 的 diesw pin（与 provider.rs 同语义、同大小写），同步三套测试与 verify_scan_formula.py，再 --freeze 重冻结，最后重跑 CI 门禁。
3. **F3 重冻结不得单独先行**：只改 packaging-frozen.json 会把死锁状态固化为新基线；必须与 F1/F2 修复同一评审。
4. 响应 actual_model 不做配置相等断言（既有语义），上游静默换模型不会被协议层拦截；验收时需人工核对回执 model 字段。
5. F6 的 Windows 原生表现未验证（本审查在 WSL 互操作下执行）；windows-installer.yml 全量测试门禁在真实 runner 上的结果未运行。
6. 旧 B16 全树恢复、暂停/退出恢复、同快照导出、Obsidian 双版实读、24h 稳定性均未验收（证据文档 :37-38 同此边界），本审查不改变其状态。

## 复现命令清单（全部离线、无模型请求、无明文密钥）

```bash
cd /home/lyinn/project/Noetome-mainline
git diff --stat c45c6be..9760b3a
python3 scripts/verify_desktop_package.py --json .        # failures=1 frozen-digest (F3)
python3 -m unittest tests.test_verify_desktop_package     # 6 failures (F3)
python3 -m unittest tests.test_text_model_profile         # 17 subTest failures (F4)
python3 -m unittest tests.test_text_api_credential        # 11 failures configuration-invalid (F1/F4)
python3 -m unittest tests.test_scan_api_credential        # WSL 下 skip；Windows 必红 (F2/F4)
python3 -m unittest tests.test_verify_pdf_source          # 6 OK
python3 -m unittest tests.test_verify_windows_installation # 1 failure 先于范围存在 (F6)
cargo test -p noetome-cli --lib production_compile::provider   # 2 passed
cargo test -p noetome-cli --lib extraction_api_config          # 7 passed（旧 pin 自洽，掩盖 F1）
cargo test -p noetome-desktop --bin noetome-desktop workbench  # 25 passed
```

注：`extraction_api_config` 单元测试全绿恰说明 F1 的隐蔽性——测试与未迁移的校验器自洽，只有跨层（PS1 闸门×Rust 校验器×桌面配置写入器）对抗审查才能暴露死锁。

—— protocol-review（独立对抗性审查，只读；唯一写入为本文件）
