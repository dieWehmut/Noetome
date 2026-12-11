# B19-T03 真实五页运行与导出独立证据审查（2026-12-11）

- 审查人：`evidence-final-review`；只读，未重跑模型/导出、未修改文件。
- **GO 仅限 run `aeedb009-610b-41fc-b73c-7fbf6e133965` 的 34–38 页运行、retry/退出重开恢复和双 Vault 一致导出。** 整项 B19-T03、科学质量、完整安装生命周期、Obsidian 阅读仍为 NO-GO/未验收。

## 实际证据

- 项目：`D:/Noetome/.artifacts/b19-t03/ui/projects/b19-t03-53352a9-live-b-20261210-2152`。唯一 compile.sqlite 显示 5 confirmed / 0 failed、attempts 6、atoms/concepts 各 41、evidence 43、strategy 6、ir_revision 5、status needs_review、scientific_quality not_run、unresolved_pages 5。
- 六个 attempts 均有保存身份；5 accepted + 页 36 首次 EXTRACT_TIMEOUT（60s / 0 B）失败留证；后续 retry accepted。成功请求/响应/收据实际 SHA256 与 SQLite/receipt 一致。
- 导出收据：`D:/Noetome/.artifacts/b19-t03/ui/exports/b19-t03-53352a9-export-receipt-20261210-2218.json`，13,244 B / `bf62cd3dfb04a39b099f800b65313b7f9fc69b52a060c106614e2205c4c46dc4`。预算 accounted 1,519,941 + pending 908,556 + remaining 7,571,503 = 10,000,000，overrun 0；pending 不证明 token 已全部结算。
- Vault `b19-t03-53352a9-vault-20261210-2217` 与 `-2218` 的 manifest 均 complete、run 一致、11,509 B / `c4ee2763fcc001bfd3bea868febb4c3550f2a8cfd61458fe159890bc4fe97975`。每棵实际 55 文件，其中 manifest 54 条；缺失/未知新增/大小或 SHA 差异均 0。收据 53 个内容文件是不同集合语义。
- 43/43 evidence NDJSON 与 SQLite 一致；atom→evidence、atom→concept、note-block→atom 缺失均 0；43 条 quote 与 UTF-8 `[start_byte,end_byte)` 切片逐字相等且 SHA256 一致；41 个相对链接目标存在。该回读不替代提交时同快照事务校验的独立重放。
- pause/quiesce 与 drain 有真实记录；首次驱动保留 `BUDGET_SENT_WITHOUT_SETTLEMENT` 的 fatal-error，不能说首次全绿。retry2 `retry-result.json` 记录新进程恢复、retry queued、5/5、attempts 6。
- build manifest SHA256 `e7bc5e4c…` 绑定 commit `53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0`；preflight 固定 desktop `3e9c028c…`、cli `5ce6d656…`、payload `b8bd4d7a…`。retry-resume.cjs 实算 3,805 B / `8b072d34…`，不是旧交接的 3,699 B。
- 安装收据 `D:/Noetome/.artifacts/b19-t03/53352a9-install/desktop-install.json` 存在且 1,374 B / `b86b886b…`，installer_exit_code 0；未执行干净用户目录卸载/重装，不能扩展为完整安装生命周期通过。

## 保留问题

- P1：本 run 的科学质量仍 not_run；15 个 PDF layout/visual/annotation issues 待人工处理；双版 Obsidian 对本 run 的阅读尚未实际完成。
- P2：`pdf-53352a9-live-b-20261210-2152/query` 与 `retry2/query` 保存目录为空；交接关于 strict/filter/orphan/wrong-source/empty-page evidence queries 全过的说法缺少保存结果，不据此声称 UI 查询通过。

本报告是独立审查结果的持久化，不将审查本身扩大为科学正确性或完整产品发布验收。
