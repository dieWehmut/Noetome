# B19-T03 diesw Windows 构建/安装验收路径 — 独立前置复核（2026-12-08）

复核人：build-preflight（子代理，qoder/Qwen4-Max max）。任务 task-2，tree-f88050adc04f1e92。
性质：只读前置复核。未启动构建、未安装、未发模型请求、未读取密钥明文。唯一写入本文件。
权威树：/home/lyinn/project/Noetome-mainline，分支 codex/b19-t03-local-provider。

## 0. 结论摘要

- 固定提交、diesw 凭据、PDF、b17 锁定 runtime、UI 工具入口、生产预算账本均真实存在并已核验。
- 存在 4 个硬阻塞（见 §9），其中 2 个直接否定交接文档的示例命令/路径，必须先纠正再进入构建。
- 没有现成的 9760b3a 干净源码快照或 SourceManifest；r5-c45c6be 快照被 node_modules/target 污染，不能直接喂正式构建入口。
- 官方 verify_windows_installation.py 被 GitHub CI 门禁锁死，本机无法运行；本地安装核验须改用 install_desktop.ps1 + verify_windows_installer_payload.py。
- 交接指定的 runtime（b17）与 lead 更正的 runtime（r4-runtime）布局不一致；只有 b17 满足正式构建入口的 python/python.exe 门禁。

## 1. 固定提交与权威树（WSL git 实测）

- HEAD = c9e7edfd9558e4437b9341418caf0091d43b3073（docs(model): pin reusable Windows handoff snapshot），仅改交接文档 2 行，钉住 r4 快照/工具链路径。
- 四个固定提交均存在：
  - 9760b3aa46ac61ce108e712e1fcb83f20bf2cee3（diesw 产品提交，fix(model): bind live extraction to diesw DeepSeek-Flash）
  - 02967080ce13eb7b0e2ac34270cec11dc6674f58（交接 + 无关 local 测试断言回退）
  - c45c6be1364dc0d7c4042909b0ce75e41132bf6d（fix(installer): preserve payload at desktop install root）
  - 2a07e7b83f0b53b2be24a90ddcfa0bd143e4071c（fix: prepare new Windows payload parent）
- 9760b3a 已推送：git branch -r --contains 命中 origin/codex/b19-t03-local-provider。
- diff c45c6be..9760b3a = 17 文件 / +371 / -43。产品代码仅 2 个 crate 文件：
  - crates/noetome-cli/src/production_compile/provider.rs（12 行）
  - crates/noetome-desktop/src/workbench.rs（22 行）
  - 其余为 dev-log/*、doc/execution/B19-T03_REAL_MODEL_EVIDENCE_20261208.md、scripts/*（credential helpers、text_model_profile、check_production_compile、verify_pdf_source、verify_windows_installation）、tests/*。
  - build_windows_release.ps1 不在 diff 内（c45c6be 与 9760b3a 的构建入口一致）。
- 账本状态：committed HEAD dev-log/tasks.json 中 B19-T03 = blocked；工作树未提交改动将其改为 in_progress。交接明确『B19-T03 在账本中为 blocked，不可标记完成』。本复核不触碰账本。

## 2. Windows 实际状态更正（lead 两次更正后实测）

- C:/NoetomeBuilds 不存在（Test-Path False）。交接写的 C 盘路径有误，实际构建根为 D:/NoetomeBuilds。
- D:/Noetome/runtime 不存在（Test-Path False）。
- D:/Noetome/.artifacts/b19-t03/ui 存在，含 invoke-acceptance.ps1、build-manifest.ps1、native-ui-acceptance.cjs(241523 B)、manifest.template.json、model-credential-preflight.ps1(27404 B)、runtime/node_modules/playwright（True）。
- alpha/beta 缓存：在 D:/ 根 depth2、D:/Noetome/.artifacts depth2、D:/NoetomeBuilds 均未发现任何 alpha/beta/b19-rebuild 目录（唯一命中是 nanoid/url-alphabet 误匹配）。结论：任务所指『alpha/beta 缓存』在本机不存在，属命名缺口，不是可用缓存。
- D:/NoetomeBuilds 现有相关目录：b19-t03-r4-2a07e7b、b19-t03-r4-clean、b19-t03-r4-source、b19-t03-r4-export、b19-t03-r4-toolchain、b19-t03-r4-runtime、b19-t03-r5-c45c6be、b19-t03-r5-target-c45c6be、b19-t03-r5-output-c45c6be、b19-t03-r5-install-c45c6be、b19-t03-install、b19-t03-diesw-target-9760b3a 等。

## 3. 快照可用性判定（关键）

- b19-t03-r5-c45c6be：含 node_modules（真实目录，非链接）+ target（真实目录），无 .git。递归文件数 34453。
  - 对应 b19-t03-r5-source-manifest.json：schema=1，commit=c45c6be…，files=19809，node_modules/target 命中=0（manifest 不含它们）。
  - 正式构建入口会递归枚举 SourceTree 全部文件并对不在 manifest 的文件抛 SOURCE_MANIFEST_UNKNOWN_FILE，且文件数不等抛 SOURCE_MANIFEST_FILE_COUNT。34453 ≠ 19809 → 直接用 r5-c45c6be 作 -SourceTree 必然失败。它是『已构建快照』，不是干净源码快照。
- b19-t03-r4-clean：无 node_modules/target/.git，文件数 19808，但 manifest commit=aef5f96327f0d4a85d14985e4559f898f4999c24（既非 c45c6be 也非 9760b3a）；比 c45c6be 少 1 文件（crates/noetome-cli/src/production_compile/preflight_tests.rs）。不能直接当 9760b3a 源。
- b19-t03-r4-source：含 .git（True）→ 正式入口拒绝（SourceTree must be isolated snapshot without .git）。
- b19-t03-r4-export：不完整（缺 scripts/sidecars/tests/schemas/fixtures/docs）。
- b19-t03-r4-2a07e7b：含 node_modules+target（已构建），manifest commit=2a07e7b，files=19809。
- b19-t03-r5-c45c6be.tar：3051540480 B 存在（c45c6be 全量导出候选）。b19-t03-diesw-9760b3a-source.tar：3051571200 B 存在，但交接明确该 diesw tar 为未完成/未验收中间产物，不得使用。
- 结论：本机没有现成的 9760b3a（或干净 c45c6be）源码快照 + 匹配 SourceManifest。需新建干净快照（见 §10 命令序列）。

## 4. Runtime 判定（交接 vs lead 更正冲突）

- 正式构建入口 scripts/build_windows_release.ps1 第 130-134 行硬性要求：
  - $RuntimeDir\python\python.exe 存在（Assert-PlainFile）
  - $RuntimeDir\runtime-receipt.json 存在，且 receipt.identity.python_version == '3.12.14'
- b17（交接指定）D:/Noetome/.artifacts/b17-payload-runtime-20261118：python/python.exe=True；receipt.identity.python_version=3.12.14，packages pdfplumber 0.11.9 / pdfminer.six 20251230 / pypdfium2 5.14.0 等。→ 满足门禁，是正式构建应使用的 -RuntimeDir。
- r4-runtime（lead 更正）D:/NoetomeBuilds/b19-t03-r4-runtime：python.exe 在根目录，python/python.exe=False；receipt 为另一 schema（producer=noetome-locked-windows-pdf-runtime，python_relative_path 声称 python/python.exe 但实际文件在根）。→ 不满足正式入口的 python\python.exe 门禁，直接作 -RuntimeDir 会 Assert-PlainFile 失败。
- 裁定：正式构建 -RuntimeDir 用 b17-payload-runtime-20261118（与交接一致）。r4-runtime 布局与正式入口不兼容，请 lead 确认更正意图；若坚持 r4-runtime，须先重组为 python/python.exe 布局并补匹配 receipt，否则构建必失败。
- 锁定 runtime-lock：sidecars/pdf_parser/runtime-lock.json 的 SHA256=6ab5c620ea4bd0dbe048df567909f7f771ec5047038e40651f835e9b53064309，与 b17 receipt.runtime_lock_sha256 一致。b17 目录内无独立 runtime-lock.json（锁文件在源码 sidecars 内）。

## 5. 正式构建入口精确参数与门禁（scripts/build_windows_release.ps1，171 行）

必填：-SourceTree -SourceManifestPath -OutputRoot -TargetDir -RuntimeDir -NpmCmd -CargoExe -TauriCmd
可选：-PythonExe -TimeoutSeconds(1..14400,默认600) -SelfTest(validate-only|timeout) -ValidateOnly(switch)
门禁（实测代码）：
- 所有路径须原生绝对 Windows 路径，拒绝 UNC(\\)；SourceManifestPath 须在 SourceTree 之外（含任何嵌套）。
- TargetDir/OutputRoot 不得与 SourceTree 或彼此碰撞/包含；TargetDir 与 OutputRoot 都必须『尚不存在』（已存在即 throw，绝不复用/覆盖）。
- SourceTree 不得含 .git；node_modules 若存在不得为 reparse。
- manifest：schema_version=1，commit 为 40 位小写 hex，files 为数组；逐文件 path 不得以 / \ 盘符开头、不得含 .. 或反斜杠、不得重复；bytes 与 sha256（小写、区分大小写比较）逐文件匹配。
- 必含文件：package.json、package-lock.json、Cargo.toml、crates/noetome-desktop/tauri.conf.json、tauri.install.conf.json、scripts/prepare_windows_installer_payload.ps1、sidecars/pdf_parser/runtime-lock.json。
- 递归枚举 SourceTree 全部文件：未知文件 throw SOURCE_MANIFEST_UNKNOWN_FILE；总数≠manifest.files 数 throw SOURCE_MANIFEST_FILE_COUNT。
- 版本一致：package.json.version == Cargo.toml version == tauri.conf.json.version（否则 PRODUCT_VERSION_MISMATCH）。
- tauri.install.conf.json 的 bundle.resources 键须恰为 '../../target/windows-installer-payload/'（否则 TAURI_PAYLOAD_BINDING）。
- runtime 门禁见 §4；工具须原生绝对路径且为普通文件。
构建计划（真实构建，按序有界执行，每步 TimeoutSeconds）：
1. npm-ci：npm ci --ignore-scripts
2. web-build：npm run web:build
3. cli-build：cargo build -p noetome-cli --release --locked
4. desktop-build：cargo build -p noetome-desktop --release --locked --features custom-protocol
5. payload：scripts/prepare_windows_installer_payload.ps1 -CliBinary <TargetDir>\release\noetome.exe -RuntimeDir <RT> -SourceCommit <manifest.commit> -OutputDir <SourceTree>\target\windows-installer-payload
6. tauri-installer：tauri build --config crates/noetome-desktop/tauri.install.conf.json
- -ValidateOnly：只输出 {status:validated_only, real_build_started:false, steps:[npm-ci,web-build,cli-build,desktop-build,payload,tauri-installer]} 并 exit 0，不建任何目录、不构建。
- 真实构建：设 CARGO_TARGET_DIR=TargetDir，创建 OutputRoot/logs，逐步执行；成功输出 {status:built_not_installed}。NSIS 产物在 <TargetDir>\release\bundle\nsis\Noetome_0.3.0_x64-setup.exe。
- 负例/超时自测：-SelfTest validate-only / timeout（tests/test_windows_release.py 覆盖错误 SHA、缺失文件、嵌套/UNC manifest、已存在 target、超时）。

## 6. 工具链实测（Windows）

- node v24.18.0 @ C:\Program Files\nodejs\node.exe；npm 11.16.0，npm.cmd 存在（C:\Program Files\nodejs\npm.cmd=True）。
- cargo 1.98.1 @ C:\Users\Lyinn\.cargo\bin\cargo.exe。
- tauri.cmd：D:\Noetome\node_modules\.bin\tauri.cmd=True；r5-c45c6be\node_modules\.bin\tauri.cmd=True。
- 锁定 Python（核验器用）：D:\Noetome\.artifacts\b03-t02-python312\Scripts\python.exe = Python 3.12.14（True）。
- b17 runtime python = 3.12.14。r4-toolchain 含 cargo.exe(12724224 B)、nodejs/、node_modules/、app/、bin/。

## 7. 安装与安装核验路径

### 7a. 本地安装（可用，非 CI 门禁）— scripts/install_desktop.ps1
参数：-InstallerPath -InstallDir(默认 %LOCALAPPDATA%\Programs\Noetome) -OutputDir
- 拒绝目标是已存在文件；拒绝『未知既有内容』（需同时有 noetome-desktop.exe + uninstall.exe + HKCU 卸载注册 InstallLocation 匹配）。新目录 Noetome-B19-T03-9760b3a 满足。
- 调 prepare_desktop_installer.ps1 -PassThru（校验普通完整性，拒绝 Low/Untrusted；算 installer SHA256；复制到 OutputDir，默认 %LOCALAPPDATA%\NoetomeBuilds\windows）。
- NSIS 静默安装：Start-Process InstallerPath '/S /D=<InstallDir>'。
- 写证据 desktop-install.json（含 installed exe 路径、SHA256、比对模式）。此即 UI 验收所需 -InstallationReceipt 的来源。

### 7b. 官方安装/卸载 smoke（硬阻塞）— scripts/verify_windows_installation.py（1049 行）
参数：--installer --stage-manifest --manifest-sha256(包外可信 SHA) --evidence-dir --install-dir --pdf-auditor(可选)
- 第 833-841 行门禁：仅当 os.name=='nt' 且 GITHUB_ACTIONS=='true' 且 CI=='true' 才运行；否则 SystemExit('This installation/uninstall smoke runs only on the clean Windows GitHub CI host.')。
- 本机非 GitHub CI → 无法运行。交接『运行官方 verify_windows_installation.py』在本机不可执行，属硬阻塞/文档与实现冲突。
- evidence-dir 与 install-dir 须全新且互不包含。

### 7c. 本地 payload 核验（可用，仅 Windows 门禁）— scripts/verify_windows_installer_payload.py
参数：root(位置) --json --probe-runtime --manifest-sha256 --runtime-tree-manifest --runtime-tree-sha256 --repo(默认 scripts 父目录)
- 门禁仅 os.name=='nt'（第 449 行），无 CI 门禁 → 本机可运行。输出 status/failures/checks/audit_scope/release_eligible；LEGACY_SCOPE 会警告『非发布证据』。
- 既有 c45c6be 审计产物可参考：b19-t03-r5-payload-audit-c45c6be.json、b19-t03-r5-runtime-tree-manifest-c45c6be.json（均为 c45c6be，不能冒充 9760b3a）。

### 7d. 既有安装/安装器（均非 9760b3a，不得冒充）
- C:/Users/Lyinn/AppData/Local/Programs 下：Noetome、Noetome-B16-T03-b548dfee、Noetome-B19-T03-775717a4、Noetome-B19-T03-f283242、Noetome.backup-b06u-t02-20261105。
- f283242 = 提交 f283242c627ba74176ece5000031f729f5170436（test(install): isolate missing PDF runtime and bind NSIS uninstall），早于 9760b3a。其 noetome-desktop.exe=23813120 B、noetome.exe=25353728 B、payload-manifest.json=1155681 B、uninstall.exe=265360 B。
- 已建 NSIS：D:/NoetomeBuilds/b19-t03-r5-target-c45c6be/release/bundle/nsis/Noetome_0.3.0_x64-setup.exe（343250007 B，c45c6be）。r5-output-c45c6be/logs 含全部 6 步日志（c45c6be 曾完整构建）。
- 新安装目录必须新建 Noetome-B19-T03-9760b3a；不得覆盖既有安装/生产 Vault；不得用旧安装 SHA 当新版本。

## 8. UI live 验收精确参数（D:/Noetome/.artifacts/b19-t03/ui）

### invoke-acceptance.ps1（98 行）
必填 5 个：-DesktopExe -InstallRoot -PlaywrightModule -SourceManifest -InstallationReceipt
可选：-SourceCommit -ManifestPath -EvidenceRoot -ProjectParent -ProjectName -ExportParent -ExportName -ExpectedAppVersion(0.3.0) -ExpectedCliVersion(0.3.0) -ExpectedTarget(x86_64-pc-windows-msvc) -ExpectedModel(DeepSeek-Flash) -ExpectedEndpoint(https://ai-ext.diesw.tech/v1/chat/completions) -ExpectedFileVersion -ReadbackPython -LocalDataRoot -MaxPauseDrainMs(180000) -ValidateOnly -LifecycleOnly
- ManifestPath 须在 uiRoot 下，默认 runtime-data\manifest-{stamp}.json。
- 内部硬编码 Enable=$true、InstalledNativeReady=$true、AllowLiveCompile=$true 调 build-manifest.ps1，再 node native-ui-acceptance.cjs <manifest> [--validate-only|--lifecycle-only]。
- 即：调用 invoke-acceptance.ps1 即启用 live 编译；-ValidateOnly 仅做校验不驱动真实 UI。

### 交接示例命令不完整（硬阻塞）
交接给的命令只传 -InstallRoot -LocalDataRoot -EvidenceRoot，缺 4 个必填参数（-DesktopExe -PlaywrightModule -SourceManifest -InstallationReceipt），直接运行会因缺必填参数失败。精确命令见 §10。

### live 模式账本/隔离真相（build-manifest.ps1 实测）
- expected_transport_mode：非 local 即 'live'。live 时 local_data_root=$null、native_relay=$null → -LocalDataRoot 在 live 模式被忽略，不隔离账本。
- live 使用生产预算账本与系统 DPAPI：expected_ledger_state='production_ready'，expected_credential_state='ready'，allowed_credential_envs=['NOETOME_DIESW_API_KEY']，并显式禁止其它 21 个供应商 key 环境变量。
- 生产账本真实存在：C:/Users/Lyinn/AppData/Local/Noetome/model-services/tangmao-deepseek.usage.json(23989 B) + .production.sqlite(471040 B) + .production-authority.json(715 B) 及多个 scan-* 预留/结算快照。名称 tangmao 为历史账本标识，不代表向旧供应商发请求。不得清零/释放旧 unknown 预留。
- 隔离仅体现在：新 InstallRoot、新 EvidenceRoot、新 ProjectParent/ExportParent（默认 uiRoot/runtime-data/projects 与 vaults，新测试目录）。预算账本本身是生产的 → live 验收会触碰真实预算，须严格预算门禁。
- InstallRoot 须含 '\Programs\Noetome-B19-T03-'（install_dir_token），不得为盘根；DesktopExe 须为安装根内 noetome-desktop.exe，FileVersion 匹配 0.3.0；禁止 staged/probe 路径片段（\target\release\、\b17-harness\、\b17-app-、\_probe7z\）。
- 预算门禁（README）：暂停前/后、drain 后、恢复前、终态分别采样；approved 不变、accounted 增量=窗口 settled usage 之和、pending 增量=窗口未结算预留之和、accounted+pending+remaining=approved+overrun 且 overrun=0；窗口外任何 run 事件/账本变化/其它消费者即失败。result.status=passed 需全 checks 通过、pageErrors/consoleErrors 空、独立回读 status=passed/mismatch_total=0。
- 停止条件：第一个真实请求失败 → 保留 HTTP 状态/响应码/预算事件，停止同因重试，先查协议字段兼容性，不自动清 DPAPI/unknown 预留。有真实成功响应后才继续暂停/退出/重开/恢复/导出/双版 Obsidian。

### 凭据与 PDF（已核验，未读明文）
- diesw-deepseek.dpapi：C:/Users/Lyinn/AppData/Local/Noetome/credentials/diesw-deepseek.dpapi，716 B，SHA256=13BEFDF4C87C877A0793354ED0FCDB5A32A752AF6A376CBAACDE006340C88F05（与交接一致）。旧 tangmao-deepseek.dpapi(716 B) 保留未覆盖。仅核文件名/大小/哈希，未解密、未打印明文。
- 固定 PDF 真实路径：D:/同步/生物竞赛/教材/Biochemistry (Berg, Tymoczko, Gatto & Stryer, Internet Archive).pdf（注意是『生物竞赛』，非交接误写的『生理竞赛』）。55663426 B，SHA256=129405D0B3E7ADE5F7DA01A91B99DC738E3B1A9E1ED21BDEE08265044C43C37B，与 build-manifest.ps1 默认 SourceSha256 一致。PhysicalPages=1227，RangeText=34-56。build-manifest 默认 OriginalPdf 用 char 码拼出『生物竞赛』，正确。
- prestate：D:/Noetome/.artifacts/b19-t03/install-prestate.json 存在（build-manifest PRESTATE_MISSING 门禁满足）。
- Playwright：D:/Noetome/.artifacts/b19-t03/ui/runtime/node_modules/playwright=True。

## 9. 硬阻塞清单（进入构建/安装/live 前必须解决）

H1. 无干净 9760b3a 源码快照 + 匹配 SourceManifest。r5-c45c6be 含 node_modules/target（34453 文件 vs manifest 19809），直接作 -SourceTree 必触发 SOURCE_MANIFEST_UNKNOWN_FILE/FILE_COUNT。须新建干净快照并生成 commit=9760b3a 的逐文件 manifest。
H2. 官方 verify_windows_installation.py 被 GITHUB_ACTIONS+CI 门禁锁死，本机非 CI 无法运行。本地安装核验改用 install_desktop.ps1（写 desktop-install.json）+ verify_windows_installer_payload.py（仅 nt 门禁）。交接『运行官方 verify_windows_installation.py』在本机不可执行。
H3. 交接 UI 示例命令缺 4 个必填参数（-DesktopExe -PlaywrightModule -SourceManifest -InstallationReceipt），且 live 模式 -LocalDataRoot 被忽略（local_data_root=null，账本为生产）。须用 §10 完整命令，并明确 live 触碰真实生产预算账本。
H4. runtime 布局冲突：lead 更正的 r4-runtime 为 python.exe 在根、无 python/python.exe，不满足正式构建入口门禁；交接的 b17-payload-runtime-20261118 满足。正式构建 -RuntimeDir 须用 b17（或把 r4-runtime 重组为 python/python.exe 布局 + 匹配 receipt）。请 lead 裁定。

## 10. 可执行命令序列（供构建/安装/live 代理执行；本复核未运行）

占位（均须新建、不得复用既有目录）：
- SRC = D:\NoetomeBuilds\b19-t03-9760b3a-clean（干净源码快照，无 .git/node_modules/target）
- MAN = D:\NoetomeBuilds\b19-t03-9760b3a-source-manifest.json（在 SRC 之外，commit=9760b3aa46ac61ce108e712e1fcb83f20bf2cee3，逐文件 bytes+sha256）
- OUT = D:\NoetomeBuilds\b19-t03-9760b3a-output（须不存在）
- TGT = D:\NoetomeBuilds\b19-t03-9760b3a-target（须不存在）
- RT  = D:\Noetome\.artifacts\b17-payload-runtime-20261118
- NPM = C:\Program Files\nodejs\npm.cmd；CARGO = C:\Users\Lyinn\.cargo\bin\cargo.exe；TAURI = D:\Noetome\node_modules\.bin\tauri.cmd
- PY  = D:\Noetome\.artifacts\b03-t02-python312\Scripts\python.exe
- INSTALL = C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-9760b3a（新建）

步骤 A — 造干净 9760b3a 快照（二选一，均在新目录，禁改旧快照）：
  A1. 复制 r5-c45c6be 到新目录后删除其中 node_modules/ 与 target/（得 19809 个 c45c6be 跟踪文件），再 git apply c45c6be..9760b3a 的 17 文件 diff；或
  A2. 解包 b19-t03-r5-c45c6be.tar 到新目录（先验证解包后恰为 19809 文件、无 node_modules/target/.git），再应用同一 diff。
  随后用 tests/test_windows_release.py 的 manifest_for 同口径生成 MAN：schema_version=1，commit=9760b3a…，files=[{path( posix 相对),bytes,sha256(小写)}]，覆盖 SRC 全部文件且无多余。
  注意：不得使用 b19-t03-diesw-9760b3a-source.tar（交接判定未完成/未验收）。

步骤 B — 正式 ValidateOnly（不构建）：
  powershell -NoProfile -ExecutionPolicy Bypass -File <SRC>\scripts\build_windows_release.ps1 -SourceTree <SRC> -SourceManifestPath <MAN> -OutputRoot <OUT> -TargetDir <TGT> -RuntimeDir <RT> -NpmCmd <NPM> -CargoExe <CARGO> -TauriCmd <TAURI> -ValidateOnly
  期望：status=validated_only，real_build_started=false，steps 含 6 步，exit 0。

步骤 C — 真实有界构建（去掉 -ValidateOnly，可加 -TimeoutSeconds 600）：
  同 B 命令去掉 -ValidateOnly。期望 status=built_not_installed；NSIS 产物 <TGT>\release\bundle\nsis\Noetome_0.3.0_x64-setup.exe；payload receipt 给出 manifest_sha256（包外可信 SHA，留作 D 步 --manifest-sha256）。

步骤 D — 本地 payload 核验（Windows，非 CI）：
  <PY> <repo>\scripts\verify_windows_installer_payload.py <INSTALL 或 payload root> --json --probe-runtime --manifest-sha256 <C 步 receipt 的 manifest_sha256> --repo <repo>
  期望 release_eligible=true、failures=0、非 LEGACY_SCOPE。

步骤 E — 本地安装到新根（非 CI）：
  powershell -NoProfile -ExecutionPolicy Bypass -File <repo>\scripts\install_desktop.ps1 -InstallerPath <TGT>\release\bundle\nsis\Noetome_0.3.0_x64-setup.exe -InstallDir <INSTALL> -OutputDir D:\NoetomeBuilds\b19-t03-9760b3a-install-staging
  产出 desktop-install.json（含 installed exe SHA256/比对模式）→ 作 F/G 步 -InstallationReceipt。
  官方 verify_windows_installation.py 在本机不可用（H2）；如需 CI 级安装/卸载 smoke，须在干净 Windows GitHub CI host 跑，参数 --installer --stage-manifest --manifest-sha256 --evidence-dir<新> --install-dir<新> --pdf-auditor。

步骤 F — UI ValidateOnly（不驱动真实 UI）：
  powershell -NoProfile -ExecutionPolicy Bypass -File D:\Noetome\.artifacts\b19-t03\ui\invoke-acceptance.ps1 -DesktopExe <INSTALL>\noetome-desktop.exe -InstallRoot <INSTALL> -PlaywrightModule D:\Noetome\.artifacts\b19-t03\ui\runtime\node_modules\playwright -SourceManifest <MAN> -InstallationReceipt <desktop-install.json> -SourceCommit 9760b3aa46ac61ce108e712e1fcb83f20bf2cee3 -EvidenceRoot <全新证据目录> -ValidateOnly

步骤 G — UI live 验收（去掉 -ValidateOnly；AllowLiveCompile 内部恒 true）：
  同 F 去掉 -ValidateOnly。live 用系统 DPAPI + 生产账本（tangmao-deepseek.usage.json/.production.sqlite），-LocalDataRoot 在 live 被忽略。固定 PDF 34-56 页、DeepSeek-Flash、endpoint https://ai-ext.diesw.tech/v1/chat/completions。
  第一个真实请求失败即停（保留 HTTP/响应码/预算事件，禁同因重试，禁清 DPAPI/unknown 预留）；有真实成功响应后才继续暂停/退出/重开/恢复/导出/双版 Obsidian。result.status=passed 需全 checks 通过 + 独立回读 mismatch_total=0。

## 11. 漏项 / 未验证（本复核只读，未执行）

- 未运行任何构建/安装/模型请求；ValidateOnly、真实构建、NSIS、安装、payload 核验、UI live 均未执行，不能宣称通过。
- 无现成 9760b3a SourceManifest；§10 步骤 A 的干净快照与 manifest 生成尚未做。
- alpha/beta 缓存不存在（命名缺口）；若任务原意依赖某缓存，需 lead 指明真实路径。
- r4-runtime 与正式入口布局不兼容（H4），待 lead 裁定 runtime 口径。
- 官方安装/卸载 smoke 本机不可跑（H2）；CI 级验收缺口仍在。
- live 触碰生产预算账本，未知预留/历史 scan 快照须保护；本复核未读账本数值、未解密 DPAPI。
- 双版 Obsidian（1.6.7/1.15.1）读取、干净卸载/重装、200 原子/24h 耐久、科学质量均未执行（UI README 列为未验证）。
- B19-T03 账本 committed=blocked，工作树被改为 in_progress（未提交）；本复核不触碰账本，完成判定以真实验收为准。

## 12. 旧任务/用户改动保护

- 工作树须保留的用户改动（git status 实测）：dev-log/DONE.md、STATUS.md、TODO.md、tasks.json；doc/execution/B19-T03_HANDOFF_20261201.md；sidecars/corpus_pdf/worker.py；tests/test_corpus_pdf.py；未跟踪 doc/execution/B19-T03_WSL_CONTINUATION_20261207.md。不得 reset/clean 或混入模型迁移提交。
- 不得覆盖既有安装（Noetome、B16-T03-b548dfee、B19-T03-775717a4、B19-T03-f283242、backup-b06u-t02）与生产 Vault。
- 不得清零/释放生产账本旧 unknown 预留；不得覆盖旧 tangmao-deepseek.dpapi。
- 不恢复 D 盘 R106/R107 修复循环；不回头审查已固定的 relay/NSIS/UI 生命周期，除非新证据指向。
- 旧快照（r5-c45c6be、r4-*）只读参考，新建目录操作，禁改旧快照。

## 13. 工具失败记录

- 两次 run_code 程序因访问 undefined 的 .kind/.stdout 抛 TypeError（我方程序缺陷，非工具拒绝）；重试后全部检查成功取得结果。
- 一次 wsl 调用返回异常对象（[object Object] + sandbox 提示），重试后正常。无持久工具阻塞，无沙箱拒绝，无权限升级请求。
- 所有只读检查（git、Windows 目录/哈希、脚本参数）均完成；未触发构建/安装/网络模型请求。

## 14. 给 lead 的裁定请求

1. runtime 口径：正式构建用 b17-payload-runtime-20261118（满足门禁），还是坚持把 r4-runtime 重组为 python/python.exe 布局？（H4）
2. 安装核验：接受本地 install_desktop.ps1 + verify_windows_installer_payload.py 替代 CI 门禁的 verify_windows_installation.py，还是另安排干净 Windows CI host？（H2）
3. alpha/beta 缓存：本机不存在，是否指其它路径或可忽略？（§2）
4. 确认按 §10 新建干净 9760b3a 快照 + manifest 后再进入构建（H1），UI 用完整 5 必填参数命令（H3）。
