# B19-T03 Ralph 接续状态与执行清单（2026-12-07）

## 当前固定来源与边界

- 总目标仍为持续实现并验收全部原始 PRD、已采纳决策和 FR/NFR/AC；当前仅 B19-T03 的有界小步，不能将局部通过当作整项或全产品完成。
- 权威树 `/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`，当前 HEAD 与远端均为 `f5700d42a08ff20024f612ab76cd5671ba9d9edb`。B19-T03 的真实 dev-log 账本仍为 `in_progress`。
- 保留既有 `crates/noetome-cli/src/production_compile/mod.rs`、`sidecars/corpus_pdf/worker.py`、`tests/test_corpus_pdf.py`、`doc/execution/B19-T03_HANDOFF_20261201.md` 及未跟踪 `preflight_tests.rs`、`B19-T03_WSL_CONTINUATION_20261207.md`，不 reset/clean/checkout。
- 按用户后续指令，不再派发子代理；实现、对抗性边界审核、失败路径、回归风险和验收范围由主代理亲自执行。WSL/Git/普通 Python 使用 bash；只有 Windows 原生 PowerShell 构建及锁定 Windows Python 使用 pwsh。

## 已完成的小步及真实验证

1. 本地 provider 真实回环握手已提交 `d3b0bb9c26f18df31d5203ed0daa66fe895cbcc2` 并推送。历史甲、乙独立审查 PASS；focused 4、桌面 62、格式/差异/账本检查通过。握手限定回环、真实 `GET /v1/models`、连接 2 秒/整体 5 秒、禁代理和重定向、65536 字节上限、精确模型匹配，ready 由生产 BudgetAuthority 决定。未做真实模型调用、Windows 安装或 Obsidian 验收。
2. Windows 构建入口的来源隔离与工具路径修复已提交并推送：
   - `c339ffddb074fca422f71c957e7b06c4766cb390`：主代理负责实现与审核。
   - `7d5921b7292cdf9f117fd09cb2fce757f5e48cbe`：显式原生 `NpmCmd`/`CargoExe`/`TauriCmd`，保留真实模块相对路径。
   - `aef5f96327f0d4a85d14985e4559f898f4999c24`：全文件集合对账，拒绝清单外未知新增文件；PowerShell 5.1 路径兼容。
   - `f5700d42a08ff20024f612ab76cd5671ba9d9edb`：正确读取 Tauri 主配置版本，接受无 `version` 的安装覆盖配置。
   每个上述代码候选均在 Windows 原生 PowerShell 5.1 用锁定 CPython 3.12.14 实际运行 `python -m unittest -v tests.test_windows_release`，7 项通过，包含来源 SHA/缺失/未知新增、嵌套或 UNC manifest、预存 TargetDir、工具 UNC、动态超时及 Job Object 进程树终止/PID 不可复用。
3. 固定提交 `f5700d4` 的真实 Windows `ValidateOnly` 已实际通过：
   - 隔离快照 `D:\NoetomeBuilds\b19-t03-r4-f5700d4`，由该提交的 Git archive 在 Windows Python UTF-8 解包，**19808 个文件、无 `.git`**。
   - 归档 SHA256 `fe72fe840bcdced6597ff1a7829e4e6b80eb1c62f6a8a6aab11deefafe06e586`；外部 manifest `D:\NoetomeBuilds\b19-t03-r4-f5700d4-manifest.json`，SHA256 `14e81941dee25a6b90fdd9ae52e87227605f04b912fe1411055ee7a27f044a66`。
   - 官方运行时 `D:\Noetome\.artifacts\b17-payload-runtime-20261118`：完整回执存在，`python/python.exe` SHA256 `1326cf78aeef6a027dee9fc991cdf275b113a7360e6d7db3c3e196b49fad1b10`；实际运行确认 CPython 3.12.14、pdfplumber 0.11.9、pdfminer.six 20251230。当前提交 runtime-lock SHA256 `6ab5c620ea4bd0dbe048df567909f7f771ec5047038e40651f835e9b53064309`、requirements-lock SHA256 `7deece8e669fcdcfe1ff18e6b4280df876b2b37c4fbc11f58df7100b35333fe7` 与回执一致。
   - 已核验工具 `npm 11.16.0`、`cargo 1.98.1`、`tauri-cli 2.12.4`。Tauri 工具必须保留 `node_modules` 目录层级，不能单拷启动器。
   - 实际回执 `status=validated_only`、`source_commit=f5700d42a08ff20024f612ab76cd5671ba9d9edb`、`source_files=19808`、`product_version=0.3.0`、`real_build_started=false`；OutputRoot/TargetDir/PayloadDir 均未创建。

## 当前执行清单：隔离 npm 与真实 Web 构建

- 仅推进 `f5700d4` 同一固定快照的 `npm ci --ignore-scripts` 和 `npm run web:build`，使用独立 `D:\NoetomeBuilds\b19-t03-r4-output` 日志，不复用权威树符号链接。
- 每步使用进程级超时及 Job Object；失败保留日志、非零退出、未运行项，不能把旧 D 盘脚本或离线 fake 测试当真实构建证据。
- 第一次有界启动脚本在当前 .NET 因 `ProcessStartInfo.UseNewEnvironment` 不存在而于子进程创建前失败；第二次 `Start-Process` 因 `NO_PROXY`/`no_proxy` 大小写重复环境键失败；均未创建 `node_modules`、未运行 npm/Rust/安装器。保留日志，按正式入口先清除大小写代理变量，再以 `Start-Process` + `TextInvokeJob` 重跑，不把失败当构建通过。
- Web 构建已真实通过：`npm ci --ignore-scripts` 安装 30 个包；`npm run web:build` 完成 TypeScript 检查及 Vite，生成 `index.html`、24.38 kB CSS、402.18 kB JS。回执 `D:\NoetomeBuilds\b19-t03-r4-output\web-build-receipt.json` 固定 `f5700d4`，`rust_started=false`、`installer_started=false`；日志位于同一输出目录 `logs/`。
- 下一小步是独立 CARGO_TARGET_DIR 的 Rust CLI/desktop 编译。编译、payload、安装器、真实模型、安装/恢复和双版 Obsidian 均未验收，不提前宣称。

## 本轮真实编译进展与预检接口修复

- 固定 `f5700d4` 的 Web 构建已真实通过：`npm ci --ignore-scripts` added 30 packages、0 vulnerabilities，`npm run web:build` 的 tsc noEmit 与 Vite 8.3.5 均成功；证据在 `D:\NoetomeBuilds\b19-t03-r4-output\logs` 和 `web-build-receipt.json`。
- 固定 `f5700d4` 的 CLI 真实 Windows release 构建已通过：`noetome.exe` 25,353,216 B、SHA256 `b17749d22be04244ea89fc9aa7e2e38a40d7434a0e675701f5acddc7724`。
- 同提交桌面构建实际失败 `BUILD_STEP_FAILED:desktop-build exit=101`，没有桌面二进制、没有安装器：`workbench.rs` 调用 `production_compile::preflight_run_launch`，但该交接函数及测试未纳入固定提交，报 `E0425 cannot find function preflight_run_launch`。没有掩盖或改写失败。
- 保留并审核原有预检实现和 `preflight_tests.rs`，5 项预检测试（无效配置/不可用账本/未知 run 均不绑定、lease 中断识别、同一配置）通过；桌面 62 项测试、cargo check --workspace、fmt/diff/devlog 通过。仅将这两个文件提交并推送为 `b6e73bc132f1c8bcbea45a86565d811db6589096`。
- 新 `b6e73bc` 干净快照 19809 文件、manifest SHA256 `a7b051b967fdd813dd4ce460761b4f26cf6bac03facb45ae0de8642439127c62`，真实 ValidateOnly 通过。其后同一快照的 Web/Rust 重编译已启动，独立输出 `D:\NoetomeBuilds\b19-t03-r4-output-b6e73bc` 和 target；不得复用旧 CLI SHA 作为新提交桌面或 CLI 指纹。
- 新提交的 Web 与真实 Windows release Rust 构建均已通过：`noetome.exe` 25,353,728 B、SHA256 `54649325432d374d811758e643a73aa530ef3413187235f7276a3cd222202265`；`noetome-desktop.exe` 23,813,120 B、SHA256 `f27d974ba50ae06ba71107aae9f6baa6fb1337674878efc7e96fed3c24dfaf48`。CLI 实际 `noetome --version` 输出 `noetome 0.3.0`，回执 `rust-build-receipt.json` 明确 `payload_started=false`、`installer_started=false`。随后才单独启动官方 payload/Tauri 安装器步骤。

- 官方 payload 首次真实运行 exit1，Tauri 未启动：新源码快照的 `target` 尚不存在，`prepare_windows_installer_payload.ps1` 内嵌驱动在 `out.mkdir()` 前遍历祖先并 `lstat`，触发 `FileNotFoundError`。已最小调整为先创建缺失父目录、仍拒绝已存在最终 payload；新增覆盖保护负例，Windows 原生 8 项测试及既有 payload 审计 38 项通过。旧 `b6e73bc` 快照的失败保留，只有新固定提交重跑成功才算通过。

- `2a07e7b` 的真实 payload 已成功生成：4381 文件、138,329,918 B、manifest SHA256 `8550324dd6db1a7044108bc90a9493bba41881f957a7c3d13ff56c3321fc213e`，CLI SHA 与真实编译一致。官方 payload 不生成桌面二进制；另行从已核验的同一产品/配置构建复制 `noetome-desktop.exe` 至 `app/noetome-desktop.exe`，SHA256 `f27d974ba50ae06ba71107aae9f6baa6fb1337674878efc7e96fed3c24dfaf48`，单独保存 `desktop-addition.json`，不篡改官方清单。
- 首次 Tauri 真实调用因新快照无 `node_modules` 而在 `beforeBuildCommand` 的 TypeScript 检查失败，尚无安装器。先执行锁定 `npm ci --ignore-scripts` 并保留真实 Web 构建，不用 `--no-bundle` 或跳过类型检查冒充安装器。

## 真实安装器与当前安装验收边界

- 固定 `2a07e7b83f0b53b2be24a90ddcfa0bd143e4071c` 的 payload 父目录修复已推送，真实官方 payload 4381 文件/138,329,918 B，manifest SHA256 `8550324dd6db1a7044108bc90a9493bba41881f957a7c3d13ff56c3321fc213e`。额外 `app/noetome-desktop.exe` 的输入与 SHA 另记 `D:\NoetomeBuilds\b19-t03-r4-output-2a07e7b\desktop-addition.json`，不把该附加步骤冒充完整 release audit。
- 真实 Tauri 构建遇到 WebView2 `Peer disconnected`，锁定源码证明 HEAD 先计算 GUID；通过本机已核验 Clash 代理重试后下载 294,666,976 B WebView2，SHA256 `e5b687c6ac28691e4d367f2f697e702f387cac7d41c3eacb28a81af1661ad81b`、Microsoft 签名有效。旧缓存 SHA `d3cbe8fe…` 未冒充当前下载。
- 真实 NSIS `Noetome_0.3.0_x64-setup.exe` 已生成，349,361,361 B、SHA256 `df2c31d62b3ffe4d6abe7b18bf4c1f25c06f90d0618edca53556a04c6a724a90`，Tauri exit0。安装器未进行代码签名，不能称为已签名发布。
- Tauri 后桌面二进制必须重新固定：`noetome-desktop.exe` 23,813,120 B、SHA256 `2c75afce92020da52dc4dc42815db67a6d5f90df5f49d72f39ae13eeecb49e07`，不得沿用打包前 SHA `f27d974b…`。
- 官方 payload 审计此前 `release_eligible=false`：自建 runtime-tree 不是固定 v1 shape，附加桌面不在官方 manifest，probe 未运行；已生成固定 v1 runtime tree（4323 文件/112,310,522 B/tree SHA `df822101…`），但须用正确参数重跑，尚未宣称 payload release 通过。
- 本机存在旧 B19 测试安装 `Noetome-B19-T03-775717a4`，因此当前验收是隔离新安装根 + 保留旧安装/注册备份，**不是干净用户目录**。新安装/卸载/重装只针对本轮新安装器，真实模型与 Obsidian 仍未开始。
- 旧 NSIS 已实际安装到 `D:\NoetomeBuilds\b19-t03-install`，但官方 `verify_payload` 拒绝 `app/noetome-desktop.exe`。根目录已有主程序，Tauri 把完整 payload 放入 `app/`，桌面却按 exe 同级寻找运行时。该次安装失败已保留，不能作为安装验收通过。
- 2026-12-07 用户恢复多子代理协作，规则已提交并推送为 `e28314ca9e6f5df05851cc7b0f096372da44e731`。当前 `task-9` 由实现子代理修复 NSIS 根目录映射；`task-10` 独立审查初次因 `active child limit: 3` 未能启动。已分别停止两个旧 Ralph 子会话，未停止主会话或当前实现者，并尝试复用既有 `windows-final-a` 审查会话，但消息仍被活动名额限制拒绝；停止操作后的工具容量尚未释放，实际独立结论未交付前不能算 PASS。
- 本轮共享任务：实现仅写 Tauri 安装资源映射、对应审计/测试和安装合同；独立审查只读核对锁定 Tauri 源码和桌面寻址。主代理负责状态文档、最终差异复核、真实重建和后续安装/卸载重装，不把静态测试或代理启动当作产品验收。

### 当前执行清单

1. 实现子代理 `task-9` 已完成：资源目标 `"."`、嵌套路径和非法目标负例，冻结清单真实重生成；主代理复跑 WSL/Windows 桌面 44 项、实际审计 122 项及 Windows 发布 focused 8 项均通过。
2. `task-11` 已由 `windows-final-a` 独立静态/聚焦审查 PASS：Windows 原生桌面 34 项与安装核验 19 项通过；WSL 安装核验仍有 Windows Interop 环境失败，不计为通过。`task-10` 的 `layout-resource-fix` 审查会话 SERVER 503，后补交静态源码 PASS，未作为任务完成凭证。`task-12` 已由 `windows-release-audit-a` 替换独立复核 PASS：接受最终合同 SHA `625f06415790485ed6e1d9dbc3d12c2689afeda90c0b34782554b1004aff0970` 与冻结 SHA `b24199c0204c9c88424743ff1c880ea44f8b529616dfeffc4c9b4c37f5ddef01`，原生 Windows 52 项通过、审计 122 项无失败。以上是源码/官方模板与聚焦测试审查，不是新安装器、运行时、模型或 Obsidian 验收。
3. 主代理在通过审查后只提交布局相关文件，生成新固定快照与 SourceManifest，运行真实 Windows ValidateOnly 和完整构建。旧 `2a07e7b` 安装器及隔离安装不作为新候选证据。
4. 2026-12-07 22:35 主代理一次额外 Windows 复跑误用旧 `D:\NoetomeBuilds\b19-t03-r4-2a07e7b` 快照，桌面审计因旧合同/prepare 冻结漂移出现 6 failures；该结果明确不作新候选证据。后续只在新提交快照原生执行全部 Windows focused 测试，不以旧快照失败替代当前结果。
4. 新安装器在全新隔离根完成官方 payload/PE/快捷方式/卸载重装检查；不是干净用户目录，真实模型和 Obsidian 仍未验收。

## 已知失败和未完成边界

- `cargo test --workspace` 有界 60 秒退出 124，未通过；WSL Python 3.10 不满足 PDF worker 3.12.14，排除 PDF 后仍有 knowledge conflicts 序列化错误。不能宣称全量 Rust/Python 通过。
- 先前跨盘逐文件导出超时；Windows `tar.exe` 解包中文路径失败。后续统一 WSL 原生归档、一次复制、Windows Python UTF-8 解包，并以全文件集合对账拒绝残留。
- 当前 B19-T03 尚未完成一致导出、真实模型、同源安装版章节闭环、暂停/恢复、安装卸载重装或最低支持/当前稳定 Obsidian 阅读验收。真实 Web、CLI、桌面、payload 和旧布局 NSIS 已生成；旧布局真实隔离安装未通过，未运行真实模型或真实 Vault。
- 布局修复期间运行 WSL `python3 -m unittest -v tests.test_verify_windows_installation`：18 项通过，1 项 `test_real_powershell_shortcut_boundary` 失败，`FileNotFoundError: /tmp/.../evidence/native-shortcuts.stdout.log`。该测试需要 `NOETOME_INSTALLATION_TEST_EVIDENCE` 指向新证据目录并调用原生 PowerShell；当前环境未满足，不能计为通过，未放宽白名单。
