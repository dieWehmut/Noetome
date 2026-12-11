# B19-T03 CDP NotFound 专项静态审查（2026-12-11）

- Timeline：`tree-dac5e8893bc2ff33` / `reading-acceptance`。
- 范围：仅审查固定 runner/test 中 Windows CDP loopback 端口关闭判定及其失败收口，并检查相关既有保护是否退化。
- 方法：读取源码和测试，独立计算 SHA-256；未复跑测试，未启动或等待真实 GUI 验收。

## 1. 固定输入与结论

| 文件 | 独立计算的 SHA-256 | 结果 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `6dcf04b509d0acedd7918a600a5e58b6ef12844aa2e5abe3b21a0c06fc616a0a` | 与派发值一致 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `66f5fe7eeab63fd47d210e2ba41adeae76c8697c8d2bb22636215c84798499` | 与派发值一致 |

**专项结论：GO，P1=0（仅限上述哈希的静态审查）。** CDP 无监听器的 PowerShell `Get-NetTCPConnection` NotFound 异常已被识别为端口关闭，不再是此前的误判；其他异常没有放宽。没有发现破坏 CIM 空结果、停止身份、leaf-first 顺序、源冻结条件或最终失败收口的 P1 问题。该意见不是 GUI、真实运行或 B19-T03 完成证明。

## 2. CDP NotFound 判定

1. runner 782 行先执行限定 `127.0.0.1`、动态 `${port}` 和 `Listen` 状态的 `Get-NetTCPConnection`，并显式使用 `-ErrorAction Stop`；有监听结果时 `exit 2`，没有结果时 `exit 0`。
2. catch 分支唯一放行条件是 `$_.FullyQualifiedErrorId -eq 'CmdletizationQuery_NotFound,Get-NetTCPConnection'`，采用完整、区分该 cmdlet 的相等匹配；只有该精确错误才 `exit 0`。没有把 `catch` 全部视作关闭，也没有按消息模糊包含匹配。
3. 其他异常执行 `[Console]::Error.WriteLine($_.Exception.ToString())` 后 `exit 1`，保留 stderr 诊断并返回非零。若查询被跳过、异常未捕获或超时，也不会由该 NotFound 分支放行。
4. 783–784 行只以 `listener?.code === 0` 设置 `portClosed` 和 `dynamicCdpPortClosed`。正常无结果及指定 NotFound 的 code 0 才代表 closed；监听器存在的 code 2、其他异常 code 1 和非正常失败均不会变成关闭。
5. 785 行的 `pass` 同时要求无错误、无剩余进程、已观察退出且端口关闭；981–983 行再把 cleanup/退出/剩余进程/端口任一失败加入最终 failures，993、998 行据此计算版本通过状态，1022 行汇总仍要求每版本 `pass` 和 `cleanup.pass`。因此 NotFound 放行并未绕过进程树清理或总体验收门槛。

## 3. 既有保护未退化

- **CIM 空/null：** 582–584 行通过 `@(& $cim ... )` 保留数组语义，再过滤空对象；585–587 行显式把 PowerShell `$null`/空 JSON/空数组标准化为 `[]`。613–617 行只把数组投影为可验证后代，null 查询结果仍为 null，不能伪造“没有进程”。
- **停止身份：** 638–640 行及 722–729 行要求当前身份匹配，随后停止经过排序的 `verified`，且校验集合 PID/创建时间/exe/profile 不变；728–747 行校验停止命令 code、stdout JSON 和逐 PID receipt。CDP 修复未改这些约束。
- **leaf-first：** 719 行按后代 depth 降序排序；750–755 行 root 存活时以 `[...descendants, root]` 停止，root absent 时只停止已验证后代；775 行后续清理也保持后代在 root 前。没有退化为 root 优先。
- **冻结来源与阅读覆盖：** 1034 行仍要求源清单 `c4ee2763fcc001bfd3bea868febb4c3550f2a8cfd61458fe159890bc4fe97975`、`files:54`、`markdown:43`、`internalLinks:41`；973 行要求实际链接覆盖数等于冻结图 41，1050–1051 行逐版本复查源未变化。
- **回归测试：** test 585–596 行覆盖精确 NotFound 的 code 0 和真实监听器 code 2；598–610 行覆盖其他异常 stderr 与 code 1，并确认空树/null 树仍 fail closed。已有 325–481 行覆盖停止身份、空/部分 receipt、迟到后代、root absent 和未知后代保留，未因本次 CDP 分支而失去这些门槛。

## 4. 验证归属与未决证据

主代理提供的外围结果为：Windows 56/56，WSL 50 pass、6 Windows-only skip；本审查员没有复跑它们，故不将这些数字写作本报告的独立运行结果。

据派发说明，1935 真实双版本运行已取得正文、链接及进程停止证据，但端口检查被 NotFound 误判；本报告未读取该运行原始回执，未把该转述提升为独立实测证据。新的 1945 运行刚启动，最终结果未知；本审查未启动、观察或等待它。必须在其结束后读取两版本结果、清理/CDP 状态、正文/链接覆盖与源 hash，才能判断真实验收。

**不宣称 GUI 已完成，不宣称 B19-T03 已完成。runner/test 任一 SHA-256 改变后，本报告不再自动适用。**
