# B19-T03 真实失败修复独立审查（2026-12-11）

- 审查人：`runtime-failure-review`，结论 **GO（代码与离线测试）**，无 P1/阻断项；不代表现实 GUI 已通过。
- runner SHA256 `7a89dc8f6b7ceec517768155d859fce1655cc4e7226ac80922f197bb43f15835`；test `d50663b8de2300168dd9a4e575a2e07063eed8d7c44762f48906b55f462c6614`；Playwright lock `98796e31568d39ef311cff930c364fbfe2fe7b414adf1bdec89fbe0a582f1288`。
- WSL 实测两文件 `node --check` 通过；Node test 31 项 29 pass / 0 fail / 2 Windows-only skip。主代理 Windows 实测 31/31。
- `withDeadline` 成功探针立即退出；timer 清除。child close 限时；仅匹配 Obsidian 的 PID、CreationDate、固定 exe 与本 run versionRoot 的后代被定向清理；Stop-Process 按 PID、错误保留、端口复查。
- runtimeUnreadable 仅工作副本 `.obsidian` 的 EBUSY 可豁免内容比较，源和业务文件仍严格；清理/哈希/关闭/写证据异常均阻止 pass。
- result.json 同 run 更新受限，failure.json 不覆盖旧文件，新根失败写 fresh evidence root，main 失败非零。独立 41 链接、冻结 54/43/41 和 processLevelOffline:false 未放宽。
- 首次真实 1.6.7 在 `D:/NoetomeBuilds/b19-t03-reading-20261211-1250` 的 EBUSY 与无 result 仍是失败；该目录未读改。真实双版、截图、CIM 退出和现场路由必须在后续新目录验证。
