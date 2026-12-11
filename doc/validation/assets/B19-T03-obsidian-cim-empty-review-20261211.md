# B19-T03 Obsidian CIM 空结果历史审查与 pin 交接

- Timeline：`tree-dac5e8893bc2ff33`；任务：`reading-acceptance`。
- 日期：2026-12-11。
- 本文件只记录 `cim-empty-result-review` 的历史适用版本与结论，并明确交接给独立的 `cdp-notfound-review`；**不是最新候选的 GO，也不宣称真实 GUI 或 B19 完成。**

## 1. 历史 CIM 空结果审查：适用 pin 与结论

主代理指定的历史审查基线为：

| 文件 | 历史 runner/test SHA-256 | 本轮状态 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `32cb4ac086e4858f97f04722121b5cb1c18d4a79ebb57f1fe3362853c9dc962e` | 本轮开始时实算匹配；此后由主代理变更 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `93ae251f6b79d9182c17b3679c27709963909179a7d33b63165e51d028bf76b0` | 本轮开始时实算匹配；此后由主代理变更 |

**历史 `cim-empty-result-review` 结论：GO，P1 = 0；仅适用于上述历史 pin 的 CIM 空结果及停止回归静态审查。该 GO 不自动套用到任何后续 runner/test，也不等于 GUI 或 B19-T03 通过。**

当时实读到的关键逻辑如下，行号均仅指上述历史 runner/test：

- runner 532–542 行：要求 `result.code === 0` 且 stderr 为空；空 stdout 归一为 `[]`；其他成功负载先解析再要求数组；数组元素必须为非空对象、日期合法且 PID 不重复。错误、非数组及坏 JSON 均抛出 `CIM query failed`，不能静默成为空表。
- runner 769–782 行：查询失败保留身份占位，停止后合法空表才允许 root/descendants 收口；remaining 不丢弃未知占位，CDP 未关闭、root 未确认退出或查询错误仍不通过。
- runner 705–755 行：停止仍逐 PID 校验 CreationDate、exe 和 profile，逐项校验 receipt；已验证 descendants 先停、root 最后，root absent 时只处理已验证 descendants。
- test 466–501、575–589 行：覆盖成功空结果、查询错误、坏负载、root/descendant 停止收口及 receipt 异常。历史测试结果为审查员 WSL **50 pass、5 个 Windows-only skip**；这是主代理提供的归因结果，不是本轮重新执行的测试。

根据主代理最新说明，历史真实 1923 的 root + 3 children 已停止，却曾因空表语义被误判失败。此背景只说明历史修复动机，不是当前版本的运行通过证明。

## 2. 最新候选：独立 pin 与审查范围

本报告写回前，只读实算当前候选为：

| 文件 | 本审查员实算 SHA-256 | 主代理给定候选 pin 一致 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `6dcf04b509d0acedd7918a600a5e58b6ef12844aa2e5abe3b21a0c06fc616a0a` | 是 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `66f5fe7eeab63fd47d210e2ba41adeaeae76c8697c8d2bb22636215c84798499` | 是 |

当前 candidate 的审查归属为 **`cdp-notfound-review`**，而不是本文件代表的历史 `cim-empty-result-review`。主代理提供该候选 Windows **56/56**；本审查员没有重新运行 Windows 测试，也没有运行 Obsidian/GUI。

当前候选仍可见与空结果边界相关的实现，但其独立验收须由对应审查完成：

- runner 533–536 行：成功、stderr 空时，stdout 为空字符串或 JSON `null` 归一为 `[]`；空数组保持空表；其他负载必须是数组。解析失败明确抛出 `CIM process-table JSON invalid or incomplete`。
- runner 728 行的停止 receipt 要求 `expected.length > 0`，空停止目标仍拒绝。最终停止身份、leaf-first、receipt、remaining 与 CDP 收口应在最新 pin 上单独核验，不能以本文件历史 GO 代替。
- runner 782–785 行：真实 PowerShell `Get-NetTCPConnection` 在 `127.0.0.1`、指定 port、Listen 状态下检查端口；仅 `CmdletizationQuery_NotFound,Get-NetTCPConnection` 被解释为无监听，其他异常仍失败。端口关闭、remaining 为空、root 已退出且无错误共同决定 cleanup。
- runner 882 行继续使用 loopback CDP 连接；没有从 `browser.process()` 获取或停止进程。代码存在和测试计数均不证明真实 GUI 已成功。

## 3. 真实运行状态与禁止扩大结论

- 主代理记录真实 1935 仅出现 **NotFound port 错误**。该失败不能改写成真实阅读、停止或端口验收通过，也不证明后续候选已经重跑成功。
- 后续真实 PowerShell NotFound、`Get-NetTCPConnection` 匹配及真实测试的验收由主代理/`cdp-notfound-review` 负责；本报告不跟踪新 GUI，不等待或预判新运行。
- 本轮只写本报告，没有修改 runner/test、模型、OpenViking、Git、GUI 或进程。报告中的两个版本组严格分开：历史 GO 仅属于历史 32cb…/93ae… pin；当前 6dcf…/66f5… pin 只作归属交接，不套用该 GO。
- 不宣称 Obsidian 真实 GUI 已通过、B19-T03 已完成或整个 B19 已完成。
