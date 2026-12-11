# B19-T03 Obsidian PowerShell 停止条件独立审查（2026-12-11）

- Timeline：`tree-dac5e8893bc2ff33` / `reading-acceptance`；审查员：`powershell-review-report`。
- 权威只读树：`/home/lyinn/project/Noetome-mainline`。
- **原始指定哈希结论：GO，静态条件/停机闭环审查 P1=0；当时 WSL 离线回归 50 pass / 0 fail / 4 Windows-only skip。不是 GUI 或 B19-T03 完成结论。**
- **并发变化：审查回读时 runner/test 已改变；新哈希不适用原始 GO，且本审查员在新哈希上的 WSL 实测为 50 pass / 1 fail / 4 skip。不能把本文件当作新哈希或最新工作树的整体通过证明。**

## 1. 审查对象、复测与证据归属

本审查开始及报告写入前两次以 `sha256sum` 实测，均精确匹配委派指定哈希：

| 文件 | 指定且实际核验的 SHA-256 | 核验时行数 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `7ad140b30a4aa5572e6266584d74d1a23dd0e5f1744973dc072da6fa28525bca` | 1113 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `194444ad9b3c9596dd7080915e0b64a6d1a12e9243b560ad920835954501ded8` | 640 |

上述两哈希下实际执行 `node --test scripts/acceptance/b19_t03_obsidian_reading.test.mjs`，得到 `tests 54 / pass 50 / fail 0 / cancelled 0 / skipped 4 / duration_ms 701.119335`。跳过项是 descendant observations 的 Windows process identity 测试，以及 real Windows PowerShell/CIM 测试。

**哈希稳定性异常：** 报告初次写毕回读并再次哈希时，其他执行者已并发改写两份源文件；本审查未修改 runner/test。当前读到：

| 文件 | 后续 SHA-256 | 本审查员后续 WSL 实测 |
| --- | --- | --- |
| runner | `32cb4ac086e4858f97f04722121b5cb1c18d4a79ebb57f1fe3362853c9dc962e` | 与 test 一起运行 |
| test | `dcb770a0fe878958810040ff96bf2fa64090bf9e9edac930ae6ec05d5c3bfabb` | `tests 55 / pass 50 / fail 1 / cancelled 0 / skipped 4 / duration_ms 719.707627` |

新失败为 test 515 行 `successful CIM empty results are legal but query errors and malformed output stay failed`：其调用在 runner 526 行触发 `Error: CIM observation requires Windows`，测试未给该新增 case 加 Windows skip/替代。当前条件本身仍是 `if (([DateTimeOffset]$p.CreationDate).ToUnixTimeMilliseconds() -eq [long]$item.creationDate -and ...)`，并新增逐 target `profilePattern`；这说明修改不止 formatting，必须独立验收，不可把原 GO 沿用。

下文第 2–4 节是对**原始两哈希**的静态审查，行号引用原哈希核验时位置。审查员未运行真实 PowerShell、Obsidian/GUI 或 Windows runner，也未操作其他进程。主代理 Windows 54/54 和真实 benign 条件 match 是委派转述，不是本审查员复现结果。

历史 c323/302606 审查和早期 runner 报告使用不同对象/哈希，不能自动覆盖本轮。真实 1916 的 if 成员调用语法失败以及新真实 1923 刚启动均来自委派状态；本审查未启动、等待或读取其最终回执，1923 的结果仍未知。

## 2. 1916 PowerShell 条件语法闭环

当前 runner 729 行位于单个 `Stop-Process` 命令内，最终条件为：

```powershell
if (([DateTimeOffset]$p.CreationDate).ToUnixTimeMilliseconds() -eq [long]$item.creationDate -and $p.ExecutablePath -ieq $exe -and $profileMatches)
```

判定：`([DateTimeOffset]$p.CreationDate)` 先由额外括号形成转换表达式，再在该完整表达式上调用 `.ToUnixTimeMilliseconds()`。三个比较使用 `-and` 连接，整个 if 条件再由一层括号包围。它不再是直接在 `if` 条件中裸写成员调用的错误形式。

这不是删掉时间、可执行文件或 profile 条件来绕过失败：三个条件仍然都必须成立，才会进入 `Stop-Process -Id $p.ProcessId` 与成功 receipt；失败则 `throw`。外层 `$ErrorActionPreference='Stop'` 与 catch 将非零/异常作为停机错误处理，而非成功。

真实 Windows PowerShell 的语法和 benign 完整 match 仍需归属主代理 Windows 实测；WSL 回归本身不能替代该验证。

## 3. 身份边界没有弱化

- **UTC 毫秒：** `normalizeCimCreationDate` 将合法 `/Date(ms[+/-offset])/`、转义形式和 ISO 时间统一成 epoch milliseconds；非法输入返回 null。初始 root 由 `processIdentity` 规范化，后代表记录也先规范化，再进入已验证 history（runner 41–42、69、538–544、558）。
- **stop 序列化：** 每个 target 记录 `creationDate=processIdentity(item).creationDate`、PID 和 profile（runner 702–704），按 `Compress` JSON 序列化后在 PowerShell 内 `ConvertFrom-Json` 读取。数值 epoch 毫秒显式转换为 `[long]`，与转换后的 CIM CreationDate 毫秒等值比较；未改成仅比较日期、秒或 PID。
- **profile：** `matchesProfileCommandLine` 要求精确 `--user-data-dir` 值（支持带引号/无引号，规范化并忽略大小写）；无 profile 的通用函数行为没有被用来跳过 stop 身份校验：`$identity.profilePath` 是 stop 的必需项，PowerShell 侧 `[regex]::Escape($profile)` 用于 `$profileMatches`（runner 506–513、706–711、726–729）。
- **PID/exe/时戳：** 停止集合按 `ProcessId + CreationDate + ExecutablePath + profile` 过滤，要求集合大小不变，缺项/多余项会抛错（runner 722–724）。root 存活时另有 `rootMatches` 的当前身份复核；root absent 只保留已验证 descendants（runner 689–699、750–755）。
- **迟到后代：** tree 查询失败后 `descendants` 保持 null，不能进入停止函数；停止/查询错误进入 `record.errors`，不用空进程数组伪造安全。

## 4. leaf-first、receipt、remaining、CDP 闭环

1. **leaf-first：** 候选按 depth 降序排序（runner 719）；root 存活时以 `[...descendants, root]` 加入同一停止命令，root absent 时不加入旧 root（runner 750–755）。未退化成先杀 root 再丢失后代。
2. **receipt：** 停止命令必须 code 0、stdout 非空且恰为每个 PID 一条 receipt；`stopped` 和 `absent` 以外的状态/错误均记录失败。code 0 只代表命令返回，不直接判定进程消失（runner 728–747）。
3. **remaining：** 停止后重复 `tree + queryRoot`，已知存活 PID 才从 remaining 中排除；未知后代保留占位，root 身份不匹配产生错误。仅在 root absent 时补记 `exitObserved`（runner 759–779）。
4. **CDP：** `portClosed` 来自 loopback port 的真实关闭检查；`cleanup.pass` 同时要求 descendants/root remaining 均为空、CDP 关闭且无 errors（runner 779–782）。runner 978–980 将 cleanup、exit、remaining 或 port 失败接入最终 failures，不会被此前的停止成功覆盖。

离线回归中特别核对了：CIM 时间标准化、code 0 但 root/child 仍存在、重复 CIM 确认/PID 复用、child 消失与 CDP 关闭、注入等待和 deadline、查询错误 fail closed、root exit 不豁免 child、root+descendants 的单命令顺序、部分/空 stop receipts、以及 stop identity 毫秒比较。它们支持本次静态 GO，但不是实际桌面清理通过证明。

## 5. 剩余边界

- 必须读取新真实 1923 的最终结果、两版本 GUI 阅读证据、清理/CDP 状态和源 hash 比较；本报告不预判其结果，也不以“刚启动”或历史回执代替。
- 不宣称 GUI 已完成，不宣称 B19-T03 已完成，也不把真实安装/卸载/重装、全部链接截图、科学质量、模型能力或性能稳定性算作本次已验。
- runner/test 任一 SHA-256 改变后，本报告不再自动适用，需要重新审查。

**最终意见：对上述固定 runner/test 哈希的 PowerShell 完整条件及 fail-closed 静态闭环 GO，P1=0；真实 Windows 运行结果另候最终证据。**
