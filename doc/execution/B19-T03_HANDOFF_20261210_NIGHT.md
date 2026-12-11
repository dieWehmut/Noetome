# B19-T03 会话交接（2026-12-10 夜间）

本文件是会话暂停时的完整交接。下一个会话从这里继续，不需要重读全部历史。

## 当前状态总览

**已完成**：
- 诊断报告独立审查 GO（`b19-diagnosis-final-review`，29,239 B / 7e3ca6d2…，P0=0，3 条 P1 文字修订待做）
- 预检门禁审查 NO-GO（`b19-preflight-gate-review`，27,573 B / 2eec4002…，3 个 P0 已全部修复）
- 修复提交 `53352a9`：暂停不再掐断在途请求（D1 `check_transport_cancel`）+ 超长锚点 atom 级隔离（D2 `compact_evidence.rs expand_indexed`）
- 真实五页 run `aeedb009-610b-41fc-b73c-7fbf6e133965` 达到 **5/5 confirmed**、failed 0、attempts 6、strategy 6
- 同一 run 两次导出逐文件 SHA 完全一致（55 文件，43 个 md）；收据 `bf62cd3d…` 53 条指纹 0 不符
- Windows 同源干净卸载 / 零残留 / 重装已于 2026-12-11 实际执行并独立行为 GO；desktop `3e9c028c…`、cli `5ce6d656…`、uninstaller `116781c3…` 一致。原始 driver 仍有可选快捷方式误断言 failed，保留不改写，详见 `B19-T03_CONTINUATION_20261211.md`。

**未完成**：
- 本历史交接的未完成项已在 2026-12-11 续接清单逐项关闭；scientific quality 仍不属于本次验收范围。
- Obsidian 双版阅读已于 2026-12-11 在隔离测试 Vault 完成并独立 GO，证据见 `B19-T03_CONTINUATION_20261211.md`；本历史段不再代表现状。
- 独立证据审查（对 run `aeedb009` 与导出收据的对抗性复核）：已于 2026-12-11 独立 GO，历史待办已关闭。
- 诊断报告 3 条 P1 正文修订：已于 2026-12-11 修订并独立 GO，历史待办已关闭。

## 关键路径与文件

### 源码
- 仓库：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`
- 当前 HEAD：`3ec8459 docs: record B19-T03 five-page closure and deterministic export`
- 修复提交：`53352a9 fix(b19-t03): keep in-flight request on pause and salvage pinned atoms`
- 诊断报告：`doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`（34,434 B / 1cfb0be8…）

### 安装与构建
- 安装根：`C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-53352a9`
- 源码树：`D:\NoetomeBuilds\b19-t03-53352a9-source`（19,850 文件）
- 构建清单：`D:\NoetomeBuilds\b19-t03-53352a9-manifest.json`（commit `53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0`）
- 安装器：`D:\NoetomeBuilds\b19-t03-53352a9-target\release\bundle\nsis\Noetome_0.3.0_x64-setup.exe`
- 安装收据：`D:\Noetome\.artifacts\b19-t03\53352a9-install\desktop-install.json`（1,374 B / b86b886b…）

### 真实 run
- 项目：`D:\Noetome\.artifacts\b19-t03\ui\projects\b19-t03-53352a9-live-b-20261210-2152`
- run：`aeedb009-610b-41fc-b73c-7fbf6e133965`
- 终态：`needs_review`（`unresolved_pages=5`，版面/图像 issue 待人工复核，非失败）
- 预算：`accounted 1,519,941 / remaining 7,571,503 / overrun 0`
- SQLite：`D:\Noetome\.artifacts\b19-t03\ui\projects\b19-t03-53352a9-live-b-20261210-2152\.noetome-compile\compile.sqlite`

### 导出
- vault A：`D:\Noetome\.artifacts\b19-t03\ui\exports\b19-t03-53352a9-vault-20261210-2217`
- vault B：`D:\Noetome\.artifacts\b19-t03\ui\exports\b19-t03-53352a9-vault-20261210-2218`
- 收据：`D:\Noetome\.artifacts\b19-t03\ui\exports\b19-t03-53352a9-export-receipt-20261210-2218.json`（13,244 B / bf62cd3d…）
- 结构：43 个 md（`知识/` + `学习笔记.md` + `处理范围.md`）+ `export-manifest.json` + `source-index.json` + `处理范围.json` + `.noetome-index/*.ndjson`（12 个）

### 验收工具
- 驱动：`D:\Noetome\.artifacts\b19-t03\ui\native-ui-acceptance-p34-38.cjs`（238,548 B / 50fb537f…）
  - 固定 34–38 五页，断言 created/compile_status 的 `request_strategy_version=6`
  - 支持 `--preflight-only`（建 run 即写 ready_for_live，不启动）
- 重试桥接：`D:\Noetome\.artifacts\b19-t03\ui\retry-resume.cjs`（3,699 B）
  - 以 `Module._compile` 载入驱动，复用原生流程（preflight/launch/runtime/openProject/任务中心/重试/恢复/轮询终端/停止）
  - 产出 `retry-result.json`
- 清单构建：`D:\Noetome\.artifacts\b19-t03\ui\build-manifest.ps1`
  - 新增 `-DriverName`、`-RangeText`、`-AllowExistingProject`
  - driver pin（name/path/bytes/sha256）写入 manifest

## 关键发现与教训

### 产品缺陷（已修复）
1. **暂停掐断在途请求**：`mod.rs` 新增 `check_transport_cancel`，仅硬取消中断传输；暂停由 `check_stop` 在单元边界生效。
2. **超长锚点整单元失败**：`compact_evidence.rs expand_indexed` 改为先按 atom retain 校验 span，`had_atoms && 空才报错`；空 atoms 仍合法。

### 产品行为（已验证）
- `EXTRACT_TIMEOUT` 是上游超时（60 s、0 字节），不是策略或凭据缺陷。
- retry 通道可用：`compile control retry` → `store.retry_failed`；attempt 上限 2 是硬约束。
- 页 34 在 run `0aa63b12` 中两次尝试均超时，attempt 上限用尽后保持 failed；页 35/36 在 attempt 2 成功。

### 驱动缺陷（已修复）
- `query` 阶段断言 `pageObject.page_sha256` 非空，但产品 page JSON 无该列；改为比对 `page_number/page_revision` 与语料行。

### Obsidian 操作教训
- **不要对生产库做 GUI 操作**：本会话误把生产笔记标题改了（已撤销）、误开多个视图（已关闭）。
- `obsidian://open?path=` 和 `obsidian://open?vault=` 在这台机器上反复报 `Vault not found`，即使路径存在且配置正确。
- CDP（`--remote-debugging-port=9333`）可以连上 Obsidian，但 `app` 对象未初始化（`typeof app === 'undefined'`），需要进一步探查 Electron 主进程/渲染进程边界。
- 已有探针脚本：`obsidian-probe.cjs` 到 `obsidian-probe11.cjs`（`D:\Noetome\.artifacts\b19-t03\ui\`）。

## 下一步（按优先级）

1. **Obsidian 双版阅读**：
   - 方案 A：继续 CDP 探针，找到 Obsidian 主进程暴露的 `openVault` 或 `loadURL` 入口。
   - 方案 B：用 `mklink /J` 把测试 vault 链接到 Obsidian 默认 vault 目录，再启动。
   - 方案 C：直接读 vault 文件做程序化核验（链接完整性、引文 SHA、页面证据回跳），不依赖 Obsidian GUI。

2. **独立证据审查**：派子代理对 run `aeedb009` 的 compile.sqlite、导出收据、vault 内容做对抗性复核。

3. **诊断报告 P1 修订**：3 条文字修订（具体条目见 `b19-diagnosis-final-review` 报告）。

## 子代理使用规范（2026-12-10 修订）

- **模型跟随**：子代理默认跟随父代理的模型与思考强度，不再显式指定 `provider/model`。
- **Noetome LLM 跟随**：Noetome 调用的模型也跟随当前 DSH 会话的模型配置。
- **并行原则**：主代理积极并行派发子代理，但必须避免锁死与互相依赖：
  - 每个子代理的任务必须自包含，不依赖其他子代理的产出。
  - 写操作必须限定在互斥的文件/目录范围内。
  - 只读审查可以并行，写实现必须串行或隔离。
  - 子代理之间不直接通信，由主代理汇总与协调。
- **效率门槛**：只在明确提高效率时调用子代理；简单任务主代理直接做。

## 环境

- WSL：`Ubuntu-22.04`，Python 3.12.14（`/home/lyinn/cpa-sc-20261208b`）
- Windows：PowerShell 5.1，Node v24.18.0，cargo 1.98.1
- Obsidian：`C:\Program Files\Obsidian\Obsidian.exe`（1.6.7，安装版）/ 1.14.5（运行时）
- 生产 vault：`D:\同步\Obsidian\生物竞赛`（**禁止写入**）