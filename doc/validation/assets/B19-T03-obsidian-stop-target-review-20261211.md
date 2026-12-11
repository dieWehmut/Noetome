# B19-T03 Obsidian stop-target 独立最终审查

- Timeline：`tree-dac5e8893bc2ff33`；任务：`reading-acceptance`。
- 审查时间：2026-12-11。
- 范围：仅针对下述固定 SHA-256 的 runner/test 作 stop-target 静态最终复核；结论为 **GO，无 P1**。
- 本报告不是 GUI、真实 CIM、真实 spawn 或整项 B19-T03 的通过证明。

## 1. 固定审查对象与证据归属

| 文件 | 只读实测 SHA-256 | 与委派哈希一致 |
| --- | --- | --- |
| `scripts/acceptance/b19_t03_obsidian_reading.mjs` | `5794c791c45d05725743356ccbca12fdc7c1a9cdee1b452b4ba4aeafcd4e68d9` | 是 |
| `scripts/acceptance/b19_t03_obsidian_reading.test.mjs` | `2f1030173614c6fbe09150be2ceea9d498f3bf446163619be0c53c34e8052d99` | 是 |

本审查员按委派记录：WSL 实测 **49 pass、4 个 Windows-only skip**，主代理报告 Windows **53/53**；本审查员没有重新运行这些测试。上述数字不证明真实 Obsidian GUI、CIM 或 spawn 已通过。

历史 `D:/NoetomeBuilds/b19-t03-reading-20261211-1838` 只有 cleanup 失败，**不是 GUI 通过**。新 `D:/NoetomeBuilds/b19-t03-reading-20261211-1904` 据委派正在真实运行，**最终结果未知**；本报告未读取、不预判其结果。

## 2. 逐项复核

### 2.1 observe：previous strict lineage、root absent 与当前身份

- `observeSpawnedTree` 在 523–581 行保留 root 缺失时的既有严格验证历史：528 行要求 previous 每项均有整数 PID/父 PID、可解析 CreationDate、匹配 exe/profile；557 行处理 root absent；578 行保留该历史供后续图谱使用。
- 快照经过 PID 正整数、CreationDate、executable 和 profile 校验；优先 `created` 根，缺失时才按 expected root identity 回退，身份不明即抛错（534–556 行）。
- BFS frontier 覆盖多层，不以单层父进程代替；同代晚到 child 若 current identity 匹配仍会入队，未匹配则剔除（562–577 行）。579–581 行仅返回当前 CreationDate/exe/profile 仍匹配已验证历史的记录。
- 对应测试含 root absent、BFS/late child、current identity、CreationDate 及 exe/profile 复用防御；未发现本项退化。

### 2.2 stopVerifiedTargets：逐目标、receipt 与 fail closed

- 705–727 行把已验证目标序列化为期望身份，PowerShell 对**每个 PID** 再取 CIM，并同时复核 CreationDate、ExecutablePath、profile regex；不匹配返回 `identity-mismatch`，不是盲目 Stop-Process。
- 728–747 行在同一调用收口：`code !== 0` 失败；code 0 但 stdout 空白失败；JSON 无效/缺项/多项失败；每个 PID 恰一条 receipt 才继续。`stopped` 只记为已提交停止，`absent` 可接受；其他状态及逐 PID 异常都进入 errors。
- 734 行明确 code 0 不等于进程已消失，最终仍由 CIM 复核。771 行在 stop/查询错误或未知时保留未验证 descendants 占位，绝不凭空生成空进程列表。
- 测试覆盖空 receipt、部分/错误 receipt、identity mismatch、exit 0 但 stdout 空白、查询失败 fail closed。

### 2.3 root absent、root+children 顺序与最终清理

- 750–755 行仅在 root 查询已知且 root 为 absent 或当前身份匹配时停止；absent 分支仅传 verified descendants，存在分支传 `[...descendants, root]`。
- 该数组保持 **leaf-first、root 最后**，并经同一个 `Stop-Process` PowerShell 脚本处理；不是分轮 root 优先或杀死 root 后放弃 child。
- 759–775 行持续复查 descendants/root，root identity 改变仍报错；777 行仅对已确认列表求 remaining，未知保留占位。
- 778 行仅在 root absent 时补记 `exitObserved`；779–782 行要求 root/children 为 0、CDP loopback listener 已关闭且无错误才令 cleanup.pass 为真。978–980 行将 cleanup、exitObserved、remainingProcesses、portClosed 任一失败接入最终失败，未被 swallow。

### 2.4 源 43/41、正文截图、隔离与 hash

- 1031 行冻结来源 path、runId `aeedb009-610b-41fc-b73c-7fbf6e133965`、manifest `c4ee2763fcc001bfd3bea868febb4c3550f2a8cfd61458fe159890bc4fe97975`，并要求 `files:54、markdown:43、internalLinks:41`。
- 856–857 行先复制并比较完整隔离 Vault；870 行保存 sourceManifestSha256；1047–1048 行每版本后再比 source inventory；最终 1029–1030 行仍要求新 EvidenceRoot 且排除 protected paths。
- 正文读取校验 active leaf、preview、目标标题/block；每条内部链接执行打开、DOM、截图及格式核验。970 行要求实际 attempt 数等于 sourceGraph 41；缺链接/截图覆盖、metadata 43 不一致、正文格式缺失均进入 failures（962–974 行）。
- 隔离目录、逐链接截图与源前后清单 hash 比较未见退化；但真实结果仍以最终新证据回执为准。

## 3. 结论与边界

**GO，无 P1（仅限上述固定哈希的 stop-target 静态审查）。** 未发现破坏已验证后代停止、PID 重用防御、root absent 收口、最终 CIM/CDP 失败收口、源隔离 hash 或 43/41 正文证据链的 P1 问题。

仍需真实 1904 最终回执确认两版本 GUI、43 正文/41 链接、清理和源 hash；本报告没有启动或等待该运行，不将历史 1838 的 cleanup 失败误作通过，也不将代码/测试 GO 扩大为 B19-T03 全部验收通过。哈希改变后须重新独立审查。
