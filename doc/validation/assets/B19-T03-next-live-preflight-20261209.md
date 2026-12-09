# B19-T03 下一轮真实 v6 验收只读预检（2026-12-09）

- Timeline：`tree-f88050adc04f1e92` / `live-preflight`；共享任务：`task-23`。
- 任务指定权威树：`/home/lyinn/project/Noetome-mainline`；指定基线：`5017b7170bcea27d54c2f56ef7bc6e746c631396`。
- 本轮开始时该树为干净 `5017b71`；续接时 HEAD 已为 `71154b94cc407cdd7337577114bd52bad0789930`，另有他方的未跟踪 `crates/noetome-cli/tests/fixtures/`。本报告不认领这些并发变化，未编辑或清理它们。
- 本文件是本轮唯一仓库写入。未启动任何应用，未发真实模型/网络请求，未构建、安装、卸载、导出，未写旧 run、项目或 Vault；未 commit/push，未调用 OpenViking/记忆工具。

## 1. 结论和准入

**当前不能照抄旧 `pdf-917332b-live.json` 运行。它固定旧的 34–56 页、旧程序和 v3 运行条件；现有 Windows UI 驱动也仍把 23 页写死。下一轮必须先完成 v6 配置/策略实现及独立审查，再让五页范围和策略进入持久 run 配置；然后冻结同源安装器、源码、安装回执及全部 pin，先 `-ValidateOnly`，再做全新 live run。**

本报告只给下一轮精确入口与门禁，不证明真实模型、科学质量、暂停恢复、导出、Obsidian 或安装生命周期通过。B19-T03 仍为 `in_progress`（`dev-log/tasks.json:5717-5720`）。

### 运行前硬性停止门

1. 审查后固定源码完整 commit `<NEW_SOURCE_COMMIT>`；安装包 source commit、`payload-manifest.source_commit`、安装回执和 UI `source_commit` 全一致。基线后的文档提交不是实现审查或新安装 pin 的替代品。
2. 当前桌面 `compile_config` 仍是 `request_strategy_version: None`、`request_timeout_ms: 60000`、`max_output_tokens: 8192`（`crates/noetome-desktop/src/workbench.rs:847-883`）；因此当前安装版不会仅因 manifest 写 `strategy=6` 就变成 v6。下一轮必须实际读取新建 run 的 `config_json`，断言 `request_strategy_version=6`，并记录审查确定的 timeout/output/reasoning 值。旧交接只允许超过 60 秒须真实证据，不预填一个未证实数值。
3. 现有驱动 `D:/Noetome/.artifacts/b19-t03/ui/native-ui-acceptance.cjs:1534-1539,2098-2102,3429` 固定 offset 33/limit 25、34–56/23 页。先以独立写范围修复为 manifest 驱动的 34–38/5 页，保留同 PDF 1227 页与 SHA 检查，并经离线 RED/GREEN 和独立审查；不能通过 UI 手选五页来让报告声称五页验收。
4. 旧真实 run `1281b9e5-5981-4fd4-877e-fa69681e59ed`、项目 `8844840f-0e69-4be3-9eaa-e4f65adf4a11`、source `5b5d5b38-0081-4dfc-bc75-7e3d841d1fda` 是 v3、failed、0 confirmed/5 failed（`doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md:20-22`）。只读保留；不得恢复、重试、导出、Obsidian 化或释放其预算预留。
5. Berg PDF 保持 SHA256 `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b`、1227 物理页；五页 source/region/正文 SHA 以实际新 run 保存结果为准。任何 PDF adapter/原文改变必须重新固定，不复用旧页 SHA。
6. live 只用已审查的 diesw `https://ai-ext.diesw.tech/v1/chat/completions`、`DeepSeek-Flash`、系统 DPAPI `NOETOME_DIESW_API_KEY` 和生产预算账本；不启用 local relay、测试上游或 fake provider，不清空/重置 DPAPI 或账本。当前助手执行模型 `diesw/Kimi-K3.1-Pro` 与产品真实 run 的模型配置是两件事，不混写。

## 2. 新固定 pin 与隔离路径

### 必须替换的身份字段

| 身份 | 下一轮要求 | 禁止复用为通过证据 |
| --- | --- | --- |
| `InstallRoot` / `DesktopExe` | `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-<NEW_SOURCE_COMMIT>` 及其中 `noetome-desktop.exe` | `917332b` / `9760b3a` 安装目录 |
| `source_commit` | 审查后的 `<NEW_SOURCE_COMMIT>` | `5017b71`、未审查工作树、旧构建 commit |
| `SourceManifest` / pin | 新冻结源码清单及其实际 bytes/SHA | 旧 source manifest |
| `InstallationReceipt` / pin | 新同源隔离安装回执及其实际 bytes/SHA | 旧安装回执 |
| `desktop_pin` / `cli_pin` | 新安装内二进制的实际 bytes/SHA | `pdf-917332b-live.json:11-24` 的 desktop/CLI pin |
| `uninstaller_pin` / `payload_manifest_pin` / `runtime_receipt_pin` / `prestate_pin` | 新安装及本轮 prestate 的实际 bytes/SHA | 旧清单任何值 |
| `InstallerPath` / `InstallerSha256` | 同源 NSIS 包及实测 SHA | 旧 setup 包 |
| `ManifestPath` | `D:/Noetome/.artifacts/b19-t03/ui/manifests/v6-<NEW_SOURCE_COMMIT>-34-38.json` | `pdf-917332b-live.json` 及其他旧 manifest |
| `ProjectParent/ProjectName` | 不存在的新父目录下 `B19-T03-v6-34-38-<RUN_STAMP>` | 旧 v3 项目、生产 Vault |
| `EvidenceRoot` | `D:/Noetome/.artifacts/b19-t03/ui/evidence/v6-34-38-<RUN_STAMP>` | `pdf-917332b-live-0045` |
| `ExportParent/ExportName` | 新私有测试根下不存在的 `vault-v6-34-38-<RUN_STAMP>` | 任何既有导出或 Vault |
| `run_id` / `source_id` | 从 UI 新 run 回读，写入 manifest、step 和最终回执 | 上述旧 v3 身份 |

`ManifestPath` 必须在 UI 根内；安装根不能是盘符根，安装文件不得是 reparse point（`D:/Noetome/.artifacts/b19-t03/ui/build-manifest.ps1:72-120`）。项目、证据、导出均要求全新隔离，禁止 no-replace 输出覆盖。

`SourceManifest` 决定 local/live，而不是传 `LocalDataRoot` 就自动启用 relay（`build-manifest.ps1:150-156,192-226,299-310`）。live 模板必须明确 `expected_transport_mode=live`、上述真实 endpoint/model/凭据 env；`LocalDataRoot` 留空，保持生产预算权威。`NativeRelay` 和 `LifecycleOnly` 不得用于本次真实闭环。

### manifest 应显式固定的运行参数

沿用模板 `D:/Noetome/.artifacts/b19-t03/ui/build-manifest.ps1:26-34,278-295` 的字段，但将范围正确贯穿驱动：

| 字段 | 精确值/要求 |
| --- | --- |
| `mode` / `expected_mode` | `installed_native` |
| `installed_native_ready` / `allow_live_compile` | `true` / `true` |
| `range_text` | `34-38` |
| `range_start` / `range_end` / `page_count` | `34` / `38` / `5`，并核对 run 的持久配置与 corpus page identity |
| `request_strategy_version` | `6`；仅把 UI 选择当输入不足够，须回读 run `config_json` |
| `expected_model` / `expected_endpoint` | `DeepSeek-Flash` / `https://ai-ext.diesw.tech/v1/chat/completions` |
| `expected_transport_mode` / `expected_credential_env` | `live` / `NOETOME_DIESW_API_KEY` |
| `min_pause_confirmed_units` | `2`（不能降低；`native-ui-acceptance.cjs:953-956`） |
| `max_pause_drain_ms` | `180000`（入口已有 `-MaxPauseDrainMs`，不是网络超时） |
| `first_unit_wait_ms` | `1800000` |
| `max_prepare_ms` / `max_compile_ms` / `max_resume_ms` | `3600000` / `43200000` / `43200000` |
| `max_query_ms` / `max_export_ms` / `bounded_stop_timeout_ms` | `120000` / `1800000` / `15000` |
| `readback_python` / pin | 选定已安装 Python 的绝对路径及实际 bytes/SHA；不得假定仓库固定路径 |
| `expected_scientific_quality` | 保持 `not_run`，除非另有独立真实科学评测 |

这些是驱动时间边界，不等于 v6 请求超时。`request_timeout_ms`、`max_output_tokens`、`reasoning_effort` 必须由新源码/审查固定并回读实际 run；禁止为了拿到 confirmed 临时把配置写成未审查值。

## 3. 精确执行入口（模板，不在本轮执行）

先复制并审查五页版驱动与 manifest，所有 `<...>` 必须在真实执行前替换；`<RUN_STAMP>` 每次全新且所有路径一致。

```powershell
$pin = '<NEW_SOURCE_COMMIT>'
$stamp = '<RUN_STAMP>'
$install = "C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-$pin"
$evidence = "D:/Noetome/.artifacts/b19-t03/ui/evidence/v6-34-38-$stamp"
$project = "D:/Noetome/.artifacts/b19-t03/ui/projects/v6-34-38-$stamp"
$export = "D:/Noetome/.artifacts/b19-t03/exports/v6-34-38-$stamp"
$ui = 'D:/Noetome/.artifacts/b19-t03/ui'
$invoke = "$ui/invoke-acceptance.ps1"
$common = @{
  DesktopExe = "$install/noetome-desktop.exe"
  InstallRoot = $install
  PlaywrightModule = '<ABSOLUTE_EXISTING_PLAYWRIGHT_MODULE>/index.js'
  SourceManifest = '<ABSOLUTE_NEW_SOURCE_MANIFEST>'
  InstallationReceipt = '<ABSOLUTE_NEW_INSTALLATION_RECEIPT>'
  SourceCommit = $pin
  ManifestPath = "$ui/manifests/v6-$pin-34-38.json"
  EvidenceRoot = $evidence
  ProjectParent = $project
  ProjectName = "B19-T03-v6-34-38-$stamp"
  ExportParent = $export
  ExportName = "vault-v6-34-38-$stamp"
  ExpectedAppVersion = '<ACTUAL_PRODUCT_VERSION>'
  ExpectedCliVersion = '<ACTUAL_CLI_VERSION>'
  ExpectedFileVersion = '<ACTUAL_DESKTOP_FILE_VERSION>'
  ExpectedTarget = 'x86_64-pc-windows-msvc'
  ExpectedModel = 'DeepSeek-Flash'
  ExpectedEndpoint = 'https://ai-ext.diesw.tech/v1/chat/completions'
  ReadbackPython = '<ABSOLUTE_SELECTED_PYTHON>/python.exe'
  MaxPauseDrainMs = 180000
}
& $invoke @common -ValidateOnly
# 审核 validation.json 的 pin/range/strategy/live/隔离路径后才进入下一步。
& $invoke @common
```

`invoke-acceptance.ps1:1-24,53-56,75-98` 接受并转发这些参数、构建 manifest 后调用 `native-ui-acceptance.cjs`；`-ValidateOnly` 只跑安装/程序/PDF/凭据只读预检（`native-ui-acceptance.cjs:3381-3389`）。`-LifecycleOnly` 要求 local relay（3391-3398），对 live 是错误入口。`build-manifest.ps1` 目前没有 RangeText、MinPauseConfirmedUnits、策略/超时参数的完整转发接口，这也是先修模板、不可宣称现成命令可直接执行的原因。

UI 创建后必须记录 `run_id`、实际 source、34–38 五页身份、range、config hash 和 v6。若没有显式持久化 v6，立即停止，不用 synthetic 25/25 或旧整章结果代替。

## 4. 两个 confirmed 的暂停、退出、重开与恢复

1. 启动后等待同一新 run `units_confirmed >= 2 && attempts > 0`；如果提前 completed/failed/budget stopped 即失败，不能点暂停（`native-ui-acceptance.cjs:2306-2316`）。
2. 点击前保存 `compile/start-click.json`、`compile/first-progress.json`、attempt 列表、run budget 和截图；confirmed 必须大于等于 2，不接受 HTTP 200、response、pending 或 synthetic unit 替代。
3. 暂停 drain 要三次不变的事件 head、attempt key set、status；驱动等待 quiescence 和稳定 pending projection（2368,2480）。暂停点之后的合法 inflight 可 drain，但不得强制清零 sent/unknown reservation。
4. 保存 `pause-click.json`、`pause-drain.ndjson`、`pause-drain.json`、`prefix-before-pause.json`，检查 attempt 边界与 confirmed 前缀保留。
5. `stop-before-reopen` 需根进程和子进程退出证明；`reopen-resume` 打开**同一**项目/同一 run，再点击恢复，不能以新 run 覆盖失败。保存 `steps/04-stop-before-reopen.json`、`steps/05-reopen-resume.json`、编译状态、截图和前后 budget。
6. 恢复后按实际终态验收，不以开新 run、retry_failed、删除 attempt、清空未知预留来通过。驱动保存 `final-status.json`、`final-run.json`、`final-attempts.json`、`terminal-artifacts.json`，并检查终态后 compile/corpus DB 不变（3030-3077）。

## 5. 七类查询与同快照导出

### 七类（status + 六类实体）

通过安装的同一 CLI 以 `NOETOME_RUN_ID` 绑定新 run，不能用其他 caller/run 代替（`native-ui-acceptance.cjs:1620-1694`）：

1. `compile_status --project <PROJECT_PATH>`；
2. `compile_query concepts --project <PROJECT_PATH> --offset 0 --limit 50`；
3. `compile_query atoms --project <PROJECT_PATH> --offset 0 --limit 50`；
4. `compile_query evidence --project <PROJECT_PATH> --offset 0 --limit 50`；
5. `compile_query issues --project <PROJECT_PATH> --offset 0 --limit 50`；
6. `compile_query pages --project <PROJECT_PATH> --offset 0 --limit 50`；
7. `compile_query units --project <PROJECT_PATH> --offset 0 --limit 50`。

暂停前缀保留三类 ID；终态后必须六类都查，并验证分页无缺失/重复、exit code=0（2762-2771,2826-2857）。证据保存到 `<EvidenceRoot>/query/pre-pause|pre-stop|post-reopen|final/{status,concepts,atoms,evidence,issues,pages,units}.json` 与 `counts.ndjson`。五页 run 的空 entities 不能包装成知识成功。

### 同一次 SQLite 快照

仅在同一 run 终态、桌面关闭后导出到新的私有测试 Vault 父目录。产品 `export(project, run_id, output)` 用 `Store::read_snapshot`（`crates/noetome-cli/src/production_compile/export.rs:727-744`），不接受审计器自行拼一个 SQLite/其他 run。

- 入口：`<INSTALL_ROOT>/noetome.exe compile_export --project <PROJECT_PATH> --output <NEW_EXPORT_ROOT>/vault-v6-34-38-<RUN_STAMP>`，继承该 run 的 `NOETOME_RUN_ID`。
- 校验 `compile-export.manifest.json` complete、`compile-export.incomplete.json` 不存在；manifest 文件集合等于实际集合，每个 bytes/SHA 一致。
- `export/manifest-check.json`、`compile-snapshot.json`、`corpus-snapshot.json`、`readback.json`、`sqlite-verify.json` 必须由独立 readback 重建 IR、映射、atoms→concepts、atoms→evidence、页/region/quote，不复制 manifest 自证（`native-ui-acceptance.cjs:3030-3053`）。
- 保存 `steps/09-compile-export.json`、导出 final-result 和最终安装指纹；确认目标不存在→no-replace 成功，目标存在或映射/链接/SHA 任一不符即失败。
- `export/compile-snapshot.json` 与导出 IR 一致是本轮要求；不能把 B19-T02 的 125 单元或旧 Obsidian Vault 当作本轮五页输出。

## 6. 预算与 unknown 保护

- live 生产账本：`C:/Users/Lyinn/AppData/Local/Noetome/model-services/tangmao-deepseek.usage.json` 及其 `.production.sqlite`；保留旧累计值与事件 identity，不迁移/清零。驱动只读绑定它们在 `native-ui-acceptance.cjs:332-337`。
- 在 preflight、first progress、pause boundary/drain、exit、reopen/resume、terminal、final/cleanup 各保存 ledger head、event-chain、product/ledger 投影与 `assertBudgetMatches`。除当前新 run 的有界事件外，head 必须不变；历史 unknown 不得消失。
- `pending_reserved_tokens` 必须是有效非负整数且被解释；`assertBudgetRunState` 不把未知/缺失字段当 0（`native-ui-acceptance.cjs:609-619`）。
- Sent/Unknown 无 receipt 保持预留，显式 retry 才另建 attempt；只有 Reserved 且 `network_attempts=0`、request SHA 对账通过才能 not-sent 结算。机制审查见 `doc/validation/assets/B19-T03-diesw-protocol-review-20261208.md:91-94`。
- 401/403/协议不兼容、EXTRACT_TIMEOUT、空响应、COMPILE_EVIDENCE、预算/事件链不符、run/source/config hash 改变都停止同因重试。记录 HTTP 状态、receipt、request_id、page、预算和 attempt，不打印凭据。34/35 的无响应 timeout 与 36–38 的 HTTP200 quote 失败不得混归因。
- 不因暂停/退出/恢复而释放未知，不自动同因重试。五页耗尽单元重试次数、未达 2 confirmed 或发生 `COMPILE_UNIT_FAILURES` 时，保留失败 run 和只读七类查询，不进入导出/Obsidian。

## 7. Obsidian 双版本证据

只读取本轮合法 complete 导出的字节副本，不直接打开项目或旧 Vault。必须固定 export manifest SHA 和 Vault 全树副本清单，分别生成新的 profile、vault copy、results 根，不覆盖旧结果。

- 本机最低版入口：`D:/Noetome/.artifacts/b19-t03/obsidian/app-1.6.7/Obsidian.exe`。
- 实际稳定版入口：`D:/Noetome/.artifacts/b19-t03/obsidian/app-1.15.1/Obsidian.exe`；执行前读取 exe 版本、bytes/SHA 和 installer/官方 release 元数据，未核实当前稳定性时不得称当前稳定版。
- 现有 `run-t03.mjs:2-8` 只接收版本标签并把 `NOETOME_VAULT_SOURCE` 写死到旧 B19-T02 Vault，**不可原样用于本轮**。使用审查后的参数化 `run-acceptance.mjs`（其 argv 在 `:8`），分别传新 exe、版本、profile、vault、results、playwright、official metadata、installer、format-scan。

每版保存 `result.json`、logs（console、page-errors、request-failures、metadata-cache、DOM、text-scan）、索引/笔记截图、版本与全树 SHA；所有相对链接/anchors 能 resolve 且实际打开，启用语法真实渲染。`doc/standards/TESTING.md:181-185` 明确字符串/AST/HTML 或截图本身不替代真实渲染及生命周期证据。

## 8. 同源安装/卸载/重装证据

安装生命周期应针对最终**同一** `<NEW_SOURCE_COMMIT>` 和 setup SHA；先做干净隔离安装→UI run→导出/Obsidian，再做卸载/重装，仍保留所选项目、导出、账本/DPAPI 和旧安装。

```powershell
& 'D:/Noetome/.artifacts/b19-t03/install/Invoke-NoetomeB19Acceptance.ps1' `
  -Phase Prepare -Execute `
  -InstallerPath '<ABSOLUTE_NEW_NSIS_SETUP>' `
  -InstallerSha256 '<NEW_SETUP_SHA256>' `
  -ExpectedProductVersion '<ACTUAL_PRODUCT_VERSION>' `
  -ExpectedReleaseTag '<ACTUAL_RELEASE_TAG_OR_PRERELEASE_IDENTITY>' `
  -ExpectedSourceCommit '<NEW_SOURCE_COMMIT>' `
  -ExpectedDesktopSha256 '<NEW_DESKTOP_SHA256>' `
  -ExpectedUninstallerSha256 '<NEW_UNINSTALLER_SHA256>' `
  -ExpectedShortcutLayout '<OBSERVED_LAYOUT>' `
  -InstallSuffix 'B19-T03-<NEW_SOURCE_COMMIT>' `
  -ArtifactRoot 'D:/Noetome/.artifacts/b19-t03/install/v6-<NEW_SOURCE_COMMIT>'
# 后续由执行者按 Prepare 的实际 state/receipt 使用 Verify、Uninstall、Reinstall、Verify、Restore；
# 每阶段保存 receipt，不盲目执行与已有备份状态不匹配的 Phase。
```

入口支持 `Prepare/Install/Verify/Uninstall/Reinstall/Restore/Recover/All` 与 `-Execute`（`Invoke-NoetomeB19Acceptance.ps1:12-48`）；`Verify` 比较 release/source/desktop/uninstaller/setup pins（1399-1429），卸载检查目录/注册/快捷方式/进程（1540-1595）。

每阶段必须保存：stdout/stderr、退出码/超时、setup/安装树/关键 exe/uninstaller/payload/runtime/shortcut 的 bytes/SHA，注册前后、进程退出、备份/恢复清单、旧安装前后树 SHA。卸载前后另独立固定 project DB/IR/导出树和生产 settings/ledger/DPAPI 的非内容指纹，证明保留且未改；重装后重开同一 project/run 并重跑七类只读查询与 manifest readback，再比较结果。仅 CLI init/inspect 不算数据保留通过。

**官方验证门不能偷换：** 现有 orchestrator 自述本机 `verify_windows_installation.py` 需要 `os.name==nt, GITHUB_ACTIONS=true, CI=true` 和 clean CI host，当前只实现本地子集（`:542-550`）。因此需另在合格 clean Windows CI 用相同 setup SHA/source pin 实际运行官方 `verify_windows_installation.py`，保存原始日志/退出码/安装包 SHA；若做不到，标为未验收，而不是把本地 Verify 称为官方通过。

## 9. 证据目录、失败停止与未执行项

### 最小证据清单

- `<EvidenceRoot>/manifest.json` 和 `manifest.sha256`：完整 commit/pin、34–38/5、新 run/source、v6 实际配置。
- `validation.json`、`checks.json`、`status.json`、`steps/*.json`、启动/暂停/恢复/失败/终态截图。
- `compile/*progress*、*pause*、*prefix*、final-status/final-run/final-attempts、terminal-artifacts`；`attempts/` 的请求/响应与 receipt（凭据脱敏）。
- `budget/*`、`events.ndjson`、`assertions.ndjson`、SQLite chain/head；`query/{pre-pause,pre-stop,post-reopen,final}/` 七类结果。
- `export/` manifest/readback/独立 SQLite/IR/链接闭合；Obsidian 两版独立 results/logs/screens/SHA。
- 安装各阶段 receipt、注册/进程/shortcut/文件指纹、备份恢复、项目/导出/账本保留及官方 CI 日志。
- 失败时保存 `fatal-error.json` 和可确认的 cleanup；若进程无法停止，记录 `manual_action_required`，不能强杀/清理未知进程或删证据。

### 失败即停条件

任何 pin/commit/version/transport/PDF/range/strategy/config hash 不符；旧 run/旧 Vault/既有目标路径；首个请求协议不兼容；同因 401/403/timeout/quote 失败；少于 2 confirmed 即终态；预算/unknown/head 不守恒；暂停前缀丢失；退出或重开非同 run；七类查询失败/分页缺失；manifest/IR/SQLite/SHA/链接不符；安装/卸载/重装/官方验证失败。保留现场，先诊断，不自动重试或扩大范围。

### 本轮实际只读核验

| 检查 | 实际结果 | 不能证明 |
| --- | --- | --- |
| `git status --short --branch`、HEAD、日志、`git diff --stat/numstat 5017b71..HEAD` | 起初干净 `5017b71`；后为他方 `71154b9`，相对基线只有三份文档变化；另有他方 fixture 目录 | 不证明其实现/夹具已审查或可构建 |
| 读取 STATUS/TODO/tasks/NEXT_STEPS、B19-T03、诊断/交接与安装/Obsidian 报告 | B19-T03 仍进行中；v3 失败、旧 UI/安装记录边界已记录 | 不证明 v6 真实闭环 |
| 读取 `invoke-acceptance.ps1`、`build-manifest.ps1`、旧 live manifest、`native-ui-acceptance.cjs` 指定区段 | 参数、pin、五页硬编码、2 confirmed、pause/exit/resume、七类查询、预算、导出和证据路径有代码依据 | 未运行脚本、未启动 UI、未访问进程/注册/DPAPI |
| 读取安装 orchestrator 和 Obsidian 参数化入口 | 本地安装生命周期、旧 Vault 写死、官方 CI 限制明确 | 未安装/卸载/重装，未启动 Obsidian |
| 读取产品 `workbench.rs` 和 `export.rs` 指定区段 | 当前桌面默认仍非 v6；生产 export 有同一 Store snapshot 入口 | 未构建/测试/导出，未证明新实现行为 |

本轮未执行：任何真实模型或网络、应用/Obsidian、构建、安装/卸载/重装、导出、Vault 写入、旧 run 恢复、Windows 行为、科学质量或完整回归测试。因此全部真实 v6 与生命周期结论保持未验收；本报告不构成 B19-T03 完成证据。
