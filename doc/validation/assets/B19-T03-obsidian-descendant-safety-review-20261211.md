# B19-T03 Obsidian 后代进程安全独立审查（2026-12-11）

- Timeline：`tree-dac5e8893bc2ff33` / `reading-acceptance`；审查员：`descendant-safety-report`。
- 权威只读树：`/home/lyinn/project/Noetome-mainline`。
- 本报告是此前 `descendant-safety-review` 最终 GO 的独立记录，不取代真实阅读验收。
- **结论：GO，仅限下列固定哈希的静态代码与离线测试设计范围；本轮 P1 已闭环，无剩余 P1。不是 B19-T03 总结论，不是 GUI 通过结论。**

## 1. 审查对象与范围

本轮在写报告前两次计算 SHA-256，均与委派指定值精确匹配：

| 文件 | SHA-256 | 规模 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `016000622b93dca590934cae31c0a2cbbe59d06fd8cb002bec63af5afb1493ca` | 1056 行 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `16160ff0bfd1cb7a717673b4cc78b36c3316c91f3300cc1c78f5d195f8eaf613` | 513 行 |

审查范围为 Windows 隔离 Obsidian 启动后的进程观察、CIM 身份与命令行检查、迟到后代归属、停止/轮询、CDP 关闭和失败持久化；同时静态检查相应离线断言及源、链接、隔离保护没有因修复被删除。

本轮遵守只读/报告边界：不运行 GUI，不启动 runner 或测试，不操作其他进程；不修改 runner、测试、模型、OpenViking 或 Git。除本报告外没有写入项目文件。审查员未复现主代理执行结果。

## 2. P1 闭环核对

### 2.1 root 缺失失败，禁止无根回退

- `observeSpawnedTree` 从 root 记录直接校验身份，再建立以实际 spawn PID 为根的邻接表；候选只有在链上到达该 PID 才进入 `records`（runner 565–586）。
- root 不存在、身份不匹配或候选/父记录缺失均抛错；未采用“root 不存在就按 profile/exe 扫描”的回退。测试 379–396 明确断言拒绝无根记录。
- 初始观察按 `Date.now() - 2000` 只作为候选窗口，root 身份必须再与启动后取得的 `CreationDate`、exe 精确核对（runner 823–838），不因此绕过 root 强制。

**判定：闭环。** root 缺失不再能被解释成空后代或清理成功。

### 2.2 迟到 child、caller PID 与完整 parent 链

- 每轮按 `CreationDate >= rootStart - 2s`、同 exe 和命令行 `--user-data-dir` 精确标记选择候选；边界允许引号或无引号形式，但对 profile 做正则转义（runner 529–539）。
- 邻接表按 `ParentProcessId` 组织；匹配 child 通过 `candidate.pid === child.pid || candidate.parentPid === child.pid` 接纳，并记录 `descendantPid`、`descendantParentPid`、`observedBy`（runner 575–580）。因此可保留 caller 的迟到子进程及其继续向下形成的 parent 链。
- 测试 270–316 覆盖先发现 child 再发现其父 caller、64 深度链，以及脱离 root 的 caller/child 不得被接纳；第 336 行断言 root 不存在时不得接受 caller。

**判定：闭环。** 当前实现保留迟到后代，不以单代或瞬时快照代替链验证。

### 2.3 PID/exe/CreationDate/profile 与 root creation 强制

- root 启动后立即单独查询 `ProcessId=child.pid`，强制要求规范化 CreationDate 为正数且 exe 大小写不敏感匹配，再进入 tree 观察（runner 632–639、823–838）。
- 所有候选及已观察后代按 PID + CreationDate + exe 复核；停止前再次实时核对同样身份（runner 661–691）。profile 作为 CIM 选择候选的必要条件，并保留在观察记录中。
- `normalizeCimCreationDate` 处理 CIM `/Date(...)/` 的 UTC 毫秒值；无效/未来 creation 会被拒绝。真实 Windows 辅助回归还固定 root creation、错误 exe 和 profile-other 反例（test 454–478）。

**判定：闭环。** PID 复用、错误可执行文件、无 creation 或错误 root creation 均 fail closed；不是仅凭 PID 清理。

### 2.4 previous history 与失败证据

- 若上一阶段失败仍继续到 stop，会记录“previous stage failed”并强制 `pass=false`，不会被后续清理覆盖（runner 650–659）。
- `persistFailure` 将 previous 的 failures 与当前 failure 合并并强制 `pass=false`（runner 458–471）；测试 232–239 验证原始错误和清理错误均保留。
- 顶层失败要求新的 EvidenceRoot 或明确的未创建标记，拒绝覆盖既有证据；对应断言见 runner 1028–1036、test 241–254。

**判定：闭环。** 历史失败、清理失败及证据写失败不会伪装成通过。

### 2.5 CIM query/run 注入、失败与 64 深度

- PID 是 Node 返回的数值并另行强制整数校验；exe 使用单引号翻倍转义；profile 在 PowerShell 字符串中转义并在正则中 `[regex]::Escape`；createdAt 由 runner 的 ISO 时间生成，而非拼接外部原始命令（runner 529–539、626、632–639、690）。
- CIM 调用统一经有 deadline、stdout/stderr 捕获、非零退出和错误传播的 `runProcess`（runner 587–610）。CIM 不可用、返回 `null`、非数组或字段不规范均被拒绝；`ConvertTo-Json -Depth 65` 与 64 层链回归一致。
- 测试 284–307 覆盖 64 层；测试 385–410 覆盖 CIM 失败/空结果/未关联候选；test 256–269、412–452 覆盖实际 Node 子进程成功、非零、超时/spawn error、PowerShell 无输出/失败/非零和超时。Windows-only 测试 454–478 覆盖真实 CIM 后代、creation、profile 通配符转义及身份反例。

**判定：闭环（指定静态范围）。** 没有宽口径 taskkill 或未经身份校验的 stop；注入防护和失败分支有对应断言。Windows 真实 CIM 行为仍归属于主代理实测，本审查员未执行。

### 2.6 Stop code 0 不隐藏 remaining/root/CDP

- `stopSpawnedProcess` 只在 root 实时身份仍匹配时停止；先轮询 root 和全部已观察 descendants 至消失，再检查 CDP 端口；任一 remaining、轮询/CIM 错误或 CDP 未关均使 cleanup 失败（runner 647–727、783–800）。
- PowerShell `Stop-Process` 返回 code 0 仅表示命令返回，不直接设置 `remaining=[]`；后续重复查询必须证明 root 与 descendants 均已消失。
- test 318–331 固定 code 0 但 root/child 仍存在，断言两次 stop、`pass=false`、`remainingProcesses.length=2`；test 333–377 覆盖重复确认和 PID 重用拒绝；test 379–452 覆盖 root/child 存活、caller 保留、CIM 错误、CDP 未关和查询超时。

**判定：闭环。** Stop 成功文本/退出码不能隐藏剩余 root、后代或 CDP 连接。

### 2.7 源、链接与隔离未退化

- 源 Vault 无 `.obsidian`、真实目录、manifest/文件 hash、大小、链接/锚点及 frozen identity 校验仍在 runner 162–225；运行后源清单比较仍拒绝删除、修改和未知新增（test 194–210）。
- `collectMetadataCache` 仍按 manifest 用 `app.metadataCache.getFileCache` 读取每篇 TFile，检查 raw/link/embed/锚点并汇总 `recordErrors`；`linkCoverage`、`evaluateLinkCoverage` 仍逐条比较源目标，要求 workspace ready、真实活动 preview 可见及非零几何，而不以左右栏替代正文检查（runner 364–386、876–904、959–986）。
- 隔离 profile/Vault 均为新目录；仅指定版本下 profile 或隔离 Vault `.obsidian` 的 runtime lock 可显式留证跳过，业务证据不可读仍失败；cleanup 失败强制最终失败（runner 103–107、117–160、910–925、1007–1024；test 212–230）。

**判定：静态未见退化。** 此项不是对真实 41 链接或实际阅读效果的通过宣称；最终数量与结果必须读取新执行的回执。

## 3. 证据归属与边界

| 项目 | 可归属结论 |
| --- | --- |
| 主代理提供的实测汇报 | Windows 48 项全部通过；WSL 44 pass、4 个 Windows-only skip。此为委派消息中的主代理结果，本审查员未复现，也没有把旧轮数字当作本轮执行。 |
| 本审查员实际工作 | 只读读取上述固定哈希的 runner/test、项目状态及既有审查文档；只读计算 SHA-256；进行静态逻辑/测试覆盖核对。没有运行测试、runner、PowerShell、Obsidian 或 GUI。 |
| 既有审查文档 | 可见早期 `cleanup-layout`、`gui-behavior` 等报告使用不同旧哈希；它们只能解释修复历史，不能替代当前两个哈希的核对。本报告结论直接绑定本报告第 1 节哈希。 |
| 真实 GUI | **尚未由本报告确认通过。** 委派时必须等待新目录 `D:/NoetomeBuilds/b19-t03-reading-20261211-1838`。本次只读时已观察到该目录及 `1.15.1`、`1.6.7`、`source-link-graph.json`；目录/文件存在不是执行通过，未据此宣称任何 GUI 结果。 |

当前项目状态文件仍显示 B19-T03 进行中，其验收条件明确要求最低支持及执行时稳定 Obsidian 的阅读、安装/卸载/重装和回执；因此本静态 GO 不得用于关闭整个 B19-T03。

## 4. 剩余验收与非宣称事项

1. 必须等新证据根下各版本最终 `result.json`、清理/CDP 状态、链接与源 hash 比较、截图和总指纹，并由真实 GUI 阅读验收单独确认；本报告不预判结果。
2. 本报告不宣称科学正确率、整书/200 原子正式科学质量、完整模型能力、性能、24 小时稳定性或全部 P0 已通过。
3. 本报告不证明真实安装、卸载或重装已完成；这些仍属于 B19-T03 的真实环境验收范围。
4. 若 runner 或 test 哈希改变，本报告不再自动适用，需重新独立审查。

**最终意见：在上述两个固定 SHA-256 的后代进程安全静态审查范围内 GO，无剩余 P1；真实 GUI 阅读通过仍未确认。**
