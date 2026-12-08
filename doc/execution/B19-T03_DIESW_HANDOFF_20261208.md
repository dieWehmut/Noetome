# B19-T03 diesw 凭据迁移与高效接续（2026-12-08）

## 目标与真实边界

- 总目标仍是实现并验收 Noetome 全部原始 PRD/DECISIONS/FR/NFR/AC；当前仅完成用户指定的 diesw 凭据迁移小步。B19-T03 在账本中为 `blocked`，不可标记完成。
- 产品权威树：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`。diesw 产品提交 `9760b3aa46ac61ce108e712e1fcb83f20bf2cee3`（已推送）；交接与无关 local 测试断言回退提交 `02967080ce13eb7b0e2ac34270cec11dc6674f58`（已推送）。
- 既有用户改动 `doc/execution/B19-T03_HANDOFF_20261201.md`、`sidecars/corpus_pdf/worker.py`、`tests/test_corpus_pdf.py` 和未跟踪 `doc/execution/B19-T03_WSL_CONTINUATION_20261207.md` 必须保留；不得 reset/clean 或混入模型迁移提交。
- 本轮没有使用子代理，全部实现与审核由主代理完成。

## 已完成

1. 从当前 DSH 的 `desktop` profile 确认 diesw 非敏感配置：base URL `https://ai-ext.diesw.tech/v1`，用户指定模型 `DeepSeek-Flash`；当前会话自身模型其实是 `Kimi-K3.1-Pro`，不要把两者混淆。
2. 生产编译绑定改为 `https://ai-ext.diesw.tech/v1/chat/completions` + `DeepSeek-Flash` + `NOETOME_DIESW_API_KEY`。DPAPI 新文件名为 `diesw-deepseek.dpapi`。
3. 已从 `C:/Users/Lyinn/.dsh/.credentials.yaml` 的 `DIESW_API_KEY` 字段经现有 `set_text_api_credential.ps1 -FromEnvironment` 导入 Windows CurrentUser DPAPI：
   - 路径：`C:/Users/Lyinn/AppData/Local/Noetome/credentials/diesw-deepseek.dpapi`
   - 716 B；SHA256 `13befdf4c87c877a0793354ed0fcdb5a32a752af6a376cbaacde006340c88f05`。
   - 已实际 ConvertTo-SecureString 解密成功；未打印/保存明文，未修改 DSH provider/profile，未覆盖旧 `tangmao-deepseek.dpapi`。
4. 为保留旧历史证据，继续使用 `model-services/tangmao-deepseek.usage.json` 及其 SQLite 事件库；该名称是历史账本标识，不代表仍向旧供应商发请求。不要清零或释放旧的 unknown 预留。
5. 同步修改生产 CLI/桌面 provider、编译与旧文本提取 credential helpers、`text_model_profile.ps1`、环境清理以及合成测试变量；D 盘 UI 验收工具也改为 diesw 默认值和 `NOETOME_DIESW_API_KEY`，DPAPI 默认新文件名。
6. 实跑通过：`cargo fmt --all --check`、CLI provider focused 2、桌面 62、`git diff --check`；Windows `tests.test_windows_release` 8 项；`check_compile_credential.ps1` 合成子进程/清理负例通过。

## 尚未完成，不能宣称通过

- **尚未构建或安装 diesw 新二进制**。`C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-f283242` 仍是旧供应商安装版，不能直接继续模型验收。
- 没有用 diesw 发出任何真实模型请求；因此未证明端点支持产品严格 JSON schema、`thinking/reasoning_effort/enable_thinking` 字段或响应解析。只验证了 DSH 配置和本地 DPAPI/helper。
- 真实旧 run `6a289e91-f8cf-42f9-a8a2-1995ce563c40` 五次 HTTP 403 `GROUP_DELETED`，失败前缀和 pending 必须保留。证据：`D:/Noetome/.artifacts/b19-t03/ui/evidence/installed-20261208-033837` 与 `doc/execution/B19-T03_REAL_MODEL_EVIDENCE_20261208.md`。
- `production_compile/mod.rs::preflight_run_launch` 读取持久化的 `config_json` 并将 model/endpoint 强制写回请求。**不能在旧 run 点“重试失败片段”来切换 diesw**；必须用新二进制、新项目/新 run 创建新编译。
- 真实 diesw 编译、暂停/退出恢复、同快照导出、Obsidian 1.6.7/1.15.1、科学质量、旧 B16 全树恢复均未验收。

## 新会话只做下一步，不重复考古

### 首选构建路径

优先在 Windows 上复用既有干净提交快照及构建缓存，应用 `c45c6be..9760b3a` 的真实 diff 后，用正式 `scripts/build_windows_release.ps1` 校验完整 manifest；不要重新等待全仓导出。既有已验证构建快照为 `D:/NoetomeBuilds/b19-t03-r4-2a07e7b`，工具链在 `D:/NoetomeBuilds/b19-t03-r4-toolchain`；在新目录复制后应用 diff，禁止覆盖旧快照，且正式入口会重新校验完整 manifest。

1. WSL/Git/普通 Python 用 bash；原生 PowerShell 仅用于 Windows 构建、DPAPI 和锁定 Python。文件读取用 read，不反复 grep 大证据树。
2. 固定提交 `9760b3a`，逐文件 SourceManifest + 新 TargetDir/OutputRoot；先 `-ValidateOnly`，再构建 Web、CLI、桌面、payload 和 NSIS。锁定 runtime 为 `D:/Noetome/.artifacts/b17-payload-runtime-20261118`，其 `python/python.exe` 为 CPython 3.12.14，pdfplumber 0.11.9，pdfminer.six 20251230。
3. 新安装目录必须新建，例如 `Noetome-B19-T03-9760b3a`；不要覆盖现有安装或生产 Vault。运行官方 `verify_windows_installation.py`，不能用旧安装 SHA 充当新版本。
4. 直接用真实 UI 的标准入口，新 `LocalDataRoot`、新 `EvidenceRoot`、同一固定 PDF 34–56 页和 diesw `DeepSeek-Flash`：

```powershell
& D:/Noetome/.artifacts/b19-t03/ui/invoke-acceptance.ps1 `
  -InstallRoot <新安装根> `
  -LocalDataRoot <全新隔离目录> `
  -EvidenceRoot <全新证据目录>
```

- 真实 manifest 默认 endpoint/model 已同步为 diesw；不需要 LocalDataRoot 的模型 profile 替换，也不要传 `Qwen4-Max`。live 模式使用系统 DPAPI 与真实预算账本，不启用本地 relay 或测试上游。
- 第一个真实请求若失败，保留 HTTP 状态/响应码/预算事件，停止同因重试；先检查协议字段兼容性，不要自动清空 DPAPI 或 unknown 预留。
- 新 run 有真实成功响应后，才继续 UI 暂停、进程退出、重开、恢复、导出与双版 Obsidian。不要导入同一 PDF 多次只为重复通过预检。

### 不要走旧路

- 不恢复 D 盘 R106/R107 修复循环；不回头审查已经固定的 relay、NSIS、UI 生命周期，除非新证据指向它。
- 不运行无界全量测试或全仓打包来替代当前真实模型闭环。
- 固定提交全仓有 `3032601621` B 跟踪内容，含大量历史验证附件。本轮 git archive 遇到该体积，两次 xz 超时并已终止；`D:/NoetomeBuilds/b19-t03-diesw-9760b3a-source.tar*` 是未完成/未验收的中间产物，不得使用或继续等待。新会话应用小 diff 到已验证的 Windows 快照，比再次导出整仓更高效。
- 不把离线 fixture、CLI/桌面定向测试、DPAPI 解密或凭据文件存在当作真实模型成功。

## 审核记录

- diesw 关键文件：`crates/noetome-cli/src/production_compile/provider.rs`、`crates/noetome-desktop/src/workbench.rs`、`scripts/invoke_compile_credential.ps1`、`scripts/invoke_text_api_credential.ps1`、`scripts/invoke_scan_api_credential.ps1`、`scripts/text_model_profile.ps1`。
- 保留 `CompileConfig`、既有 request_strategy 和 run config hash；没有为了换供应商而篡改旧 run 或放宽 validate_config。
- 旧文本/扫描 helper 的端点、模型和 env 变量同步，历史 strategy/ledger 名称保留。
- 若需全部原始需求继续执行，必须由直接用户在新会话明确恢复/继续目标；本交接不是新的无限后台任务。