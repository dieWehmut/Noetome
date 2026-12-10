# B19-T03 真实五页闭环与一致导出（2026-12-10 夜间）

本记录只覆盖已经实际执行并可复核的检查。旧 run 1281b9e5 保持原状，未重试、未恢复、未导出。

## 1. 真实五页运行（53352a9 安装版）

- 安装根：`C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-53352a9`（desktop 3e9c028c…、cli 5ce6d656…，收据 `D:\Noetome\.artifacts\b19-t03\53352a9-install\desktop-install.json` 1,374 B / b86b886b…）。
- 项目：`D:\Noetome\.artifacts\b19-t03\ui\projects\b19-t03-53352a9-live-b-20261210-2152`。
- run：`aeedb009-610b-41fc-b73c-7fbf6e133965`（物理页 1227、选中 34–38 共 5 页、范围外 1222）。
- 终态：`units_confirmed=5`、`units_failed=0`、`attempts=6`、`atoms=41`、`concepts=41`、`evidence=43`、`request_strategy_version=6`、`knowledge_status=unverified`、`scientific_quality=not_run`、`status=needs_review`（`unresolved_pages=5`，为版面/图像 issue 待人工复核，不是失败）。
- 预算：`accounted_tokens=1,519,941`、`pending_reserved_tokens=908,556`、`remaining_tokens=7,571,503`、`overrun=0`、`attempt_count=331`、`history_count=10`。

### 失败的首次尝试与 retry 证据

- 同项目首次跑（run `aeedb009`）中页 34/35 confirmed，36 failed（EXTRACT_TIMEOUT，60 s、0 字节），37/38 confirmed。
- 通过产品 UI「重试失败片段」+「恢复整理」：页 36 attempt 2 accepted 后转 confirmed，run 达到 5/5。
- 另一条独立实证（run `0aa63b12-fe39-48e1-a91e-f86c5b3ea5b9`）：页 35/36 attempt 2 分别以 2,853 B / 5,451 B accepted 转 confirmed；页 34 两次尝试均为 EXTRACT_TIMEOUT，attempt 上限 2 用尽后保持 failed。
- 结论：EXTRACT_TIMEOUT 是上游超时而非策略或凭据缺陷；retry 通道可用且预算结算正常；attempt 上限 2 是硬约束。

### 驱动与工具改动

- `native-ui-acceptance-p34-38.cjs`（238,548 B / 50fb537f…）：固定 34–38 五页、断言 created/compile_status 的 `request_strategy_version=6`、支持 `--preflight-only`。
- `retry-resume.cjs`（3,699 B）：以 `Module._compile` 载入驱动并复用其原生流程（preflight/launch/runtime/openProject/任务中心/重试/恢复/轮询终端/停止），产出 `retry-result.json`。
- `build-manifest.ps1` 新增 `-AllowExistingProject`：允许对已存在项目重建验收清单（仅跳过项目路径的“必须不存在”守卫）。

## 2. 同快照一致导出

- 命令：`noetome.exe compile export <project> <run> <new-vault>`（无需模型凭据）。
- 首次因 `D:\Noetome\.artifacts\b19-t03\ui\exports` 不存在报 PROJECT_IO_ERROR；建目录后成功。
- 两次独立导出：`b19-t03-53352a9-vault-20261210-2217` 与 `...-2218`，逐文件 SHA256 完全一致（55 个文件：43 个 Markdown、`export-manifest.json`、`source-index.json`、`处理范围.json`、`.noetome-index/*.ndjson` 共 12 个）。
- 导出收据：`b19-t03-53352a9-export-receipt-20261210-2218.json` 13,244 B / `bf62cd3d…`；`files` 53 条逐条比对 0 不符；`summary` 记录 atoms 41 / attempts 6 / strategy 6 / accounted 1,519,941 / remaining 7,571,503。
- 笔记抽样：`知识/` 下含 `<!-- noetome-block ordinal=0 atom_id=... -->` 与「来源支持（物理页 37）」原文引文。

## 3. 仍未完成

- Obsidian 双版人工阅读（打开两个 vault 对照、页面证据回跳、截图）。
- Windows 干净卸载 / 同源重装生命周期验收。
- 独立证据审查（对本次 run 与导出收据的对抗性复核）。
- 诊断报告 3 条 P1 正文修订。