# B19-T03 隔离阅读工具独立代码审查（2026-12-11）

- 审查人：`reading-code-review`；对象：`scripts/acceptance/b19_t03_obsidian_reading.mjs` 与 `.test.mjs`。
- **NO-GO：暂不批准真实 GUI 验收。** 无 P0，四项 P1 已交回实现修复；本记录不代表真实阅读失败或通过。

## P1

1. Obsidian resolver 同时生成预期目标和验证目标，存在自证成功；渲染只要求任意非空 preview。需从导出 Markdown 独立解析 expectedTarget、验证当前目标实际内容，截图与 attempt.index 双射。
2. EvidenceRoot 的 protected 检查是词法比较；需 canonical 最近祖先与 protected 路径并重检，拒绝 NTFS junction/symlink/reparse point，写前维持 canonical 根边界。
3. Playwright 单入口 hash 未固定完整可执行模块树；外联仅事后记录。需完整模块树固定、主动阻断非允许请求并覆盖新增 target，进程级边界不可虚称。
4. 根进程退出不能证明 Electron renderer/GPU/utility 后代退出。需仅对可证明的本 spawn 进程树定向清理，核对无残留进程与端口。

## 实际测试

- WSL：20 项 19 pass / 0 fail / 1 Windows-only skip；两文件 `node --check` 通过。
- Windows Node v24.18.0：20/20 pass，0 fail，0 skip；两文件 `node --check` 通过。
- 离线通过不是 GUI、CDP、真实渲染、截图或进程清理通过。审查未启动 GUI、未修改文件。
