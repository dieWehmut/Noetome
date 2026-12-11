# B19-T03 真实 GUI 行为修复独立审查（2026-12-11）

- `gui-behavior-review`：**GO，指定 hash 无 P0/P1**；仅代码/离线，不是真实双版通过。
- runner `2380e1da7fa45151fe88d7ef768fcd7ed015bd14e9d0991afa5f01fb76e76e69`；test `ef668abad04ee63f71f9b3679e75a5031055c63bf92f37160242cba5c2900c17`。
- WSL 40 项 38 pass / 0 fail / 2 Windows-only skip；主代理 Windows 40/40。
- collectMetadataCache 等待真实 layoutReady，逐 manifest TFile getFileCache/resolvedLinks；recordErrors 阻断。源 raw/link/embed/锚点独立比较，41 条逐一 openRecord、预览正文与截图/可见 geometry 不退让。
- 真实左右 mod-split 与 preview 几何门禁；CIM /Date/ UTC，root PID+creation+exe、后代路径/creation 限定。Stop code0 后 root/children 轮询至零，PID 重用/查询错误/CDP 未关失败。
- runProcess、failure、Vault hash 保护无回退。第四次真实执行尚待新目录验证；旧三次结果不得覆盖或沿用。
