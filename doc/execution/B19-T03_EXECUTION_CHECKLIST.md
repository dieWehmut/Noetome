# B19-T03 执行清单：一致导出、同源安装版章节闭环与阅读验收

## 当前状态（2026-12-01 19:05 +08:00）

- 批次：B19。B19-T01、B19-T02 已完成并推送；B19-T03 是唯一 `in_progress`。
- 分支：`codex/b19-t03-export-consistency`，HEAD `0f8cd60`（B19-T02 收尾提交）；`main` 仍为 `162381c`。
- 未提交改动：`Cargo.lock`、`crates/noetome-cli/Cargo.toml`、`crates/noetome-cli/src/production_compile/{export.rs,store.rs,store_tests.rs}`、dev-log 4 个文件、本清单（未跟踪）、`doc/validation/B19-T03.md`（未跟踪）。
- 当前目标：`goal-d0919a1e-c16f-469a-8794-0fe91ea12c60`，完成 B19-T03 全链路并用真实安装版验收、更新文档账本、发布 `0.3.0-test.2`。

### 结论摘要

| 项 | 状态 |
| --- | --- |
| 导出一致性实现（快照、staging、no-replace 发布、全量校验） | 完成，WSL production_compile 252 passed |
| 三路对抗审查 | rev-export-b GO；rev-export-a2、rev-export-c 的 P1 已修；P1-1 经 rev-p11-final 只读复核 **GO** |
| 真实导出 + 独立审计 + 独立回读 | 完成（t03 Vault，AUDIT PASS，35,900 checks / 0 mismatch） |
| Obsidian 最低支持 1.6.7 + 当前稳定 1.15.1 阅读最终测试 Vault | 完成（两版 413/413 链接，0 未解析，0 控制台错误） |
| 安装版章节闭环、干净安装/卸载/重装、`0.3.0-test.2` | **阻塞**：本机缺 Windows MSVC 工具链，无法构建 Windows CLI/桌面/安装器 |

## 验收目标

1. **导出一致性**：同一 SQLite 读快照固定 IR/计数；manifest 前实读完整文件集合、大小、SHA、映射、链接；完整快照发布后不得出现 `status=complete` 却无有效 commit 点的目录。
2. **故障与预算**：只写新的测试 Vault；外改、删除、替换、未知新增、映射断裂不报 complete；旧确认不重发；预算与未知预留不丢。
3. **同源安装版章节闭环**：固定同源源码、Windows CLI、桌面程序、安装器指纹；安装版实跑选章、真实模型、暂停、退出重开、恢复、证据查询与导出。
4. **Obsidian 阅读**：最低支持版本与当前稳定版打开最终测试 Vault，全部链接实际解析并打开；实际使用的标题、列表、表格、Wikilink、嵌入、Callout、MathJax、Mermaid、图片、Properties 等格式有 DOM 断言；另用格式夹具覆盖产品当前支持的格式。
5. **安装/卸载/重装**：安装、卸载、重装、再卸载并保存回执；本机已有 0.2.0 安装，工具采用隔离新安装根 + 旧安装全量备份/恢复，不能伪称干净 CI 用户目录，最终文档必须明确这一限制。
6. **收尾**：记录真实交付、质量门与未验收范围；可发布 `0.3.0-test.2`；更新 STATUS/TODO/DONE/tasks.json、NEXT_STEPS、B19-T03 验证文档，检查通过后提交推送。

## 导出实现终态

- `store.rs`：`Store::read_snapshot` 开 Deferred 只读事务，Drop 只回滚；`ReadSnapshot` 提供 summary/config/query/evidence/atom_concept_links；`summary_with_lease` 跳过独立 `active()` 探测；两个新查询先做 `run_directory_in` 归属校验。
- `export.rs`：required → lease → 快照 → 预算 status → destination/parent 身份校验 → verify_source → 私有 staging（`.noetome-export-staging-<uuid>`）→ 写 `compile-export.incomplete.json` → 全量渲染笔记与九个 ndjson → 身份复验 → `finalize_export_with_truth`（PreManifest 全量校验 → 写 complete manifest 临时文件并读回 → 发布 manifest 作为唯一逻辑提交点 → CompleteManifest/Final 复验）→ 删 incomplete → 目录 no-replace rename（Windows `winsafe::MoveFile`，Unix `rustix renameat_with(NOREPLACE)`）。
- 校验覆盖：文件集合/大小/SHA、notes↔note-blocks↔atoms 链接闭合、evidence quote 与 unit excerpt 对 corpus 保存页逐字节绑定、source-locations 的 geometry/regions/source_issues 与保存页逐字段一致、处理范围.md 全正文、atom 概念关联与 `atom_concepts` 表双向一致（P1-1 修复新增）。
- 失败语义：失败不发布 destination，只保留 staging 并写 incomplete；发布后仅删 marker 与尽力 fsync，不再执行可失败校验。
- 测试：`NOETOME_TEST_PYTHON=python3 cargo test -p noetome-cli --lib production_compile --locked` → **252 passed / 0 failed / 742 filtered**（4.12s）。

## 对抗审查结论

| 审查员 | 范围 | 结论 | 遗留 |
| --- | --- | --- | --- |
| rev-export-b | 发布状态机与失败路径 | **GO**，无 P0/P1 | 7 个 P2：失败 destination 标记无身份核对且零覆盖；marker 原地重写非原子；三个测试名/分支 overclaim（已改名其一）；Unix NOREPLACE 在 v9fs 报 EINVAL 无回退；finalize 与 publish 重复写 manifest；失败 staging 无 GC；P3 若干 |
| rev-export-a2 | 渲染保真 | 原 **NO-GO**（唯一 P1：ExportTruth 载入从未读取的字段） | P1 已修（字段与查询删除）；其余逐项核对等价：笔记路径/标题/别名、precise 单章与三段章节、块标记、notes_index blocks、学习笔记链接、append_precise_details 文本、遍历顺序、emitted_atoms 作用域 |
| rev-export-c | ReadSnapshot 与测试强度 | 原 **NO-GO**（唯一阻断 P1-1：attempt_units/atom_concept_links 载入后从不读取，DB 级跨表校验未落地） | P1-1 已修：删除死字段与死方法，新增 `load_atom_concept_truth` 并接入 `validate_export_indexes`；新增两个测试（DB 篡改触发 `COMPILE_EXPORT_INTEGRITY`、持 lease 时 stale running 报 interrupted）；复核：c2 运行约 40 分钟后死亡，精简 c3 亦无收尾消息；rev-p11-final 只读复核 **GO**——比对经 `required`→`read_snapshot` 读 compile.sqlite、逐原子双向比集合、测试真删行且断言错误码与消息、252 passed |

## 已执行检查（2026-12-01，WSL）

| 检查 | 命令 | 结果 |
| --- | --- | --- |
| 格式 | `cargo fmt --all --check` | exit 0 |
| 编译 | `cargo check --workspace --locked` | exit 0（仅既有 warning；production_compile 无 never read） |
| 定向测试 | `NOETOME_TEST_PYTHON=python3 cargo test -p noetome-cli --lib production_compile --locked` | 252 passed / 0 failed |
| 差异空白 | `git diff --check` | exit 0 |
| WSL 全量 lib | `cargo test -p noetome-cli --lib --locked` | 885 passed / 106 failed：失败全在 sidecar_process(64)、pdf_source_model(18)、pdf_parse(7) 等依赖 Windows 进程树的用例，属既有平台限制 |
| Python 套件（WSL python3） | `python3 -m unittest discover -s tests -p test_*.py` | 1393 tests / 49 failures / 19 errors：全部因 WSL python3 缺 fitz、pdfplumber，不作为回归证据 |
| Python 套件（Windows Anaconda 3.12.7） | `PYTHONUTF8=1 python -B -X utf8 -m unittest discover`（在 src2 副本） | 1,439 项 / 76 失败 / 7 错误：失败集中在要求固定运行时 3.12.14 的用例（`PDF_RUNTIME: Python 3.12.14 is required`）与需要构建 CLI 的集成用例；不能当通过 |
| Windows 原生 production_compile | 早前一轮 `cargo test ... production_compile` | 230 passed（含 2 个 cfg(unix) 不计）；该轮在 P1-1 之前，仅作历史对照 |

## 真实导出与独立验证（t03 最终测试 Vault）

- CLI：`C:/Users/Lyinn/AppData/Local/NoetomeBuilds/b19-t02-current-20261126/src2/target/debug/noetome.exe`，45,532,672 B，SHA `d502d12037d5f17310c68badc436ea385c7b65bdc2bf63db7c57a4ddb3479b2f`。
- 导出：run `210dde0b-2f51-4012-8ed5-d2ed64325b9b` → `D:/Noetome/.artifacts/b19-t02-chapter-20261120/vault-indexed-v6-chapter-768-t03`；exit 0，14.398s，无 incomplete；427 文件 / 4,770,891 B；manifest 91,501 B SHA `d14ece51704a4f9c7dc3a03eaf0f1629a073d1476658833ca2c3db5ce53ac347`。
- 独立审计（`audit-new-export.py`，不信任产品 manifest）：**AUDIT PASS**，427 文件 / 426 manifest 条目 / 1227 页 / 125 单元 / 413 原子 / 678 证据 / 413 笔记块 / 23 来源定位 / 124 问题 / errors 0（`D:/Noetome/.artifacts/b19-t03/audit-t03.log`）。
- 独立回读（`ui/lib/independent-readback.py`，从 compile.sqlite/corpus.sqlite 推导）：**passed**，35,900 checks、0 mismatch，页面/单元/概念/原子/证据/问题/笔记块/笔记/来源定位计数全部一致（`D:/Noetome/.artifacts/b19-t03/ui-review/syntax-copy/runtime-data/readback-new-export.json`）。
- Vault 聚合 SHA（算法：按相对路径排序，逐个 `path\0content` 喂入 sha256）：`67e13dcdd82f0c8ec0ae4ca8a0ef50ed859346e8cfb958b12606bdcac7834fbb`。**更正**：早前记录的 `c456d88f…` 无法用该算法在 427 文件集合上复现，本文档以可复现的 67e13dcd… 为准。
- 源 Vault 中曾出现 5 个非导出产物 `.obsidian/*.json`（早前某次 Obsidian 打开所致），已整体移出到 `D:/Noetome/.artifacts/b19-t03/quarantine/vault-t03-obsidian-config-20261201/`，源 Vault 恢复为 427 个导出文件。

## Obsidian 阅读验收（t03 Vault，本轮新跑）

| 版本 | exe | 结果 |
| --- | --- | --- |
| 最低支持 1.6.7 | `obsidian/app-1.6.7/Obsidian.exe`（SHA 2156f15d…） | **PASS**：415 篇 Markdown、413 条链接全部解析并逐个打开 413/413、未解析 0、控制台错误 0 |
| 当前稳定 1.15.1 | `obsidian/app-1.15.1/Obsidian.exe`（SHA c49cdc46…） | **PASS**：同上 413/413、未解析 0、控制台错误 0 |

- 工作副本：`obsidian/vault-t03-1.6.7`、`obsidian/vault-t03-1.15.1`（各 427 文件 / 4,770,891 B / 67e13dcd…）；跑前跑后源 Vault 聚合一致（unchanged）。
- 格式矩阵：headings、lists、Markdown 相对链接 present；tables、callouts、inline/block math、mermaid、images、properties、block IDs、wikilinks、embeds、code fences 均 not_present（本章文本没有这些格式，明确记录为未验证，不声称通过）。
- 证据：`obsidian/obsidian-t03-1.6.7-result.json`、`obsidian-t03-1.15.1-result.json`、`obsidian/shas-t03.json`（28 个关键文件 SHA）、`obsidian/logs/vault-format-scan-t03.json`、各版本 `results-t03/<v>/screens/` 三张截图与 console/pageerror/request-failure 日志。
- 复用说明：`run-acceptance.mjs` 增加环境变量 `NOETOME_VAULT_SOURCE` 覆盖源 Vault 记录，其余参数不变；`finalize-t03.mjs` 负责绝对路径化与 checks 汇总。

## 未执行 / 阻塞项

1. Windows CLI、Tauri 桌面与 NSIS 安装器构建：本机 `vswhere -all -products *` 返回空，`C:\Program Files\Microsoft Visual Studio\2022` 与 `…\18` 均为空目录，全盘无 `link.exe`/`msvcrt.lib`，当前进程非管理员不能静默安装。用户已确认将手动重装 VS Build Tools 2022（C++ 桌面开发），截至 2026-12-01 19:00 仍未安装。
2. 安装版章节闭环（选章、真实模型、暂停、退出重启恢复、证据查询、原生目录导出）与安装版 Vault：依赖 1。
3. 干净安装/卸载/重装/恢复回执：依赖 1；工具 `install/Invoke-NoetomeB19Acceptance.ps1` 仍为 PLAN ONLY，未执行。
4. UI 验收 `ui/native-ui-acceptance.cjs`：静态自测与正负例通过，但未在安装版上真实执行。
5. 发布 `0.3.0-test.2` 与 tag：依赖 1–3。
6. 发布构建脚本 `release/build-release.ps1` 的 P0-1（源码身份可绕过）与 P1 仍未修（build-fixer 子代理中途死亡），须在构建前完成修复与复审。

## 已知限制（不声称已解决）

- 成功路径最后 identity 校验到 rename 之间仍有同用户主动替换窗口；Windows `MoveFile` 无 write-through；目录 fsync 在 Windows 为 no-op；未做真实断电/崩溃注入。
- Unix 发布依赖 `renameat_with(NOREPLACE)`，在 WSL v9fs 上返回 EINVAL（PoC 已复现），无回退路径；Windows 目标不受影响。
- 失败 staging 目录无 GC；marker 原地重写非原子；`record_failed_destination` 无身份核对。
- 预算 status 在快照外实时读取。
- B19-T02 的 run 是 partial/tainted 首轮（needs_review，125 单元中 25 失败），t03 Vault 只是它的真实导出，不代表科学质量门通过。

## 下一轮执行顺序

1. P1-1 已复核 GO；若后续改动涉及导出校验，复跑 252 项与 fmt/check。
2. VS Build Tools 装好后：修 `build-release.ps1` P0-1/P1 → 复审 GO → 在 D: clean worktree 构建安装器 → 分阶段安装到隔离新根 → 安装版 UI 章节闭环 → 对安装版 Vault 跑 independent-readback 与 Obsidian 双版本 → 卸载/重装/恢复回执。
3. 更新 `doc/validation/B19-T03.md`、STATUS/TODO/DONE/tasks.json、NEXT_STEPS；`python scripts/devlog.py complete` 与 `check`；最终提交、打 tag `v0.3.0-test.2`、推送并核对远端。

## 边界

- 不覆盖 B19-T02 的旧运行、旧 Vault、旧预算账本；不重置累计账本。
- 只写新的测试 Vault；不写用户生产 Vault，不扫描未经选取的私人资料。
- 不把 `status=complete`、manifest 存在、构建成功或提交成功当作科学质量通过。
- 安装版未实际执行的部分在文档与账本中保持未验收。
