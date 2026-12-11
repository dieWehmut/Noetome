# B19-T03 Obsidian 真实阅读证据复核

- 日期：2026-12-11
- Timeline：`tree-dac5e8893bc2ff33` / `reading-acceptance`
- 结论：**GO；无 P1。** 本报告是对既有独立 `real-reading-evidence-review` 结论及其实机证据的只读完整性复核，不是一次新的 GUI 执行。
- 真实证据目录：`D:/NoetomeBuilds/b19-t03-reading-20261211-1945`（只读访问路径为 `/mnt/d/NoetomeBuilds/b19-t03-reading-20261211-1945`）。

## 1. 独立只读 hash 复核

复核在写报告前直接读取证据文件，以 Python `hashlib.sha256` 重算，不执行验收脚本、GUI、模型或进程控制，也不修改证据目录。

### 1.1 final 摘要的两种 SHA 必须区分

| 对象 | SHA-256 | 独立结果 |
| --- | --- | --- |
| `summary` 的规范序列化（保持对象键顺序、UTF-8、非 ASCII 原样、紧凑 JSON、无末尾换行） | `cf41ff646642e8639fd1ad2e7478612c260af11a9eb24bd22085cadb1482db53` | 与 `final-fingerprint.json` 声明一致 |
| `final-fingerprint.json` 整个文件的实际字节 | `82adce2b7e241f1643a0bf3be03bc508ecd4371aa08f54eded8d91ba5688dd29` | 与委派记录一致 |

二者是不同序列化对象的不同摘要，不构成 hash 不匹配。

### 1.2 348 项证据逐项核对

- `final-fingerprint.json` 的 `summary.evidenceFiles` 共 **348 项、348 个唯一相对路径**，无重复。
- 逐项重新读取实际文件并重算 SHA-256 与 bytes：**348/348 hash 一致，348/348 bytes 一致，0 mismatch**。
- 清单项均实际存在；证据目录中除 `final-fingerprint.json` 自身外，无未列出的额外文件。因此实际文件总数为 349（348 项清单证据 + final 文件）。
- 此项是路径、字节长度及 SHA-256 完整性检查，不等于逐张图片的视觉语义审查。

## 2. 源材料与工作 Vault

- 源 manifest SHA-256：`c4ee2763fcc001bfd3bea868febb4c3550f2a8cfd61458fe159890bc4fe97975`。
- 同源输入为 **54 个 payload + 1 个 manifest = 55 files**，其中 **43 个 Markdown**。
- 独立按 final 清单中的 55 项源文件记录，分别核对 `1.6.7/vault` 与 `1.15.1/vault`：两版均 **55/55 hash 与 bytes 一致，0 mismatch**。
- 两版结果中的 `vaultComparison.pass` 均为 `true`；`changed`、`missing`、`unexpectedAdditionalFiles` 均为空。记录的 `.obsidian/*` 属运行时文件，不改变上述同源 55 文件一致性结论。
- 结论：**source 与两版工作 Vault 的受验内容保持一致（unchanged）**。

## 3. 两版真实阅读验收记录

| 验收项 | Obsidian 1.6.7 | Obsidian 1.15.1 |
| --- | --- | --- |
| `run/result.json` 实际 SHA-256 | `e749579753955d1ff2a8468027d504486b20fcf9d015d9a0dc3d1778378f5576` | `7c8ba0ef02a9092d79eb01bc02b3952b237edc448d51936938e3206887df407b` |
| 总结论 | PASS | PASS |
| metadata | 43 条 | 43 条 |
| 唯一链接目标 / 已打开 / 已渲染 | 41 / 41 / 41 | 41 / 41 / 41 |
| unresolved / anchorMissing / openFailure | 0 / 0 / 0 | 0 / 0 / 0 |
| 截图 | 43 张、43 个唯一 SHA；逐项 hash/bytes 与 `screenshotEvidence` 一致 | 43 张、43 个唯一 SHA；逐项 hash/bytes 与 `screenshotEvidence` 一致 |
| console / page / request failures | 0 / 0 / 0 | 0 / 0 / 0 |
| `failures` / `runtimeFailure` | 空 / null | 空 / null |
| 工作 Vault 比较 | unchanged / PASS | unchanged / PASS |

两版 `linkCoverageExecuted=true`，`screenshotBijection=true`、`attemptBijection=true`；43 张截图对应 43 条 metadata（含索引与范围页），其中 41 个唯一链接目标均记录为 `opened=true`、`rendered=true`。

## 4. 进程清理记录

对历史记录进行只读核对，未重新启动或停止任何进程：

- 两版均记录 root 进程及 **3 个已证实的子进程**，共 4 个定向终止项；`remainingProcesses=[]`（remaining 0）。
- `browserClosed=true`、`exitObserved=true`、`portClosed=true`、`dynamicCdpPortClosed=true`、`cleanup.pass=true`，`errors=[]`。
- 清理 scope 为 `only_this_spawned_pid_and_proven_descendants`，记录支持本次 root + 3 children 已停止、CDP 已关闭。

## 5. 可执行文件与自动化依赖 pin

- 1.6.7：`Obsidian.exe` 记录/预期 SHA-256 为 `2156f15d12da8cc292fe0cc1884f32410fa187fede67beb6102cfcdc6442fbe2`，版本匹配。
- 1.15.1：`Obsidian.exe` 记录/预期 SHA-256 为 `c49cdc4621c3817e52c525517ae9698646002b68577ff58e787464e057167fcb`，版本匹配。
- 委派验收记录给出的 Playwright lock pin `98796e…`、阅读脚本 pin `6dcf04b5…` 与执行验收记录一致，原样保留。
- final 摘要另记录 Playwright 入口 `index.mjs` SHA-256 `a0f5715ea22354f922791a9c53dc012d5d5c067ff9cc4cd35ffb7cd272071a9f`，以及 `playwright` / `playwright-core` 包文件清单。
- 本轮未运行 Obsidian、Playwright 或脚本，因此上述 pin 复核是对验收记录与证据清单的核对，不是重跑产生的运行时证明。

## 6. 范围限制与验收判定

1. **未逐张审查 86 张截图的视觉语义**；已核对两版共 86 张 PNG 的路径、hash 与 bytes，以及每版 43 张截图唯一性。
2. **未重跑 GUI**，不重放 Obsidian 阅读流程，也不产生新的运行日志。
3. 本结论只覆盖证据完整性、同源 Vault 一致性及两版真实阅读验收记录；**不代表科学内容质量已经验收，也不代表全部产品功能已经验收**。
4. 独立 `real-reading-evidence-review` 的判定原样记录为：**GO，无 P1**。在本报告声明的范围内，未发现推翻该判定的证据。

## 7. 本轮写入边界

仅写入本报告；未改其他文件，未执行 Git 写操作，未操作 GUI、模型、OpenViking 或进程。报告 SHA-256 由写入后的实际文件计算并另行回报。
