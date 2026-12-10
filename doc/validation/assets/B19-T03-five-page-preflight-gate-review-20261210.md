# B19-T03 真实五页零模型预检门独立审查（2026-12-10）

- Timeline：`tree-fc134565b7ab0401`；共享任务：`task-11`；执行者：`b19-preflight-gate-review`（`diesw/MiniMax-M4`，`reasoning_effort=max`）。
- 权威源码树：`/home/lyinn/project/Noetome-mainline`，审查时 HEAD `b2c18ff7c486dc7ef20dc64f3216776b63b9377c`（`docs(b19-t03): restore complete diagnosis scope`，2026-12-09 19:40:48 +0800）。工作树仅有一个未跟踪文件 `doc/execution/B19-T03_INDEXED_CLOSURE_20261209_EVENING.md`；本审查未编辑它。
- 本报告是本轮唯一仓库写入。未启动应用、未发真实模型或网络请求、未构建、未安装/卸载、未导出、未写项目/Vault、未改旧 run、未改账本、未 commit/push、未调用 OpenViking。

## 0. 结论（GO/NO-GO）

**NO-GO：当前 `--validate-only` 门不能作为「新 Berg 34–38 页 + 桌面 live `request_strategy_version=6`」的放行依据。**

三条独立成立的理由：

1. **`--validate-only` 在结构上不可能证明范围或策略。** 它在 `main()` 第 3390–3394 行早退，早于 `preflightPhase`、`launch`、`runtime`、`project`、`corpus`、`run` 全部阶段；`validateOnlyPhase`（3188–3250）只做安装版/注册表/桌面元数据/PDF 页数/凭据五类检查，其中 0 次 `checkOk`、0 次范围断言、0 次策略断言。范围 34–38 与 `Some(6)` 的断言全部位于早退点之后的 `createScopedRun`（1534–1548、1626–1636）。因此「ValidateOnly 通过」与「五页 v6 被检查」在代码上无交集。
2. **旧驱动的 34–56/23 页硬编码使 manifest 无法被改到 34–38。** `validateManifest`（952–954）对 `range_start/range_end/range_text` 做了字面量断言，`build-manifest.ps1` 默认 `RangeText='34-56'`，且 `invoke-acceptance.ps1` 参数表（1–25 行）根本没有 `RangeText`，无法从入口传递。只改 manifest 会在 `validateManifest` 抛错。
3. **另一代理的新驱动 `native-ui-acceptance-p34-38.cjs` 已出现并修正了范围与策略断言，但预检链尚未闭合，且引入了新的 P0 不一致。** 新驱动把范围断言改为 34–38/5 页并新增 `request_strategy_version == 6` 断言（1632–1635），但 `invoke-acceptance.ps1:88` 仍硬编码 `$harness = Join-Path $uiRoot 'native-ui-acceptance.cjs'`，**没有任何脚本引用新驱动**；`build-manifest.ps1:29` 默认仍是 `'34-56'`；`build-manifest.ps1:134` 默认项目名仍是 `B19-T03-pages-34-56-`。同时 `b19-live-preflight` 的同源构建仍在进行（`b19-t03-424aaa1-output/logs/` 18:56–19:01 持续写入，`payload`/`tauri-installer` 步骤未完成），`preflight-424aaa1-v6-34-38-20261210T1700` 下 `driver/`、`manifests/`、`evidence/` 三个目录均为 0 文件。**本报告不声称新预检通过。**

## 1. 固定对象与实际读取文件（SHA256）

### 1.1 固定对象

| 对象 | 固定值 | 来源 |
| --- | --- | --- |
| 权威树 HEAD | `b2c18ff7c486dc7ef20dc64f3216776b63b9377c` | `git rev-parse HEAD` |
| 离线实现提交 | `424aaa1cd5cbe3c4567633491040da17d89b5f24` | `b2c18ff` 的父提交；`git diff --stat 424aaa1..b2c18ff` 仅 1 个诊断文档，+56/−4 |
| 新同源构建源提交 | `424aaa1cd5cbe3c4567633491040da17d89b5f24` | `b19-t03-424aaa1-source-manifest.json` 的 `commit` 字段 |
| 目标物理页 | 34–38（5 页），整书 1227 页 | 任务指定；PDF SHA `129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b` |
| 桌面 live 策略 | `request_strategy_version = Some(6)` | `crates/noetome-desktop/src/workbench.rs:884` |
| 旧真实 run（只读保留） | `1281b9e5-5981-4fd4-877e-fa69681e59ed`，v3，failed，0 confirmed/5 failed | `B19-T03_INDEXED_CLOSURE_20261209_EVENING.md:10` |
| 旧 live manifest commit | `917332bf8650b5f783e328ef24776eb85446e79b`（≠ 424aaa1，≠ b2c18ff） | `manifests/pdf-917332b-live.json` |

### 1.2 实际读取并计算 SHA 的文件

| 文件 | 字节 | SHA256 |
| --- | --- | --- |
| `doc/execution/B19-T03_INDEXED_CLOSURE_20261209_EVENING.md` | 5403 | `ae9848a2ef87680e373275403a6faac23bbd2e02794cc9c44366a265a4a3149b` |
| `doc/standards/TESTING.md` | 50341 | `e30e06bdc9cb7bc4b71fd1353e279e9651b608abe42636f8a5aa839d12f11376` |
| `doc/validation/assets/B19-T03-next-live-preflight-20261209.md` | 21853 | `a91d10e9662d0fafa94b1a08ceabcab1b2cc4fa48e35ec2dc9fa8891050aa2b3` |
| `D:/Noetome/.artifacts/b19-t03/ui/native-ui-acceptance.cjs`（旧驱动） | 241531 | `6b79b3f9d62d6c2a9a85bf9c2c87aaea92c7fdfd766e1dc761a1b2f73661e44b` |
| `D:/Noetome/.artifacts/b19-t03/ui/native-ui-acceptance-p34-38.cjs`（新驱动，18:51 落盘） | 238548 | `50fb537fb94965bdc6f2226439dc15f8fe8513a4ddb8b400bbfd1ca44fe99d61` |
| `D:/Noetome/.artifacts/b19-t03/ui/build-manifest.ps1` | 19144 | `e4aac853e675491f8a2e8f2f27bb59860f86c1a02ad1b6c18e52670276997d64` |
| `D:/Noetome/.artifacts/b19-t03/ui/invoke-acceptance.ps1` | 4514 | `f8457598548593de4ceb6e879830f57de52007b02d1974ad98a17363bfcd9076` |
| `D:/Noetome/.artifacts/b19-t03/ui/invoke-acceptance-winps51.ps1` | 2903 | `5075a1fcf5ff11d005c2455c18828aaca3fb768dfa03ff6fb6c8e65d97f22066` |
| `D:/Noetome/.artifacts/b19-t03/ui/model-credential-preflight.ps1` | 27404 | `78bf0ec6bb4a6c785af14b73432eb0402e96d59be5cfbf27afec5aeb57e841ea` |
| `D:/Noetome/.artifacts/b19-t03/ui/manifest.template.json` | 6701 | `cc9e6bb56452c71f101cd7dea7cbde658651a7817b75b152bb918a7b42bf8bb2` |

旧驱动为 CRLF，新驱动为 LF；两者 3494/3489 行，语义差异见 §3.1。`originals-receipt.json` 记录 7 个原件的 `sha256 == copy_sha256`、`match: true`，与本审查独立计算值一致。

## 2. 问题 (1)：`--validate-only` 实际做什么、不做什么

### 2.1 控制流事实

- `native-ui-acceptance.cjs:15` `VALIDATE_ONLY = process.argv.includes('--validate-only')`；`invoke-acceptance.ps1:92` 在 `$nodeArgs` 追加该开关。
- `main()`（3381–3390）：`validateManifest()` → `prepareEvidenceRoot()` → `saveStatus('prepared')` → **若 `VALIDATE_ONLY` 则 `phase('validation', …, validateOnlyPhase)` 后写 `result.json` 并 `return`**。
- `executionStarted = true` 位于 3413 行，**在早退点之后**。因此 ValidateOnly 路径下 `notRunForResult()`（47–51）的 `internal` 列表为空，`phase_audit.execution_started = false`。
- 实证：`evidence/pdf-917332b-validate-0043/result.json` 的 `status='validated_not_run'`、`phase_audit.execution_started=false`、`completed_phases=['validation']`、`not_run` 仅 5 条 `external` 项。

### 2.2 分项回答

| 行为 | ValidateOnly 是否发生 | 证据行号 |
| --- | --- | --- |
| 启动桌面应用 | **否** | `launchDesktop('primary')` 在 3415–3419，早退点 3390 之后；`validateOnlyPhase` 无 `launchDesktop`/`startRelay` 调用 |
| 连接 WebView2 CDP | **否** | `browser`/`page`/`child` 仅在 launch 阶段赋值；ValidateOnly 下全为 `null`，`screenshot()` 无从调用 |
| 创建项目 | **否** | `project` 变量在 `project` 阶段赋值；`saveStatus` 的 `project_id` 在 ValidateOnly 下为 `null` |
| 创建 run | **否** | `createScopedRun`（1589）由 `phase('run', …)`（3429/3434）调用，早退点之后 |
| 发送模型请求 | **否** | `invoke('compile.run'…)`/模型编译全部在 `run` 阶段之后；`validateOnlyPhase` 无 `invoke` 调用 |
| 导出 | **否** | `phase('export', …)`（42–43）在早退点之后 |
| 写旧 run / 旧 Vault | **否** | `validateManifest:949` `EVIDENCE_ROOT_MUST_NOT_EXIST`；`build-manifest.ps1:144-146` 对 `ProjectPath/ExportPath/EvidenceRoot` 三个路径 `ACCEPTANCE_OUTPUT_ALREADY_EXISTS` |
| **派生已安装 CLI 子进程** | **是（易被忽略）** | `credentialPreflightArgs:239` live 分支传 `-CliExe m.cli_exe`；`model-credential-preflight.ps1:461` `& $CliExe compile budget status $ledgerPath` |
| **读取生产预算账本** | **是** | 同上；`model-credential-preflight.ps1:399-405` 未传 `-DataRoot` 时回落到 `$env:LOCALAPPDATANoetome`，`LedgerFile` 默认 `model-services	angmao-deepseek.usage.json` |
| **读取凭据文件（不读值）** | **是** | `model-credential-preflight.ps1:409-412` 仅记录 `dpapi_credential_present/bytes`；无密钥打印路径 |
| **写 EvidenceRoot 目录树** | **是** | `prepareEvidenceRoot`（1006）+ `ensureEvidence`；实测 29 条 `native.resolve.*`/`native.created.evidence-root` 检查 |

### 2.3 ValidateOnly 实际验证什么

`validateOnlyPhase`（3188–3250）实际只有 5 类：

1. **安装版指纹**：`inspect-installed-release.ps1` → `status`、`install_root`、`desktop_exe` 一致（3199–3202）。
2. **原生路径与注册表**：`resolveNative` final_path + `install_dir_token` + `getInstallLocation()` 的 `install_location_verified`、`InstallLocation` 等于 install root、`display_version == expected_app_version`（3203–3212）。
3. **桌面/CLI/PDF 元数据**：`readMetadata` 校验 desktop 的 sha256/bytes/file_version/final_path；PDF 校验 `source_sha256` 与 `expectedBytes 55663426`（3213–3214）；`pdf-page-count.py --expected 1227` 断言 `page_count == 1227`、`matches_expected`、`sha256`（3215–3221）。
4. **凭据与预算就绪**：live 分支 `assertLocalCredentialPreflightReceipt` 不适用；只有 `runPowerShell(credential_preflight_script, …)` 成功 + `credential.status` 隐含通过（3222–3234）。`-RequireReadyLedger` 要求账本存在、未 stopped、`remaining_tokens > 0`（preflight 480–484）。
5. **落盘 `validation.json`**：`note` 自述「未启动桌面、未建立项目、未发送模型请求、未导出」（3240）。

**ValidateOnly 不验证**：`range_start/range_end/range_text` 是否等于目标（该断言在 `validateManifest:952-954` 会跑，但那是 manifest 自述值，不涉及产品实际选页）、`request_strategy_version`（全驱动 0 处断言，见 §3.3）、PDF 是否真是 Berg 第 34–38 物理页（只验总页数与 SHA）、`payload-manifest.source_commit` 是否等于 manifest `source_commit`（见 §4.1）、新 run 是否真的选了 5 页。

## 3. 问题 (2)：manifest 与 driver 固定 34–38 / Some(6) 的最小修改

### 3.1 新驱动已完成的修改（已落盘，SHA 见 §1.2）

`diff --strip-trailing-cr` 旧→新，全部语义差异共 10 处：

| 行号（新） | 旧 | 新 |
| --- | --- | --- |
| 28 | `只跑 34-56 页章节闭环` | `只跑 34-38 页章节闭环` |
| 952–954 | `range_end == 56`、`range_text == '34-56'` | `range_end == 38`、`range_text == '34-38'`（`range_start == 34` 与 `physical_pages == 1227` 不变） |
| 1534–1538 | `corpus_pages offset:33 limit:25`、过滤 34–56、`pages.length == 23`、末页 56 | `offset:33 limit:12`、过滤 34–38、`pages.length == 5`、末页 38 |
| 1549 | `pages-34-56.json` / `end_page:56 pages:23` | `pages-34-38.json` / `end_page:38 pages:5` |
| 1605 | UI 文本 `本次整理 23 页` | `本次整理 5 页` |
| 1626–1631 | `selected_pages == 23`、`out_of_scope_pages == 1204`、`end_page == 56` | `selected_pages == 5`、`out_of_scope_pages == 1222`、`end_page == 38` |
| **1632–1635（新增）** | — | `compile_status` 调用 + `created.request_strategy_version == 6` + `createdStatus.request_strategy_version == 6` + `createdStatus.status == 'queued'` |
| 1640–1645 | `note: selected 34-56 … 23 pages` | 新增 `request_strategy_version_observed` 字段，`note: selected 34-38 … 5 pages` |
| 3173 | `物理页 34-56` | `物理页 34-38` |
| 3434 | `phase('run','建立 34-56 物理页范围任务')` | `phase('run','建立 34-38 物理页范围任务')` |

`out_of_scope_pages == 1222` 与 `1227 − 5` 自洽；`selected_pages == 5` 与 `34–38` 自洽。新增的 1632–1635 断言依赖 `RunSummary.request_strategy_version`（`crates/noetome-cli/src/production_compile/model.rs:186`，`pub request_strategy_version: u32`，非 Option），`compile.create`/`compile.list`/`compile.status` 均返回 `RunSummary`（`crates/noetome-desktop/src/main.rs:140-165`），因此字段可读、类型可 `Number()` 化。

### 3.2 仍然缺失的最小修改（阻断项）

| 缺口 | 文件:行 | 现状 | 最小修改 |
| --- | --- | --- | --- |
| **P0 驱动入口未切换** | `invoke-acceptance.ps1:88` | `$harness = Join-Path $uiRoot 'native-ui-acceptance.cjs'` | 增加 `-Harness` 参数（默认保持旧名以兼容），或改名为 `native-ui-acceptance-p34-38.cjs`；`grep -rn 'native-ui-acceptance-p34-38'` 在 `ui/` 下 **0 命中**，即当前没有任何脚本会执行新驱动 |
| **P0 RangeText 无传递通道** | `invoke-acceptance.ps1:1-25` | 参数表无 `RangeText`（`grep RangeText` 0 命中） | 增加 `[string]$RangeText = '34-38'` 并在 74–82 的条件块中 `$builderParameters.RangeText = $RangeText` |
| **P0 builder 默认仍 34-56** | `build-manifest.ps1:29`、`:134` | `$RangeText = '34-56'`；默认 `ProjectName = 'B19-T03-pages-34-56-' + $stamp` | 默认改为 `'34-38'`；项目名默认同步改为 `B19-T03-pages-34-38-`（仅当显式未传时生效，不影响既有 manifest） |
| **P1 template 未同步** | `manifest.template.json:59-61` | `range_text '34-56'` / `range_start 34` / `range_end 56` | 改为 `34-38` / `34` / `38`（模板仅作参考，但会误导后续复制） |
| **P1 winps51 不传 RangeText** | `invoke-acceptance-winps51.ps1:43-62` | 只从 `extra` JSON 取 `EvidenceRoot/ProjectParent/ProjectName/ExportParent/ExportName` | 把 `RangeText` 加入该白名单（56–61 行的 `foreach` 名单） |

### 3.3 策略 `Some(6)`：产品侧已就位，门侧完全缺失

- **产品已改**：`crates/noetome-desktop/src/workbench.rs:884` live 分支 `request_strategy_version: Some(6)`；local 分支保持 `None`（867 行，注释「Local keeps None so saved configurations retain the legacy default」）。`INDEXED_REQUEST_STRATEGY: u32 = 6`（`model.rs:12`），`strategy_version()`（`model.rs:51-67`）接受 6。
- **旧驱动 0 处断言**：全文件 `grep request_strategy_version` 只有 2 处命中，都是**读取**而非断言——160 行写入 `summarySubset` 的 `model` 字段，717 行 `Number(run.request_strategy_version) >= 6 && issueCount > 0` 把有 issue 的页计入 unresolved。**没有任何 `assertEqual(..., 6)`**。因此旧驱动跑出的「五页成功」无法区分 v3 与 v6。
- **新驱动只在 run 阶段断言**（1632–1635），仍在 ValidateOnly 早退点之后。
- **产品默认值陷阱**：`create_scoped`（`mod.rs:70-73`）对 `None` 填 `Some(ANCHOR_REQUEST_STRATEGY)`（v3）。这意味着若安装版实际是旧二进制（live `None`），新 run 会静默变成 v3，而 manifest 写什么策略值都无关——**manifest 里没有任何策略字段**（`build-manifest.ps1:229-354` 的 manifest 键中无 `strategy`/`request_strategy_version`），所以「manifest 写 strategy=6 就变成 v6」在当前链路上根本不成立。

### 3.4 构建源 commit 与实际 manifest final run 是否会不一致

**会，且当前证据链已存在三层不一致。**

| 层 | 值 | 来源 |
| --- | --- | --- |
| 权威树 HEAD（任务指定） | `b2c18ff7c486…` | 任务消息；`git rev-parse HEAD` |
| 本轮同源构建源提交 | `424aaa1cd5cb…` | `b19-t03-424aaa1-source-manifest.json` 的 `commit`；`source-snapshot-verify.json` 的 `commit` |
| 旧 live manifest `source_commit` | `917332bf8650…` | `manifests/pdf-917332b-live.json` |
| 旧 validate manifest `source_commit` | `917332bf8650…` | `manifests/pdf-917332b-validate.json` |
| `_probe7z/payload-manifest.json` `source_commit` | `e613e7e20966…` | 该文件 `source_commit` 字段 |

不一致的机制：

1. **`source_commit` 只做格式校验，不做交叉校验。** `validateManifest:929` 仅 `if (!/^[0-9a-f]{7,64}$/i.test(String(m.source_commit || '')))`——任何 7–64 位十六进制串都通过。`grep source_commit` 在整个 `native-ui-acceptance.cjs` 和 `lib/*.cjs` 中**只有这一行**；`inspect-installed-release.ps1` 中 `grep commit` **0 命中**。即：`payload-manifest.json` 的 `source_commit`、安装回执的 commit、manifest 的 `source_commit` 三者**从不被相互比较**。
2. **`build-manifest.ps1` 的回填是单向且可被参数覆盖。** 148–164 行：若传了 `-SourceCommit` 则直接使用（`$sourceCommitValue = $SourceCommit`），只有未传时才从 `sourceDocument.commit` → `commit_at_capture` → `source_commit` 依次回填。`invoke-acceptance.ps1:74` 在非空时传 `-SourceCommit`。因此**手工传一个与构建源无关的 commit 不会报错**。
3. **`b2c18ff` ≠ `424aaa1` 是真实差异。** `git diff --stat 424aaa1..b2c18ff` = 1 file changed（诊断文档 +56/−4）。所以「构建源 commit」与「任务指定的固定 HEAD」在当前轮**已经不同**：产品二进制是 424aaa1，任务口径是 b2c18ff。这本身可接受（文档提交不改变产品），但必须显式声明，且 manifest 的 `source_commit` 必须写 424aaa1 而非 b2c18ff，否则 final run 的 `source_commit` 会与实际二进制来源不符。
4. **`_probe7z/payload-manifest.json` 的 `e613e7e` 与上述全部不同**，且 `D:/Programs/Noetome-B19-T03-*` 目录下**当前不存在任何安装**（`ls -d` 0 命中）。因此「同源安装版」的 payload 指纹尚无可核对对象。

**最小修复**：在 `validateOnlyPhase` 增加 `assertEqual(payloadManifest.source_commit, manifest.source_commit, 'PAYLOAD_SOURCE_COMMIT_MISMATCH')`（读 `installProof.payload_manifest` JSON），并在 `build-manifest.ps1` 增加 `if ($SourceCommit -and $sourceDocument.commit -and $SourceCommit -ne $sourceDocument.commit) { throw 'SOURCE_COMMIT_ARGUMENT_MANIFEST_MISMATCH' }`。

## 4. 问题 (3)：隔离、PDF/PIN、ready-for-live 缺口

### 4.1 P0 — ValidateOnly 早退绕过范围与策略检查（核心缺口）

- 早退点 `main():3390-3394` 位于 `executionStarted = true`（3413）之前，`INTERNAL_PHASES`（31–45）一个都不会进入。
- 范围检查被绕过：`validateManifest:952-954` 只校验 manifest 自述的 `range_start/range_end/range_text` 字面量；**产品实际选页**的唯一检查在 `createScopedRun`（1534–1548 语料页、1605 UI 文本、1626–1631 run 字段），全部在早退之后。
- 策略检查被绕过：全驱动无策略断言（旧驱动 0 处；新驱动 3 处在 1632–1635，早退之后）。
- **后果**：一次成功的 `--validate-only` 只能证明「这台机器上的安装版二进制、PDF 指纹、注册表、凭据与预算就绪」，与「这次会跑 34–38 页 + v6」无关。任何把 `validated_not_run` 当作五页 v6 放行依据的做法都是范畴错误。

### 4.2 P1 — `source_commit` 无交叉校验

见 §3.4 第 1、2 点。`payload-manifest.source_commit`、`installation_receipt`、`manifest.source_commit` 三者可任意不一致而全链通过。

### 4.3 P1 — live 路径的 CLI 无 pin 校验，且无账本「读后未变」检查

- **local 分支有 pin**：`credentialPreflightArgs:240-259` 要求 `cli_pin.sha256` 64 位 hex、`cliMeta.status === 'metadata_read'`、`cliMeta.bytes/sha256` 与 pin 一致，传入 `-CliExpectedSha256`/`-CliExpectedBytes`；preflight 350–355 在 spawn 前复算并 `throw 'BUDGET_STATUS_CLI_PIN_MISMATCH'`。
- **live 分支无 pin**：`credentialPreflightArgs:239` 只传 `-CliExe m.cli_exe`，不带 `-CliExpectedSha256`/`-CliExpectedBytes`/`-CliInstallRoot`。preflight 459–471 只检查 `File.Exists` 后直接 `& $CliExe compile budget status $ledgerPath`。即：**live 模式下被 spawn 去读生产预算账本的 CLI 不做指纹校验**。
- **无读后不变检查**：local 分支记录 `usage_ledger_baseline_sha256`（362、376），live 分支（436–472）只有读前 `usage_ledger_sha256_prefix`（440），**没有读后复算、没有 `unchanged` 断言**。虽然 `compile budget status` 语义上是读（`BudgetAuthority::status(&mut self)`，`production_budget.rs:626`），但「预检没有改动生产账本」这一点在 live 路径上无证据。
- **触碰生产账本本身是风险点**：live 分支的 `DataRoot` 回落到 `$env:LOCALAPPDATANoetome`（399–405），`LedgerFile` 默认 `model-services	angmao-deepseek.usage.json`（第 5 行）。`-NoCredential`（local 专用，10–14 行注释明确「REJECTED outright so this preflight can never read the production budget in local mode」）在 live 下不生效。**这与「预检只读、不触碰旧预算」的直觉预期相反**，应在报告中显式声明为「只读读取生产账本余额」，而不是「零副作用」。

### 4.4 P1 — PDF 检查只到「整书 1227 页 + SHA」，不到「34–38 物理页」

- ValidateOnly（3214–3221）：`readMetadata` 校验 `expectedSha256 == manifest.source_sha256`、`expectedBytes == 55663426`；`pdf-page-count.py --expected 1227` 断言 `page_count == 1227`、`matches_expected == true`、`sha256 == manifest.source_sha256`。
- **不检查** 34–38 这 5 页在 PDF 中是否真实存在、是否为 Berg 对应章节、是否有文本层。`pdf-page-count.py` 自身注释（第 4–5 行）声明「a preflight helper, not an independent export verifier」，且**只读页数与哈希，不解析任何页内容**。
- live 路径的 `preflightPhase`（2216–2300）中 `grep pdf|page_count|source_sha256|1227` **0 命中**：PDF 检查只在 ValidateOnly 与 corpus 阶段出现，而 corpus 阶段要真实导入 1227 页（`status.page_count/processed_pages == 1227`，1530–1531），成本高且在早退之后。
- `readMetadata` 的 `expectedBytes 55663426` 是**硬编码在驱动里**的（3214），与 manifest 的 `source_sha256` 无 bytes 交叉字段；manifest 也无 `source_bytes`。若 PDF 换版只改 SHA 不改 bytes 会静默失配——但当前 SHA 与 bytes 都固定，可接受，列为 P2。

### 4.5 P1 — 旧 run / 旧 Vault 隔离：机制存在，但只覆盖「路径不存在」

- **有效隔离**：`build-manifest.ps1:141-146` 要求 `ProjectParent/ExportParent/EvidenceRoot` 都在 `$uiRoot` 之下（`ACCEPTANCE_OUTPUT_OUTSIDE_UI_ROOT`），且 `ProjectPath/ExportPath/EvidenceRoot` 三个路径**必须不存在**（`ACCEPTANCE_OUTPUT_ALREADY_EXISTS`）；`validateManifest:946-949` 独立复算同一约束并加 `EVIDENCE_ROOT_MUST_NOT_EXIST`。默认命名带 UTC 时间戳（`build-manifest.ps1:130-135`），因此不会撞旧 run。
- **不覆盖的部分**：
  - 旧 run `1281b9e5-…` / 旧项目 `8844840f-…` / 旧 source `5b5d5b38-…` **不在任何 deny 名单里**。隔离完全依赖「路径必须不存在」+「名字带时间戳」，而非「显式拒绝已知旧 ID」。若有人把 `ProjectName` 手工设成旧名，`ACCEPTANCE_OUTPUT_ALREADY_EXISTS` 会拦住（因为旧路径已存在）——这一点实际是安全的，但**依赖旧路径恰好已存在**。
  - `validateManifest:903-913` 的 prestate 检查只针对 `version == '0.2.0'`（B16），与 B19-T03 旧 run 无关。
  - 无「不写生产 Vault」检查：`ExportParent` 必须在 `$uiRoot` 之下（141–143），因此结构上不会写用户生产 Vault；这是充分隔离，但靠的是路径约束而非 Vault 名单。

### 4.6 P2 — 其他

- `NOT_RUN_ITEMS`（23–29）最后一项仍写「本工具只跑 34-38 页章节闭环」（新驱动 28 行已改），但其余 4 项措辞未变；`validateOnlyPhase` 的 `note`（3240）固定文案，不区分 live/local。
- `manifest.template.json:27` `source_commit` 为占位符 `<40-hex source commit>`，`build-manifest.ps1` 不消费该模板（template 未被引用），属遗留文档。
- `invoke-acceptance-winps51.ps1` 的 `extra` JSON 白名单（56–61）不含 `RangeText`，见 §3.2。
- 新驱动把文件从 CRLF 改为 LF：与 `originals-receipt.json` 的 `match: true` 无关（那 7 个原件未变），但若将来做「原件 SHA 一致」检查，新驱动不参与原件比对，需要单独的 driver pin 字段——而 manifest **没有任何 driver 字段**（`build-manifest.ps1:229-354` 键表中无 `driver`/`harness`；`pdf-917332b-live.json` 中 `grep driver|harness|acceptance` 0 命中）。**这是 P1：最终报告无法从 manifest 证明「跑的是哪个 driver 版本」。**

## 5. ready-for-live 判定

**当前不具备 ready-for-live 条件。** 具体阻塞：

| # | 阻塞项 | 类型 | 解除条件 |
| --- | --- | --- | --- |
| 1 | `invoke-acceptance.ps1:88` 仍指向旧驱动，新驱动无人调用 | P0 | 加 `-Harness` 参数或改名，并让实际命令记录 driver SHA |
| 2 | `invoke-acceptance.ps1` 无 `RangeText` 通道，`build-manifest.ps1:29,134` 默认 34-56 | P0 | 三处同步改为 34-38 并经 RED/GREEN 验证 |
| 3 | manifest 无 driver pin，最终证据无法自证驱动版本 | P1 | `build-manifest.ps1` 增加 `driver_script` + `driver_pin`（`Get-Pin`），`validateManifest` 校验 |
| 4 | `source_commit` 无交叉校验 | P1 | 增加 payload-manifest ↔ manifest commit 断言 |
| 5 | live 分支 CLI 无 pin、账本无读后不变检查 | P1 | live 分支也传 `-CliExpectedSha256/-CliExpectedBytes`，并记录读后 SHA |
| 6 | ValidateOnly 结构上不覆盖范围/策略 | P0（设计） | 不得把 `validated_not_run` 当放行；范围/策略必须由真实 run 阶段证明，或新增一个不启动应用但读取产品配置的门 |
| 7 | 同源构建未完成 | 事实 | `b19-t03-424aaa1-output/logs/` 18:56–19:01 仍在写 `desktop-build.stderr.log`；`payload`/`tauri-installer` 步骤未见产物；`preflight-424aaa1-v6-34-38-20261210T1700/{driver,manifests,evidence}` 均 0 文件 |
| 8 | 无 `D:/Programs/Noetome-B19-T03-*` 安装 | 事实 | 同源安装完成后才有 payload 指纹可核对 |

## 6. 本审查不能证明的边界

- **未运行**任何脚本、未启动应用、未安装、未导出、未构建、未发模型/网络请求。所有结论来自静态代码阅读 + 已有落盘证据的只读检查。
- 不证明新驱动的 34–38/5 页与 `Some(6)` 断言在真实运行中会通过（新驱动尚未被任何入口调用，且 `b19-live-preflight` 的构建仍在进行）。
- 不证明 `workbench.rs:884` 的 `Some(6)` 会被同源安装版实际带入新 run：需要真实安装版 + 新 run 的 `config_json`/`RunSummary.request_strategy_version` 证据。
- 不证明 PDF 34–38 物理页的内容正确性、文本层可用性或 Berg 章节对应关系。
- 不证明科学质量、支持度、召回率、整书 200 原子、24 小时耐久、暂停/恢复、导出、Obsidian 阅读或安装生命周期。
- 不证明 `b19-live-preflight` 的同源构建会成功或产物指纹正确。
- 本报告是 **缺口分析**，不构成 B19-T03 完成证据，也不构成对任何新预检的通过声明。B19-T03 仍为 `in_progress`。

## 7. 建议的最小放行序列（不代替主代理决策）

1. 完成 §3.2 的 4 处最小修改（`-Harness` 入口、`RangeText` 通道、builder 默认、template 同步）。
2. 增加 §6 建议的 driver pin 与 `source_commit` 交叉校验（§3.4 最小修复）。
3. 等待 `b19-live-preflight` 完成同源构建与安装，记录 payload/installer/receipt 的 `source_commit` 与 SHA。
4. 跑 `--validate-only` 作为**安装版/凭据/PDF 指纹**门，明确其 `not_run` 含义。
5. 仅在真实 live run 中，用新驱动 1632–1635 的断言 + 1534–1548/1626–1631 的范围断言证明「34–38 五页 + v6」。任何一步失败即停，不自动重试。
