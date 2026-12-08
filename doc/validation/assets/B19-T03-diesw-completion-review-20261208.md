# B19-T03 diesw 补全实现 — 独立对抗性审查（task-6）

- 审查者：diesw-review（独立子代理，非实现者）
- 日期：2026-12-08（Asia/Shanghai）
- Timeline：tree=tree-f88050adc04f1e92；tasks=provider-completion；task-6
- 工作树：/home/lyinn/project/Noetome-mainline；分支 codex/b19-t03-local-provider；HEAD c9e7edf
- 方法：只读审查工作树 diff + 自跑有界 focused 测试。未发任何真实模型请求；未读任何明文密钥；未用 OpenViking/记忆工具；除本报告外未写任何仓库文件、未 commit/push。
- 解释器：系统 python3（无 PIL）；另建临时 venv /tmp/diesw-review-venv（CPython 3.12.14 + pillow 13.0.0，uv 安装）以跑 PIL 依赖套件。Rust 用 ~/.local/bin/cargo。

## 结论：NO-GO

发现 1×P0（本 diff 引入的回归，破坏 6 个原通过的 B19-T03 验收测试）、2×P1、若干 P2。diesw chat 三元组迁移本身正确且跨 Rust/Python/PS1/夹具/冻结一致；严格 JSON、local 边界、预算、旧 run 策略版本与冻结哈希均经独立核验保留。但 P0 必须先修复并重验，方可合并/验收。

---

## P0 — verify_scan_formula 新 live pin 误杀历史冻结夹具，prepare_visual_compatibility 6 测试回归

### 现象（我自跑，venv+PIL）
`python -m unittest tests.test_prepare_visual_compatibility` → Ran 21, FAILED (failures=6)：
- test_all_thirteen_actual_frozen_outputs_are_verified_and_copied_without_execution ×4（case=scan-clear / scan-fallback / scan-sign / scan-subscript）
- test_diagnostic_erratum_has_an_explicit_new_freeze_and_keeps_unknown_blocking
- test_runtime_record_anchor_and_source_unknown_remain_independent

全部同一断言：`AssertionError: only authorized live route: value`。

### 调用链（精确行号）
- tests/test_prepare_visual_compatibility.py:98 → :91 `V.prepare(args)`
- scripts/prepare_visual_compatibility.py:854 `verify_case(...)` → :235 `checker.verify_output(inputs["case"], inputs["api_config"], ...)`
- scripts/verify_scan_formula.py:656 `verify_output` 内 `api_config_schema(config)`
- scripts/verify_scan_formula.py:314 `exact((c['endpoint'],c['model'],c['credential_env']), (LIVE_ENDPOINT,'DeepSeek-Flash','NOETOME_DIESW_API_KEY'), 'only authorized live route')`
- scripts/verify_knowledge_coordination.py:72 `assert actual == expected`

### 根因
被校验的 `inputs["api_config"]` 是历史冻结夹具 `fixtures/visual-compatibility{,-corrected-v2}/selected-output/scan-*/source-api-config.json`，其三元组为历史 live 路由：
`transport_mode=live, endpoint=https://ai.1343263.xyz/v1/chat/completions, model=deepseek-flash, credential_env=NOETOME_TANGMAO_API_KEY`。
本 diff 把 scripts/verify_scan_formula.py:289 `LIVE_ENDPOINT` 与 :314 期望三元组改为 diesw，但 `verify_output` 仍对历史冻结证据套用“当前授权 live 路由”检查，于是历史夹具被误判为非法。

### 非破坏性证明（确属本 diff 引入，非既有）
- 内存加载当前模块与 `git show HEAD:scripts/verify_scan_formula.py` 编译的 HEAD 模块，对同一历史夹具三元组调用 `api_config_schema`：
  - 当前：REJECT → `only authorized live route: value`
  - HEAD：ACCEPT（夹具在 HEAD 合法）
  - HEAD LIVE_ENDPOINT=ai.1343263.xyz…；当前=ai-ext.diesw.tech…
- `git diff --name-only` 确认 tests/test_prepare_visual_compatibility.py、scripts/prepare_visual_compatibility.py、scripts/verify_knowledge_coordination.py、fixtures/visual-compatibility* 均相对 HEAD 未改。
- 故唯一变化输入是 verify_scan_formula.py:314 的期望三元组 → 6 失败由本 diff 引入。
- 实现者 task-5 focused 集（verify_scan 47）用的是自带合成夹具，未覆盖 visual-compatibility 冻结包，因此漏报。这正是任务要求排查的“遗漏旧 pin 影响 B19-T03 验收面”。

### 影响
visual-compatibility 冻结包是 B19-T03 同源安装版章节闭环/阅读验收的一部分。4 个 scan 案例的冻结输出无法再被 prepare/verify，6 个验收测试红。属验收门禁阻断。

### 修复指引（给实现者；我未改任何文件）
审计器须区分“历史冻结证据”与“新授权 live 配置”：
- 对冻结 visual-compatibility 包（由其自身 frozen-sha256 锚定）按历史记录三元组校验，或按包冻结锚定允许历史路由；
- 对新 live 配置（尤其 fixtures/scan-formula/api-profiles/authorized-stop.json）仍强制 diesw 三元组。
⚠️ 不得把 api_config_schema 全局放宽为同时接受新旧三元组——那会弱化 authorized-stop 的新 live 路由检查、并与 Rust scan_api.rs:93-96 的 diesw-only pin 失去 parity，等于用一个 P0 安全弱化换另一个 P0。修复须上下文感知、限定历史冻结证据。
修复后重验：tests.test_prepare_visual_compatibility 全 21 绿 + tests.test_verify_scan_formula 47 绿 + scan_formula Rust 16 绿。

---

## 已独立核验正确的迁移项（GO 部分）

### 1. diesw chat 三元组一致（endpoint/model/credential_env）
- crates/noetome-cli/src/extraction_api_config.rs:274 `SELECTED_CHAT_ENDPOINT="https://ai-ext.diesw.tech/v1/chat/completions"`；:385-391 chat live 仅允许该精确端点或数字环回；:402-408 chat 端点要求 `model=="DeepSeek-Flash"`（精确大小写）。
- crates/noetome-cli/src/scan_api.rs:16 `LIVE_ENDPOINT`=diesw chat；:93-96 live 要求 endpoint==LIVE_ENDPOINT && model=="DeepSeek-Flash" && credential_env=="NOETOME_DIESW_API_KEY"。
- crates/noetome-cli/src/production_compile/provider.rs:116-119 live 三元组 diesw（9760b3a 已提交，不在工作 diff）。
- crates/noetome-desktop/src/workbench.rs:25-26 ENDPOINT=diesw / MODEL=DeepSeek-Flash；:230 compile 配置 credential_env=NOETOME_DIESW_API_KEY；:877 同（已提交）。
- scripts/verify_scan_formula.py:289,314 diesw 三元组；scripts/text_model_profile.ps1:102 ServiceUrl=https://ai-ext.diesw.tech/ Model=DeepSeek-Flash（9760b3a）；scripts/invoke_compile_credential.ps1:139 NOETOME_DIESW_API_KEY（9760b3a）。
- 夹具 fixtures/scan-formula/api-profiles/authorized-stop.json 三元组已更新；Rust 测试 tests/extraction_api.rs:479-482、tests/scan_formula.rs:22（env_remove NOETOME_DIESW_API_KEY）；Python tests/test_scan_api_credential.py、test_text_api_credential.py、test_text_model_profile.py、test_verify_scan_formula.py 一致更新。

### 2. legacy responses 未被错误放行
- extraction_api_config.rs:273 `SELECTED_GATEWAY_ENDPOINT` 仍为 `https://ai.1343263.xyz/v1/responses`；:404-405 该端点 model pin 仍小写 `deepseek-flash`。
- 单元测试 selected_gateway_accepts_only_exact_live_endpoint_and_selected_model（:50-91）：legacy responses 仅接受精确端点+deepseek-flash，拒绝 :443/http/尾斜杠/query/fragment/userinfo/大小写/后缀域/chat 路径变体，并拒绝错误 model 含 `DeepSeek-Flash`（:80，大小写边界保留）。
- valid_endpoint（:318-322）live responses 仅允许 api.openai.com/v1/responses 或 legacy 网关；chat 分支（:385-388）仅 diesw chat 或数字环回。
- 新增负例：diesw chat 端点配 openai_responses provider → 拒绝（:45-47）；legacy chat 端点 ai.1343263.xyz/v1/chat/completions 加入拒绝列表（:34）；小写 deepseek-flash 加入 chat 错误 model 列表（:40）。
- 集成测试 tests/extraction_api.rs ordinary_selected_gateway_rejects_other_authorities_models_and_paths（:440-455）仍钉 legacy responses 变体 → 通过。

### 3. 严格 JSON 与 local 测试边界未弱化
- crates/noetome-cli/src/extraction_api_schema.rs 相对 HEAD 无 diff（git diff 空）。TangmaoChat body：thinking disabled、response_format json_object、revision minimum=1 正修订保留；OpenAiStrict strict:true 保留（:28-70）。
- ApiConfig `#[serde(deny_unknown_fields)]`（extraction_api_config.rs:258）保留。
- local_http_test：数字环回（chat :387-388；responses valid_endpoint :323-344）、model `noetome-test-` 前缀（:412-414）、credential() `noetome-test-` 前缀（:514-515）。scan_api local 分支：numeric_loopback + noetome-test- model + NOETOME_TEST_SCAN_CREDENTIAL（:98-100）。
- production_compile/provider.rs:103-115 test 分支：数字 IPv4 环回 http、/v1/chat/completions、无 query/fragment/userinfo、NOETOME_TEST_ 前缀（已提交，未改）。
- 预算上限未改：validate :373-381（max_units 64 / input 65536 / response 1048576 / output 16..8192 / timeout 60000 / max_requests≤1）；scan_api :74-85（max_requests>1 拒、input≤12MiB、response≤1MiB、output 16..8192、timeout≤60000）。单元测试 sixty_four_units… 通过。

### 4. 旧 run 配置与 unknown 预算未修改
- 策略版本串不变（测试 revision_fix_updates_only_selected_chat_strategy_version 通过）：tangmao-deepseek-chat-positive-revision-v6 / tangmao-deepseek-responses-inline-json-schema-v2 / openai-responses-strict-json-schema-v1（extraction_api_config.rs:283-289）。request_strategy()（:293-301）chat→TangmaoChat、legacy live 网关→TangmaoDeepseek、其余→OpenAiStrict。
- workbench.rs:666 `LIVE_LEDGER_NAME="tangmao-deepseek.usage.json"` 有意保留（旧账本可比性）——正确，非发现。
- tests/test_verify_scan_formula.py diff 仅合成夹具三元组 3 行；合成预算数（approved_total_tokens=10000000、accounted_tokens=30097、remaining=9969903、model_attempts 5→6）未改（diff 中无数字变更）。
- verify_scan_formula.py:48 `FROZEN_SHA=99789373…`（原作者冻结）未改；frozen-sha256.json `original_author_freeze_sha256` 仍 99789373…；current_account_balance=false、credential_material=false 保留；confidence/model_tokenizer/price unknown 语义保留（:361,:452）。
- authorized-stop.json limits/budget/capabilities 与 HEAD 完全一致（max_requests=0、max_total_tokens=1、12288/262144/8192/60000），仅三元组变；byte_length 586→587 自洽。

### 5. 冻结条目真实匹配（sha256sum 实测）
- scripts/invoke_compile_credential.ps1 = `7e57ce67a863250d55f86a7a03ffcb0e8df49a9ea3b1daf8b6196340417cadcd` / 12426 B → 匹配 packaging-frozen.json:55-57 条目。（ps1 变更在 9760b3a：env 名 TANGMAO→DIESW，短 2 B，12428→12426 自洽。）
- fixtures/scan-formula/api-profiles/authorized-stop.json = `316e180d973eba1c4f7426791f2937607fce91ce1cd4d084d781cfe4e58ce72f` / 587 B → 匹配 frozen-sha256.json files 条目。
- fixtures/scan-formula/api-profiles/frozen-sha256.json = `0937c221d35a0922fc73241babee846f84221072f5abd70f9a4644682c6343e4` → 匹配 verify_scan_formula.py:49 `API_PROFILE_FREEZE_SHA`。
- 独立审计 `python3 scripts/verify_desktop_package.py` → 合计 122 项检查：失败 0、提示 0。

---

## P1

### P1-a text-api credential live 路径无任何平台通过验证（覆盖缺口）
- 我自跑 tests/test_text_api_credential.py（系统 python3）→ 11 失败，全部 `text-credential-invoke: launch-failed`（exit 2/3）。
- 根因定位：scripts/invoke_text_api_credential.ps1:63-71 用 Diagnostics.ProcessStartInfo（RedirectStandardOutput/Error + EnvironmentVariables[env]=plaintext）后 $process.Start()；WSL interop 下带重定向 stdio+env 注入启动 Windows 子进程失败（即 lead 所述既有 EnvironmentVariables null 互操作）。
- 该脚本相对 HEAD 未改（git diff name-only 计数 0；上次触及为 9760b3a 仅改 env 名）→ launch-failed 属既有 WSL 限制，非本 diff 引入。
- 但后果：diesw 迁移所触及的 text-api credential invoke 路径（NOETOME_DIESW_API_KEY）在 WSL 无法验证，Windows 原生实现者亦未验。本次审查未在 Windows 原生复跑（有界范围；且 P0 已致 NO-GO）。建议在选定构建 runtime（D:/NoetomeBuilds/…）上 Windows 原生复跑该套件以闭合缺口。该套件用合成 DPAPI（PUBLIC_SECRET）+ 本地 fake 子进程，无真实模型请求/无真实密钥，原生复跑安全。

### P1-b test_text_api_native_cli.py 环境 scrub 列表残留旧 pin
- tests/test_text_api_native_cli.py:206 capture() 仍 scrub `NOETOME_TANGMAO_API_KEY`，未改 `NOETOME_DIESW_API_KEY`；姊妹 tests/test_text_api_credential.py:192 已更新。
- 该测试在 Windows 原生跑真实 CLI+DPAPI+本地 fake HTTP（local_http_test 配置，credential_env=NOETOME_TEST_TEXT_CREDENTIAL）。若用户环境存在真实 NOETOME_DIESW_API_KEY，旧 scrub 不会剔除它 → 真实 key 被继承进测试子进程 env；测试只断言 PUBLIC_SECRET 不在输出，不会捕获真实 key 回显。属所修 live 路径测试隔离的防御缺口。WSL 当前因 BINARY=target/debug/noetome.exe 不存在而 skip，故未暴露；Windows 原生验收前须修。

---

## P2（卫生/惰性残留，不阻断，但属 lead 要求排查的“遗漏旧 pin”）

- tests/test_chapter_scope.py:28 scrub 列表仍 `NOETOME_TANGMAO_API_KEY`（+NOETOME_API_KEY、NOETOME_OCR_PROFILE）。该夹具用合成 compile 配置（credential_env=NOETOME_TEST_CHAPTER_SCOPE_KEY），不读 diesw key，功能无影响；建议补 NOETOME_DIESW_API_KEY 以一致。
- crates/noetome-desktop/src/workbench.rs:1421 负例夹具 local_openai 配置仍带 `credential_env:"NOETOME_TANGMAO_API_KEY"`。LocalProvider 为 deny_unknown_fields（:657）且仅 3 字段（:658-662），credential_env 属未知字段 → 拒绝原因是未知字段而非 env 名；测试通过（local_provider_config_produces_local_openai_compile_fields ok）。旧名惰性，建议更新为 NOETOME_DIESW_API_KEY 保持一致。:874 注释提及 deepseek-flash 为历史 thinking 预算说明，惰性。
- crates/noetome-cli/src/extraction_api_schema.rs:144,156,313,356 与 extraction_api_wire.rs:430,443 单元/历史测试用 model 串 `deepseek-flash`。schema 测试直接把 model 作参数传 request_body（不过 validate()），wire :443 读历史冻结响应 B04-T02-live-first-response.bin（实际 model 即 deepseek-flash，正确历史证据）。不弱化 live pin（validate 仍要求 DeepSeek-Flash）；但 chat 策略正例宜用新 model 名以反映真实 live 请求。属测试真实性，非边界弱化。
- crates/noetome-cli/src/diagnostics_model.rs:744 declaration_text() 样例 `{"key":"model","value":"deepseek-flash"}` 为诊断导出合成样例数据，非 live 配置，惰性。
- scripts/validate_extraction_chat.py:227,229 用 model=deepseek-flash 作负例（local-model-mismatch 期望 exit 2；official-endpoint 期望拒绝）——迁移后小写名恰为“错误 model”，负例仍成立。该脚本仅数字环回、无 live 正例；本次未跑（不在 focused 集），diesw chat 正例由 Rust 单元/集成覆盖。
- 范围观察（流程，非代码）：工作树含 7 个超出 12 文件 diesw 范围的改动——dev-log/{DONE,STATUS,TODO}.md、dev-log/tasks.json、doc/execution/B19-T03_HANDOFF_20261201.md、sidecars/corpus_pdf/worker.py（+356）、tests/test_corpus_pdf.py（+286）。worker.py diff 无 diesw/endpoint/credential/model 内容（grep 空），属独立 corpus-PDF 工作流。按 AGENTS.md 小步提交，勿把这些混入 diesw 补全 commit。另有 5 个未跟踪 doc（continuation/WSL/3 验证资产）+ 本报告。

---

## 我自跑的有界 focused 测试清单（独立验收，非引用实现者）

Rust（cargo，工作树）：
- `cargo test -p noetome-cli --test extraction_api` → 7 passed / 0 failed
- `cargo test -p noetome-cli --test scan_formula` → 16 passed / 0 failed
- `cargo test -p noetome-cli --lib extraction_api_config` → 7 passed（992 filtered）
- `cargo test -p noetome-cli --lib production_compile::provider` → 2 passed（local_config_matrix、local_payload_uses_strict_json_schema）
- `cargo test -p noetome-desktop --bin noetome-desktop local_provider` → 2 passed

Python 系统 python3（无 PIL）：
- tests.test_text_model_profile → 10 OK
- tests.test_verify_process_flow → 34 OK（1 skip）
- tests.test_scan_api_credential → skip（Windows DPAPI/文件共享在 WSL 不可用，ScanCredentialsUnavailable @unittest.skip，设计如此）
- tests.test_text_api_credential → 11 FAIL（launch-failed，见 P1-a）

Python venv 3.12.14 + pillow 13.0.0：
- tests.test_verify_scan_formula → 47 OK
- tests.test_prepare_visual_compatibility → 21 ran / 6 FAIL（P0）
- tests.test_verify_process_flow → 34 OK（1 skip）
- tests.test_verify_image → 20 OK（1 skip）
- tests.test_prepare_scan_obsidian → 19 OK（1 skip）
- tests.test_verify_formula → 19 OK（1 skip）
- tests.test_visual_capability_registry → 8 OK
- tests.test_capture_scan_budget_originals → 11 OK（需 PYTHONPATH=scripts:tests:. 或 discover -s tests；裸 -m 因 from test_verify_scan_formula 导入而 ModuleNotFound，属既有导入约定，非本 diff）

独立审计：`python3 scripts/verify_desktop_package.py` → 122 检查 / 0 失败 / 0 提示。

安全边界确认：WSL 环境无任何 NOETOME_* key（env 名 grep 空）；所有测试用数字环回 fake 或零预算停止；未发真实模型请求；未读明文密钥；未用记忆工具；除本报告外未写仓库文件。

## 未覆盖 / 边界
- Windows 原生 text_api_credential / native_cli 未复跑（P1-a/b 缺口；建议构建 runtime 上闭合）。
- scripts/validate_extraction_chat.py 未跑（不在 focused 集；仅环回负例）。
- sidecars/corpus_pdf/worker.py、tests/test_corpus_pdf.py 属独立工作流，未审（超 diesw 范围）。
- 未做真实 PDF/真实模型抽取/科学正确率验收（任务禁止真实请求；样例/fake 不证明这些）。

## 修复后重验清单（GO 前置）
1. 修 P0：verify_scan_formula 审计器上下文感知区分历史冻结证据 vs 新 live 配置（不得全局放宽 api_config_schema）。
2. 重跑：tests.test_prepare_visual_compatibility 21 全绿 + tests.test_verify_scan_formula 47 绿 + Rust scan_formula 16 绿 + extraction_api 7 绿 + extraction_api_config 7 绿。
3. 修 P1-b：test_text_api_native_cli.py:206 scrub 改 NOETOME_DIESW_API_KEY；Windows 原生复跑 text_api_credential（P1-a）与 native_cli。
4. P2 卫生项酌情同批修；提交时拆分 diesw 12 文件与 corpus-PDF/dev-log 改动。
5. 重跑 verify_desktop_package.py 122/0 与冻结哈希核对。

—— diesw-review（独立审查，NO-GO；P0 必须先修）