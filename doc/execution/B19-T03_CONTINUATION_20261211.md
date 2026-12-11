# B19-T03 续接状态与执行清单（2026-12-11）

## 权威基线

- 仓库：`/home/lyinn/project/Noetome-mainline`，分支 `codex/b19-t03-local-provider`。
- 起点 HEAD：`eab75059e94be55f782d5502a85fb11c0b944190`，与远端同名分支一致。
- B19-T03 仍为进行中；不重复已经验收的五页模型运行、两次导出或同源卸载/重装。

## 本轮已发生

- 指定 `qoder/Qwen4-Max` 的旧子代理多次启动即返回 HTTP 503，没有产物。
- 子代理 `diag-fix` 未按指定模型派发，报告实际使用 `Kimi-K3.1-Pro`，因此不能作为项目要求的独立审查通过。
- `diag-fix` 已修改且仅修改 `doc/validation/assets/B19-T03-indexed-timeout-diagnosis-20261209.md`，未提交；当前为 13 行新增、13 行删除，`git diff --check` 通过。
- 主代理实算：`crates/noetome-cli/src/extraction_api_transport.rs` 在 `ee34d41` 共 579 行，测试 `timeout_and_cancel_drop_future_and_keep_partial_body` 起于 388、429 闭合，430 为下一测试属性。
- 主代理实算：独立审查报告 `B19-T03-indexed-timeout-diagnosis-review-20261209.md` 在 `b2c18ff` 为 30,092 B / `09dcaf355bbb184ec5ea3c8cf19960df595466c1b3a04df0dd68e6f68ef551ec`；当前修订却写成 `424aaa1`，必须纠正。复审报告在 `424aaa1` 的 30,908 B / `0b0054ad8be5b277091adbaa29f62028f57a705a78692bf6b6f08d0494f35143` 已匹配。
- 修订表仍保留 `compact_evidence.rs:237-298`（应为映射主体 `:240-298`）和正文 `mod.rs:330-380`（应为函数 `:308-386`、调用 `:575-581`），不能仅凭执行者完成回执认定三条 P1 已全部闭环。
- 随后按 `qoder/Qwen4-Max` / `max` 单点派发 `diagnosis-compliant-review`，仍在启动阶段返回 HTTP 503，没有审查报告或新增修改。
- 2026-12-11 06:14 复核：路由目录仍列出 `qoder/Qwen4-Max` 和 `max`，但只能证明可配置，不能证明服务恢复；当时无有效子代理或普通后台任务，旧代理 503 通知仍重复注入。`B19-T03-diagnosis-p1-compliant-review-20261211.md` 仍不存在，不得将其视为已审查。
- 已读取 `dev-log/STATUS.md`、生成待办及 `dev-log/tasks.json`：账本 65 项中仅 B19-T03 为 `in_progress`，其余 64 项完成。当前仅有诊断报告 13 增 13 删和本续接清单未提交，HEAD 与远端同名分支仍为 `eab75059e94be55f782d5502a85fb11c0b944190`。

## 规则冲突

`AGENTS.md` 要求所有子代理显式使用 `qoder/Qwen4-Max`、`reasoning_effort=max`；夜间交接第 90–99 行却写跟随父代理。账本还记录用户曾于 2026-12-09 授权 `diesw/Kimi-K3.1-Pro max`，与当前 `AGENTS.md` 冲突，不能由主代理自行选一条覆盖另一条。实际执行模型已经偏离，本轮不更换模型；后续须由用户明确统一规则，或恢复 Qoder 后按当前 `AGENTS.md` 执行。

## 执行清单

1. 用指定 `qoder/Qwen4-Max` / `max` 单点派发诊断修订的对抗性审查；审查当前未提交 diff、原始审查和真实 Git 对象，列出必须修正项。服务不可用时保留修改并记录阻断，不自动换模型。
2. 若审查提出修复，按指定模型派发一个小步修订任务，再由指定模型独立复核；不将 `diag-fix` 的自我完成结论视为验收。
3. 诊断修订闭环后，按指定模型派发对 run `aeedb009-610b-41fc-b73c-7fbf6e133965`、导出收据和两个隔离 Vault 的独立证据审查；只读真实运行，不重新生成。
4. Obsidian 双版阅读仍以最小 Vault 和可核验截图为目标，不写生产 Vault；先核对仓库实际证据和已加载范围，不虚称科学质量通过。
5. 所有修改通过必要检查及指定模型对抗审查后，再决定提交和推送；B19-T03 的账本完成只能以完整验收条件为准。

## 2026-12-11 10:22 主代理整合更新

- 用户已统一子代理规则：所有实现、验收和对抗性审查子代理必须使用与主代理一致的模型和思考强度；不再指定固定模型，上述历史 `qoder/Qwen4-Max` 阻断由当前用户指令解除。
- `AGENTS.md` 已改为强制继承；`diagnosis-final-review` 与 `evidence-final-review` 均通过未指定模型参数的派发路径启动。
- 诊断修订已更正 `b2c18ff` 独立审查对象、映射主体 `:240-298` 和 `production_compile/mod.rs:308-386` / 调用 `:575-581`；等待独立终审，不视为验收通过。
- 真实五页证据位置以 `B19-T03_INDEXED_CLOSURE_20261210_NIGHT.md` 和 `B19-T03_HANDOFF_20261210_NIGHT.md` 为准：项目 `D:/Noetome/.artifacts/b19-t03/ui/projects/b19-t03-53352a9-live-b-20261210-2152`，导出 `D:/Noetome/.artifacts/b19-t03/ui/exports/b19-t03-53352a9-vault-20261210-2217` 与 `-2218`。
- 新双版阅读将只在新 EvidenceRoot 和显式命名的五页测试 Vault 副本上进行；禁止连接用户既有 Obsidian 实例或生产 Vault。旧 `run-acceptance.mjs` 含旧任务固定文件数断言，复用前必须审查并改为新 Vault 的实际 manifest，而非把旧成功数字套到新运行。

## 2026-12-11 11:00 独立审查结果

- 诊断修订：`diagnosis-final-review` 第二轮 GO，四项 P1 全闭；去重后诊断 35,312 B / SHA256 `35affb966fbf7e80940bafe201b0c8351db4f79cba78c0ae5806606c5a6fdf2f`。报告：`doc/validation/assets/B19-T03-diagnosis-compliant-review-20261211.md`。
- 五页运行与导出：`evidence-final-review` 对指定 run、恢复和双 Vault 导出给 GO；报告：`doc/validation/assets/B19-T03-run-export-evidence-review-20261211.md`。两 Vault 清单 54 条均无差异、43 条证据切片逐字一致、41 个相对链接目标存在。
- 保留范围：scientific_quality=not_run，15 个 PDF issue 待人工；首次 driver 有 BUDGET_SENT_WITHOUT_SETTLEMENT fatal-error；retry-resume.cjs 实算 3,805 B / `8b072d34…`，不是旧交接 3,699 B；UI query 保存目录为空，不能把交接的 query 全过当验收；安装生命周期与双版阅读仍待本任务实测。
- 阅读实现子代理首次 PI_AI_ERROR 且无实际文件，已按继承模型路径重试；没有 GUI 启动、没有生产 Vault 写入。

## 2026-12-11 11:46 阅读工具边界

- `reading-harness` 交付新工具；Windows 20/20、WSL 19 pass / 1 Windows skip，未运行 GUI。独立 `reading-code-review` NO-GO，报告 `doc/validation/assets/B19-T03-obsidian-harness-review-20261211.md`：独立预期链接、junction canonical 防护、完整 Playwright 树与外联阻断、spawn 进程树清理四项 P1 未满足。
- `reading-hardening` 正在原两份文件内修复并离线测试；未启动 Obsidian。原计划 EvidenceRoot `D:/NoetomeBuilds/b19-t03-reading-20261211-1135` 尚未创建，不得把参数预检当作真实运行。

## 当前禁止

- 不重复五页真实模型运行、导出、同源安装或卸载。
- 不修改生产 Vault、旧 run、原始请求/响应或失败证据。
- 不提交尚未完成独立复核的诊断报告，不将子代理任务板 completed 当作验收通过。