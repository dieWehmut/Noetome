# B19-T03 diesw 安装版与真实失败交接（2026-12-08）

## 当前结论

B19-T03 仍在进行，真实章节闭环未通过；diesw 凭据阻塞已解除，但新的真实 run 因证据引文一致性失败而停止。不要把供应商迁移、构建、安装生命周期或局部知识产出扩大为章节验收通过。

## 可复用的已验证结果

1. 同源 Windows 安装版固定于 `9760b3aa46ac61ce108e712e1fcb83f20bf2cee3`，0.3.0。第二轮使用完整 runtime-v2 构建成功；首轮不完整 runtime receipt 的 `archive_sha256` 失败保留。安装器 SHA256 `560faa489196b7e89454a50272569fc99bab8f6fc82056a263d6e30093870133`，安装根 `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-9760b3a`。
2. 安装生命周期：静默卸载 exit0、零残留；同源重装 exit0；payload 4381 文件/138325817 B、PE 74、desktop/uninstall pin、注册和快捷方式核验通过；保护数据无变化。原始 `D:/Noetome/.artifacts/b19-t03/install-lifecycle-diesw-9760b3a/summary.json` 因 HKCU 双视图重复计数保持 failed，只读 post-verify 证明物理唯一，详见 `doc/validation/assets/B19-T03-diesw-install-lifecycle-20261208.md`。
3. Rust extraction/scan 与 Python scan helper 的 diesw 补全已经独立审查和修复。WSL：prepare_visual 21 OK、verify_scan_formula 52 OK、Rust extraction_api_config 7 + extraction_api 7 + scan_formula 16 OK、桌面审计 122/0。主代理复跑 73 Python 测试通过，`cargo fmt --all --check`、`git diff --check`、devlog check 通过。
4. Windows 原生：runtime `D:/NoetomeBuilds/b19-t03-diesw-runtime-v2/python/python.exe` + 已构建 CLI `D:/NoetomeBuilds/b19-t03-diesw-target-v2-9760b3a/release/noetome.exe`，credential 11 OK，native_cli/profile 12 OK；仅合成 DPAPI/本地 fake，无真实模型请求。构建快照仅同步三个 text 测试，生产代码未改。
5. 独立 `doc/validation/assets/B19-T03-diesw-remediation-review-20261208.md` 为历史冻结兼容修复 GO：旧路由仅对已知冻结锚+逐字节 pin 接受，新 live diesw-only。其 P1-a OPEN 是报告早于后续原生测试的旧状态，不表示主代理/实现者未跑。

## 真实 run 的精确状态

- project `a1b57f0b-13c7-4718-b452-8eab0c2db580`，run `add0e178-25f9-4ef1-8c04-d5fa0083f67b`，真实 PDF 1227 页解析、失败0、needs_ocr4，仅选择物理34–56页（23页/单元）。
- diesw 实际响应，9 attempts，1 confirmed、8 failed；4 concepts、16 atoms、17 evidence。错误：`COMPILE_UNIT_FAILURES` → `COMPILE_CANDIDATE_FAILED` → `COMPILE_EVIDENCE：证据引文在固定原文单元中不存在。`，触发连续5片段失败保护。
- accounted=1,447,471；remaining=7,798,461；pending=754,068；model_attempts=317；旧 unknown 不释放。
- 自动暂停前 run 已 failed，证据 `D:/Noetome/.artifacts/b19-t03/ui/evidence/diesw-9760b3a-final/steps/07-start-pause.json` 为 `RUN_FINISHED_BEFORE_PAUSE: failed`；因此暂停/退出后恢复完整 UI 流程尚未通过。退出后七类 CLI 只读查询有回执，但 PowerShell 中文输出编码/JSON 转义有异常，不得扩大为 UI 恢复成功。
- 证据 `D:/Noetome/.artifacts/b19-t03/ui/evidence/diesw-9760b3a-final/result.json` 为 failed。failed run 禁止合法正式导出；不创建空 Vault 冒充，不自动重试，不把历史 Obsidian 结果用于本轮。

## 后续入口

1. 先独立定位 diesw 响应为何产生不在固定原文单元的证据引文，保留请求协议/响应和单元边界的可复现最小证据；不要仅放宽 COMPILE_EVIDENCE。若需真实重试，需先解决已证实的协议/证据一致性原因并限定预算，不沿用旧 run 重试。
2. 合法 run 进入可暂停状态后，继续原生 UI 暂停、进程退出、重开恢复、同快照导出和独立一致性复读；再执行 Obsidian 1.6.7/1.15.1。阅读盘点见 `doc/validation/assets/B19-T03-obsidian-preflight-20261208.md`，需先解决新导出、harness pin 和 identity 版本。
3. scan 原生 28 failure 仅因未授权同步旧 pin 的测试，记录为覆盖边界，不宣称整个 scan 原生通过。独立审查的 P2 guard 反向完整性建议可后续小步处理，不阻断本次 GO。
4. 保留 `sidecars/corpus_pdf/worker.py`、`tests/test_corpus_pdf.py`、`doc/execution/B19-T03_HANDOFF_20261201.md` 与 `doc/execution/B19-T03_WSL_CONTINUATION_20261207.md`，不得 reset/clean 或混入 diesw 提交。账本的 reopen/start/block 历史必须保留。

## 工作纪律

所有子代理 `qoder/Qwen4-Max` reasoning_effort=max，失败即报告不切模型。主代理只做派发、整合、验收；实现与独立审查分离。完整检查、独立审查后小步 commit/push。B19-T03 账本因上述真实证据一致性失败保持 in_progress/block，不能 complete。