# B19-T03 diesw 接续状态与执行清单（2026-12-08）

## 当前真实状态

- 权威树：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`。任务账本 B19-T03 已从旧供应商凭据阻塞恢复为 `in_progress`；历史 403 失败 run、unknown 预留和未提交 PDF 三件改动均保留。
- 本轮目标：构建 diesw 同源 Windows 安装版，在全新项目/run 中验证真实模型、暂停/退出恢复、查询与同快照导出，再做双版 Obsidian 阅读和安装生命周期验收。当前没有真实模型成功，也没有 B19-T03 完成结论。

## 构建与安装实测更新（18:25）

- 第二轮固定源 `D:/NoetomeBuilds/b19-t03-diesw-source-v2-9760b3a` 已完成 npm-ci、Web、CLI、桌面、载荷和 NSIS。安装器为 `D:/NoetomeBuilds/b19-t03-diesw-target-v2-9760b3a/release/bundle/nsis/Noetome_0.3.0_x64-setup.exe`，SHA256 `560faa489196b7e89454a50272569fc99bab8f6fc82056a263d6e30093870133`。首轮自建运行时 receipt 缺 `archive_sha256`，已保留失败，未生成安装器；第二轮用官方完整运行时副本 `b19-t03-diesw-runtime-v2`。
- 载荷 `payload-manifest.json` SHA256=`833e9e87501643dd025472aa16c1a15588e60f82d8d1a4b9e23564250186fe3e`，4,381 文件/138,325,817 B。以 runtime-tree SHA256=`08c78dff47e7597c253cf6ffeb9b9c08de78c891011fcb88024cddd489fa2c0d` 核验为 `release`、0 failure/0 warning，原生探针通过。
- 已安装至全新 `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-9760b3a`；安装退出码 0，桌面 SHA256=`d0541e791803915b7e48e117fa2bbf485514c61faa898c3ef7d54384fd3b1017`。回执 `D:/NoetomeBuilds/b19-t03-diesw-installer-source-v2/.artifacts/desktop-install.json`，快捷方式和注册表匹配。安装根检查 `D:/Noetome/.artifacts/b19-t03/ui/prestate-diesw-9760b3a.json` 已核对 payload、卸载器和 PE 清单。
- diesw 补全独立审查 task-6 仍在进行。主代理 focused Rust 30、Python 57 通过，桌面审计 122 通过；Windows 原生凭据脚本超时、发布测试因无可用临时目录报 7 errors，均不冒充通过。
- UI 预检采用真实安装清单与生产 DPAPI，尚未发模型请求。入口 `D:/Noetome/.artifacts/b19-t03/ui/invoke-acceptance-winps51.ps1` 只把原 build/preflight 脚本无改动转成 UTF-8 BOM，以修复 Windows PowerShell 5.1 误读；原始脚本不改。
- 主代理：仅派发、整合、验收、记录。所有执行与独立审查均显式指定 `qoder/Qwen4-Max`、`reasoning_effort=max`；不调用 OpenViking/记忆工具。

## 已完成的独立审查

1. `doc/validation/assets/B19-T03-diesw-protocol-review-20261208.md`：compile 的 diesw 端点、模型、严格 JSON 与 fail-closed 预算通过；发现 text-api/scan Rust 旧 pin 死锁、冻结哈希漂移和测试矛盾。
2. `doc/validation/assets/B19-T03-diesw-source-isolation-review-20261208.md`：r5-c45c6be 才是安装器修复基线；用户 worker.py/test_corpus_pdf.py/handoff 改动不得进入本构建。0296708 的 workbench 测试回退不属于 9760b3a 构建。
3. `doc/validation/assets/B19-T03-diesw-build-preflight-20261208.md`：实际构建路径、锁定 runtime、必填 UI 参数和本地安装核验方案。

## 固定构建来源

- 产品提交：`9760b3aa46ac61ce108e712e1fcb83f20bf2cee3`，而非包含交接修订的 HEAD。
- 源码：`D:/NoetomeBuilds/b19-t03-diesw-clean-9760b3a`，固定提交的 19,811 文件；`D:/NoetomeBuilds/b19-t03-diesw-9760b3a-manifest.json`。
- 历史 r5 目录包含依赖/缓存及未提交生成物，不能直接作为 SourceTree。最终树只保留提交白名单，关键迁移与账本字节已复核。
- 锁定运行时：`D:/NoetomeBuilds/b19-t03-diesw-runtime/python/python.exe`，实际导入 Python 3.12.14、pdfplumber 0.11.9、pdfminer 20251230。
- 正式 `build_windows_release.ps1 -ValidateOnly` 已通过：版本 0.3.0、六步计划、全部 manifest 哈希、运行时均通过，`real_build_started=false`。真实构建后台进行，Web 类型检查与打包已通过，CLI 正在原生 release 编译。

## 当前并行执行

### task-5 / provider-completion / diesw-completion

- 只修复 `extraction_api_config.rs`、`scan_api.rs` 的 diesw chat 校验及必要的测试/夹具、`verify_scan_formula.py`、`packaging-frozen.json` 对 compile helper 的真实哈希。
- `https://ai-ext.diesw.tech/v1/chat/completions`、`DeepSeek-Flash`、`NOETOME_DIESW_API_KEY`；保留历史 ledger 名、请求策略、严格 JSON、旧 run 配置与 unknown 预留。
- legacy responses 未经验证，不扩展支持。
- 完成后运行 focused Rust/Python 检查，由另一名独立审查者复核所有改动和剩余风险，再提交、推送并生成新的固定构建。

### build / 主代理实际验收

1. 收集正在运行的 9760b3a 构建的真实六步回执、二进制、payload 和 NSIS；失败保留原日志。
2. 通过正式安装脚本安装到全新 `Noetome-B19-T03-9760b3a` 根，运行本机可用的 payload/PE/runtime/快捷方式核验。CI-only `verify_windows_installation.py` 不可在本机冒充通过。
3. 以五个必填参数运行真实 UI：DesktopExe、InstallRoot、PlaywrightModule、SourceManifest、InstallationReceipt；另设全新 EvidenceRoot/ProjectParent/ExportParent。live 模式使用系统 DPAPI 与生产预算，不能传隔离 LocalDataRoot 或本地 relay。
4. 新 run 第一个真实失败即保留 HTTP/响应码/预算事件并停止同因重试；不点击旧失败 run 的重试，不释放 unknown 预算。
5. 真实成功后才继续暂停、进程退出、重开恢复、查询、同快照导出与异常文件拒绝。
6. 对导出运行独立审计，Obsidian 1.6.7 与核实的稳定版实读本章；使用新隔离根执行卸载、重装并核对证据。
7. 根据 task-5 复审结论决定是否还需要最终补全提交的重构建；不得把 9760b3a 或局部 compile 通过扩大为全部 diesw live 路径验收。

## 收尾硬门槛

- 实现与独立对抗性审查通过后才提交；Git 小步提交、实际检查、推送核对，不提交已有 PDF 工作区改动。
- `dev-log/tasks.json` 通过 `scripts/devlog.py` 维护；真实阻塞用 block，完成需真实验收，不能仅凭构建/文件存在/代理自述。
- 不宣称科学正确率、24 小时、完整全仓测试、全部 PRD 或生产 Vault 验收。
