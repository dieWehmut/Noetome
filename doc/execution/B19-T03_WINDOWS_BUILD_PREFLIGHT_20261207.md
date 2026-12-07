# B19-T03 Windows 正式构建前置清单（2026-12-07）

## 范围与当前事实

- 本小步是发布入口的来源绑定、隔离构建和进程级超时，不是完整安装验收。总目标继续是全部原始 PRD/决策/FR/NFR/AC；当前 B19-T03 仍 `in_progress`，不能凭本清单标记完成。
- 权威树 `/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`，当前 HEAD `d3b0bb9c26f18df31d5203ed0daa66fe895cbcc2`。本地 provider 小步已由甲、乙独立 PASS 并推送到远端；仍有 PDF、runner、AGENTS、旧交接等未提交改动，必须保留。
- 正式产品实现只能在权威树；D 盘只保留旧证据与隔离 Windows 产物。禁止恢复 R107/R106 的重复脚本修复循环。

## 已核验的正式入口

- `package.json`：`web:build` = `web:check` + Vite，`desktop:build` = `tauri build --config crates/noetome-desktop/tauri.conf.json`；Node 要求 >=22.12.0，CLI 锁定 2.12.4。
- `crates/noetome-desktop/tauri.install.conf.json` 以 `bundle.resources` 包含 `../../target/windows-installer-payload/`，输出只由 Tauri 生成。
- `scripts/prepare_windows_installer_payload.ps1` 需要明确 `CliBinary`、锁定 `RuntimeDir`、40 位 `SourceCommit`；输出目录必须新建，拒绝链接/重解析点，生成逐文件 manifest 与 SHA256。
- `scripts/prepare_windows_runtime.ps1` 和 `scripts/install_desktop.ps1` 是已有锁定运行时与安装入口。不得创建已有安装目录或写生产 Vault。

## 当前 Windows 实测前置

- Node v24.18.0、npm 11.16.0、Rust/Cargo 1.98.1 可执行；VS2022 BuildTools 和 `vcvars64.bat` 存在。
- `cargo tauri` 不存在；已有隔离依赖 `D:\Noetome\node_modules\.bin\tauri.cmd` 在 `D:\Noetome` 工作目录下实测 `tauri-cli 2.12.4`。这不是可任意隐式复用的构建来源。
- 锁定 Windows 解释器 `D:\Noetome\.artifacts\b03-t02-python312\Scripts\python.exe` 实测 CPython 3.12.14、pdfplumber 0.11.9、pdfminer.six 20251230。
- 权威树 `node_modules` 是指向 `/home/lyinn/project/Noetome/node_modules` 的符号链接，且 Windows 下无 `.bin/tauri.cmd`；隔离快照须按锁文件独立准备依赖并核验 CLI，不依赖该链接。

## 旧候选的精确边界

- `D:\Noetome\.artifacts\b19-t03\release\build-release.ps1` 当前 123982 B，SHA256 `5f484206ed4cf3d6abcc79ae27f76d4d9ca25d3e978dc9f62cf5e4fd0e89fc59`。
- `r92-chain/build-release.ps1` 166242 B，SHA256 `985afab99c549e379e79b5e8d4985257d13358707b615bdc10ab106fefe61297`。
- `r107-c1-c4/build-release.ps1` 180947 B，SHA256 `e0bfb97b77baae57fc31ab3b1d05f85df27f99995c011728999a578b3a1e75ad`。
- 它们均非正式产品入口，不得把其自测/历史 SHA 冒充主代理审核或真实构建。可读取其 ValidateOnly、来源清单、有界命令和产物指纹设计，不能复制后无界返修。

## 最小小步实现与验收

1. 在权威树提供一个正式 Windows 构建入口及聚焦测试，不修改旧 D 盘脚本。入口应显式接受隔离 `SourceTree`、`SourceManifestPath`、`OutputRoot`、Windows 原生 `TargetDir`、已核验 `RuntimeDir` 与可选 `ToolDir`。
2. 默认先 `-ValidateOnly`：验证源码清单、commit/tree 绑定、脚本与工具版本、版本一致性、Windows 路径与输出不碰撞、锁定运行时。不得用 `-AllowDirty` 绕过来源绑定。
3. 构建顺序：按 `package-lock.json` 独立 `npm ci`；`npm run web:build`；`cargo build -p noetome-cli --release --locked`；`cargo build -p noetome-desktop --release --locked --features custom-protocol`；既有 payload 脚本；Tauri install config 打包。`CARGO_TARGET_DIR` 必须为 Windows 原生路径，不能使用 Linux target 或链接到权威树。
4. 每个外部子进程有截止时间和退出码，超时终止其拥有的进程树；失败保留日志、输入清单、当前命令和产物 SHA，不无限重试。超时与取消不能用 `WaitForExit()` 无参等待替代。
5. 正向最小测试：合成 manifest 与隔离 fixture 在 `-ValidateOnly` 下得到一致计划，不调用真实构建。独立负例：至少错误来源指纹或缺失来源文件必须非零失败，不得产生安装器/就绪声明；另核一个进程超时负例。
6. 固定产品脚本与测试 SHA 后由主代理亲自完成来源、路径、动态负例和超时审核；历史独立审查仅作为补充证据。审核后才运行真实 Windows `-ValidateOnly`，再启动有界真实构建。真实构建成功不等于安装、恢复、模型或双版 Obsidian 通过。

## 已知未通过

- `timeout 60 cargo test --workspace` 已出现 PDF/sidecar FAILED，exit 124；WSL Python 3.10 不满足锁定 PDF 运行时，排除 PDF 后另有知识冲突序列化错误。详见已提交的 `B19-T03_RALPH_STATUS_20261207.md`，不得声称全量 Python/Rust 通过。
- 本轮尚未真正编译 Windows 桌面、生成新安装器或操作安装/恢复/模型/Obsidian。

## 本轮交付与接续点

- 本清单由主代理按实际字节和 Windows 命令输出核验，SHA256 `589cebe0b9128c1ad4aea306fa6f69204e1366cf4fe6c24592bbd7686725587e`（追加本段前的版本）。这是前置清单，不是代码审查或真实验收。
- `windows-build-preflight` 只读代理未在 bounded 请求内交付，已发送立即停止探索的请求；没有报告就不计 PASS，不等待其反复探索。
- 最小实现范围：`scripts/build_windows_release.ps1` 与 `tests/test_windows_release.py`。必须复用已有 payload 脚本，固定 SourceManifest 来源绑定、独立 npm 依赖、Windows 原生 TargetDir、每步超时和日志；先通过 ValidateOnly 正向、错误来源指纹负例、进程超时负例，再由主代理审核。
- 后续接续：上述两个文件已形成固定候选，脚本 SHA256 `71a8480bde0bafededf4061fdb0842c9f11709247966e1a08849c94976baac94`、测试 SHA256 `bafad466b32b0ae9fb7eb47e873ae2ca19d39979ee4c1581cb569ec401ae7d29`，尚未提交。主代理与历史独立甲均实跑 Windows 原生 focused 7 passed，历史甲审 PASS；无第二独立结论不是产品失败，现由主代理完成动态审核。
- 2026-12-07 用户明确取消子代理流程：后续实现、验证和全部审核由主代理完成，不再派发。仍禁止恢复旧 D 盘 R107/R106 修复循环；全树 ValidateOnly、真实构建、安装、恢复、模型和 Obsidian 均未验收。
