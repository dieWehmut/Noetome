# B19-T03 子进程 helper 与证据汇总独立审查（2026-12-11）

- `runtime-helper-review`：**GO，仅本次修复代码和离线测试**；未发现 P1。不是 GUI 通过。
- runner `18ceb552dc8c2eb79f89e65b641e963757d436fec62f784306133e81eed23a6d`；test `677a5633f4c9d0f81004aa465b87809ecb2771a27d3ede2dc871885c4f20dbe6`；lock `98796e31568d39ef311cff930c364fbfe2fe7b414adf1bdec89fbe0a582f1288`。
- WSL 35 项 33 pass / 0 fail / 2 Windows-only skip；主代理 Windows 35/35，含真实 Node 子进程成功、exit 7、timeout、ENOENT。
- runProcess 用临时文件 fd 捕获 stdout/stderr，超时 SIGTERM→SIGKILL 仅直接 child；Obsidian PID+CreationDate+ExecutablePath 核验，派生进程、CDP 关闭和任何清理失败均阻断。
- 证据读取豁免仅限配置版本的 `<version>/profile/**` 和 `<version>/vault/.obsidian/**`；业务、源、run/result/lock/screens 均严格。最终 cleanupFailed 强制失败。
- 审查曾注意 PowerShell ISO CreationDate 与 CIM 格式，无静态代码 P1；真实身份核验及清理仍必须由下一次运行验证。
