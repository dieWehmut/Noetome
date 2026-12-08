# B19-T03 diesw 续跑恢复状态（2026-12-08 19:47）

## 已核实、不得重做的真实结果

- 同源安装版来自 9760b3aa46ac61ce108e712e1fcb83f20bf2cee3；首轮因不完整 runtime receipt 的 archive_sha256 失败，第二轮使用完整 runtime-v2 构建并安装成功。当前安装根为 `C:/Users/Lyinn/AppData/Local/Programs/Noetome-B19-T03-9760b3a`，`noetome.exe` 仍存在。
- 真实 run `add0e178-25f9-4ef1-8c04-d5fa0083f67b`：23 单元、9 尝试、1 confirmed、8 failed，4 concepts/16 atoms/17 evidence。diesw 实际响应；失败为 COMPILE_EVIDENCE 引文不在固定原文单元，触发连续失败保护。它不是旧 403，不自动重试。
- 预算 accounted=1,447,471、remaining=7,798,461、pending=754,068、model_attempts=317；旧 unknown 保留。run 在暂停前 failed，故暂停恢复、正式导出和本轮 Obsidian 阅读尚未通过。
- 桌面清理后七类 CLI 只读查询可执行；PowerShell 管道造成中文编码/JSON 转义异常，该现象不证明产品恢复失败。

## 已落盘修复与后续复核

- 独立审查 `doc/validation/assets/B19-T03-diesw-completion-review-20261208.md` 给出 NO-GO：历史 visual 冻结证据误套 diesw pin（6 回归）及 native CLI 环境清理遗漏。
- `diesw-remediation` 已修改 `scripts/verify_scan_formula.py`、`tests/test_verify_scan_formula.py`、`tests/test_text_api_native_cli.py`：历史旧路由仅在已知冻结锚和逐字节 pin 下接受，新 live 仍 diesw-only。随后子代理多次 PI_AI_ERROR/502/503/QUOTA/RATE_LIMIT 失败，不能将这些消息当成测试通过。
- 主代理需用真实退出码核对修复，独立审查者不能是实现者；不得混入 `sidecars/corpus_pdf/worker.py`、`tests/test_corpus_pdf.py`、已有 handoff 和账本历史。

后续 `diesw-completion` 接手核验：WSL prepare_visual 21、verify_scan_formula 52、Rust 30 均通过，桌面审计 122/0；Windows 原生 credential 11 与 native_cli/profile 12 均通过。独立 `diesw-review` 报告 `doc/validation/assets/B19-T03-diesw-remediation-review-20261208.md` 为历史兼容修复 GO，含对抗探针与 pin 完整性复核。

独立审查先于 Windows 原生测试完成，因此其 P1-a OPEN 为当时状态；后续原生结果不能解释为审查者亲自验证。scan 原生组合曾 28 failure，因构建快照未同步旧 pin 的 scan 测试，未获扩展授权，不宣称 scan 全平台通过。

task-9 实际单次卸载/零残留/同源重装完成，payload/PE/保护通过。原始 summary failed 为 HKCU 双视图重复计数断言，详见 `doc/validation/assets/B19-T03-diesw-install-lifecycle-20261208.md`；没有重复运行驱动。

## 收尾执行清单

1. task-8 先盘点失败代理已有日志和实际进程，再运行 prepare_visual 21、verify_scan_formula、新增历史 pin 测试、focused Rust、桌面审计及可行的 Windows 原生凭据测试。原生超时/缺失如实记，不冒充通过。
2. task-9 先读 `D:/Noetome/.artifacts/b19-t03/install-lifecycle-diesw-9760b3a` 和注册/进程，确认失败代理已执行到哪一步；不得重复卸载。只有完成精确路径、签名、保护和无进程核验后才继续卸载/同源重装。
3. 两任务返回后另行独立对抗性复核，主代理复跑关键检查、写 DIESW handoff、维护账本，并只提交 diesw/审查/交接范围；检查通过后推送并核对远端。
4. 真实失败 run 不自动重试，不释放 unknown，不生成空 Vault，不把历史 Obsidian 结果当本轮通过。B19-T03 在章节闭环未完成前不能 complete。

## 可用模型与纪律

所有子代理仍固定 `qoder/Qwen4-Max`、reasoning_effort=max。不可用或配额/网络失败必须报告，不切换其他模型，不以主代理实现代替独立审查。主代理只做整合、证据核验和验收。