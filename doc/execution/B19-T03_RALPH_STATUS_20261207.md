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

## 已知失败和未完成边界

- `cargo test --workspace` 有界 60 秒退出 124，未通过；WSL Python 3.10 不满足 PDF worker 3.12.14，排除 PDF 后仍有 knowledge conflicts 序列化错误。不能宣称全量 Rust/Python 通过。
- 先前跨盘逐文件导出超时；Windows `tar.exe` 解包中文路径失败。后续统一 WSL 原生归档、一次复制、Windows Python UTF-8 解包，并以全文件集合对账拒绝残留。
- 当前 B19-T03 尚未完成一致导出、真实模型、同源安装版章节闭环、暂停/恢复、安装卸载重装或最低支持/当前稳定 Obsidian 阅读验收。真实构建、安装器指纹和真实 Vault 尚未开始。
