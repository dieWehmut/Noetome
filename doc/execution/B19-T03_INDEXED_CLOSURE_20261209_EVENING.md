# B19-T03 索引超时诊断与真实章节闭环执行清单

日期：2026-12-09（Asia/Shanghai，晚间接续轮）。

## 1. 权威范围与固定对象

- 权威源码树：`/home/lyinn/project/Noetome-mainline`；分支 `codex/b19-t03-local-provider`。
- 本清单落盘前 HEAD/远端：`b2c18ff7c486dc7ef20dc64f3216776b63b9377c`；其上保留完整诊断报告 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`，34,434 B，SHA256 `1cfb0be86e863a5f7feaf6084ec046bd4cb968aad8228f76ccaba078bff09c9e`。
- 离线实现提交：`424aaa1cd5cbe3c4567633491040da17d89b5f24`。真实 Berg 34–38 页的 CLI indexed focused tests 为 27/27；桌面 `workbench::tests` 为 20/20；`cargo fmt --all -- --check` 与 fixture manifest 哈希均通过。
- 原始失败 run `1281b9e5-5981-4fd4-877e-fa69681e59ed` 为持久化策略 v3，页 34/35 为 `EXTRACT_TIMEOUT`，页 36–38 为 HTTP 200 后严格 `COMPILE_EVIDENCE`。旧 run 保持只读，不重试、不恢复、不导出、不释放 unknown 预算。
- 当前只允许 B19-T03 的真实页 v6 闭环、同源导出、Obsidian 阅读与 Windows 安装生命周期；不新增无关 GUI、OCR、模型 SDK 或图谱框架。

## 2. 本轮已完成的证据，不是闭环通过

1. `doc/validation/assets/B19-T03-real-indexed-implementation-review-20261209.md` 对离线实现给出 GO，P0=0、P1=1。P1 是页 35–38 尚未以真实保存字节覆盖 `corpus::page_revision` 守卫；这不是真实模型或安装版通过。
2. 诊断报告曾经独立审查 NO-GO，修正不存在的 `read_http_response`、传输超时定位、编码口径、源码行号及历史 HEAD 后，独立复审对前一修订对象给出 GO。随后恢复误省略的第 2–4 节并区分原诊断基线 `ee34d41` 与后续实现 `424aaa1`，固定为 `b2c18ff`。
3. 当前由 `b19-diagnosis-final-review`（shared task-10）审查固定提交 `b2c18ff`；不得把工作树的其他改动或历史版本作为其审查对象。
4. `b19-live-preflight`（shared task-9）负责新固定源 34–38 页、live 显式 v6、同源 Windows 构建和无模型离线预检。真实模型尚未获本轮预检放行。
5. 全 CLI library 在 WSL 实跑不是全绿：首次 893 passed / 107 failed / 1 ignored；排除部分明显 Windows-only 进程树用例后仍 882 passed / 33 failed / 1 ignored。代表失败分别为 `SIDECAR_CONFIG`（非 Windows 进程树宿主限制）及 guard fixture `No such file or directory`。这些结果不得写成 workspace 全通过。

## 3. 子代理与完成条件

| 工作项 | 共享任务 | 当前执行者 | 完成条件 |
| --- | --- | --- | --- |
| 固定诊断报告独立终审 | task-10 | b19-diagnosis-final-review | 新终审报告含固定 commit/SHA、实际检查、GO/NO-GO、未核实项；主代理核验 |
| 同源五页 v6 构建与离线预检 | task-9 | b19-live-preflight | 新 EvidenceRoot、实际命令、同源构建/PDF/worker/driver 指纹、新 run 配置和零模型预检证据；明确 ready-for-live 或具体阻塞 |
| 新固定源真实五页闭环 | 后续任务，依赖 task-9 | 未派发 | 新建 run/source，实际 live v6；保存请求/响应/receipt/预算/严格引文结果；失败即停，不自动重试 |
| 同源一致导出、阅读与安装生命周期 | Timeline export-read-install | 未派发 | 真实编译达标后才进行；同 SQLite 读快照、导出 readback、双版 Obsidian 阅读及干净安装/卸载/重装回执 |

所有执行、验收和对抗审查子代理使用当前会话已授权并实际指定的 `diesw/MiniMax-M4`、`reasoning_effort=max`。这是当前直接用户指令相对旧项目指定模型的优先例外；不得以旧 `qoder/Qwen4-Max` 阻塞说明代替实际派发状态。

## 4. 硬边界与失败处理

- 保持 `request_timeout_ms=60000`、`max_chunk_bytes=6000`、`max_output_tokens=8192`、严格逐字/连续/唯一 quote；新 run live 显式 `Some(6)`，local 保持 `None` 的既有语义。
- 新 run 只允许物理页 34–38、新的 source/run 和新的测试 Vault；不沿用旧 34–56 UI driver、旧 run、旧 Vault 或旧确认。
- 预检必须证明策略、范围、源码/构建/PDF/worker/driver 指纹与凭据来源，不得把 ValidateOnly、构建、PDF 解析或凭据预检单独称为真实章节闭环。
- 任一 pin、范围、策略、配置哈希、协议、预算/unknown、暂停恢复、导出或安装证据不符即停止，保存现场并先诊断；不以反复重试掩盖失败。
- 子代理异常退出或无交付不等于完成；只有实际产物、主代理核验与独立审查满足要求，才关闭对应工作叶。
- 不在 DSH 运行期间改插件包，不在子任务内调用 OpenViking；不读取未选择的私人资料，不写生产 Vault。

## 5. Git、日志与最终验收

- 保留用户/其他代理已有产物，禁止盲目 reset/clean；小步提交，提交前复跑相关测试、`git diff --check`、`python3 scripts/devlog.py check` 并核对远端。
- `dev-log/tasks.json` 是唯一任务事实源，B19-T03 保持 `in_progress`，直到真实编译、同快照导出、双版阅读及安装生命周期均实际验收。
- 本清单是执行计划，不是自身完成证据；未执行的 Windows 原生、真实模型、科学质量、全工作区回归、导出、阅读与安装测试继续明确标为未验收。
