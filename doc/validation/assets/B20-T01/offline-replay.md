# B20-T01 保存请求、响应与回执离线回放

2026-12-12，WSL，按 [冻结判据](retest-freeze.md) §7.1 实测 **L1 48/48 通过**。23 个成功对照与 1 个修复单元在新库确认，另外 24 个单元按预期失败。旧 run 仍为 `needs_review / finished / IR 100`。本轮实际模型调用、消耗 token、网络请求均为 0。L1 为事后登记的工程回归，不是 L2、人工签署、整章质量或科学正确率验收。

## 复现入口

从仓库根运行，需已缓存 Rust 工具链和依赖、Python 3 及获准读取的原项目。只运行 Rust 测试不含 Python 的持久 ID 对照与原库复核，不能单独判定 L1。

```bash
python3 -B scripts/b20/extract_t01_fixtures.py
python3 -B -m unittest discover -s tests -p 'test_b20*.py' -v
RUSTUP_NO_UPDATE_CHECK=1 cargo test --offline --locked -j1 -p noetome-cli --lib -- --test-threads=1 domain::tests:: fixture_plan::tests::all_display_fields_reject_raw_markdown_links_images_and_definitions production_compile::indexed_tests::indexed_ production_compile::store::tests::indexed_saved_response_recovers_the_selected_repeat_without_new_request production_compile::store::tests::malformed_late_atom_and_edited_originals_do_not_leave_partial_ir
```

- 第一条在 `/tmp` 新建仅当前用户可访问的空目录，按冻结 SHA 抽取资料副本及 48 套原件，调用 `cargo test --offline --locked -j1 -p noetome-cli --lib production_compile::replay_tests::b20_t01_replay_frozen_samples -- --ignored --exact --test-threads=1 --nocapture`。每条打印层、unit、request、实际结果；回读隔离库比对后清理临时目录。旧版 `--out` 接口已取消。
- 本次针对性修复后执行：`cargo test --offline --locked -p noetome-cli --lib domain::tests` 5 项通过；第一条脚本的 Rust 回放 1 项通过，逐条 48/48，耗时 10.6 秒，清理前临时文件 67,196,590 字节（非峰值）。Rust 1.98.1 `rustfmt --edition 2024 --check` 检查 `domain.rs`、`replay_tests.rs` 通过，限定范围 `git diff --check` 通过。此前 Python 7 项、Rust 聚焦 32 项通过，本次未重跑这两组、全量工作区、Windows、桌面或模型基线。
- 调试记录：首次编译 `u64` 无 `ToSql`，改为受检 `i64` 转换。首轮 S4 外层错误文案断言失败，定位到 `expand_indexed` 合并错误，改验原始编号、底层 `span` 原因和外层码。随后 Rust 通过，但隔离库有已提交 WAL，按不可变快照读被拒；改为仅对隔离库用正常 `mode=ro` 读取 WAL。修正后完整复跑通过。

## 样本与来源绑定

原项目 `/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project/`；项目 ID `01ea1009-537f-4dfa-8235-50e72c8a3a51`，run `210dde0b-2f51-4012-8ed5-d2ed64325b9b`，策略 v6，物理页 34–56。对三库先验文件 SHA、项目 ID、运行身份、范围摘要、来源 PDF、23 个 `source_id + page_number + page_sha256` 历史版本及单元原始 JSON 摘要逐项核对。缺页不回退。以 125 个唯一 unit 的 attempt 和 issue 复算 25 个失败全量及每页 `ordinal` 最小的 23 个 accepted，对齐冻结 unit/request/层、页序、状态、失败码及原件指纹。其余单元仅用于核对页切分，不回放。

| 固定输入 | SHA-256 |
| --- | --- |
| `freeze-manifest.json` | `c8d6b70bd8be4bbe2d8b64a2edff4ec8a909a01fe4a6a035c36019f73d357c04` |
| `retest-freeze.json` | `5dd61a92bd9a375834d66a77e45bd70b7808bacec12572c4cc27cc35890187f4` |
| 临时索引（Rust 独立固定） | `8fdcb7c6bb7920c94ad8bded963037ec9d88a8315efd0790f7dc1297641c6364` |

## 请求策略与明文规则分开验证

| 项 | 保存请求 / 历史策略 | 现行策略 |
| --- | --- | --- |
| 模型字段 | `deepseek-flash` | `DeepSeek-Flash`；仅 ASCII 大小写不同，48/48 |
| 系统指令 UTF-8 SHA-256 | `f71c4ec02a6278814658ccddec3d098b2c1401ef89e598e36d16fc1c2c80f0d8` | `b334de4d24ed34f56757ba140e499b1f8506a3de38092de2babb4b0c0a0a769b`；逐份比较实测 `prompt_drift=48`（48/48），仅作观测，零漂移也不影响 R1 判定 |
| S5 保存请求走 `finish` | 隔离库中重建旧策略，修复后提交成功 | 实测 `COMPILE_REQUEST_CHANGED`；不允许原地恢复时改写旧请求 |

`provider::prepare_with_source_page` 先按当前配置生成请求；`#[cfg(test)]` 的线程局部历史策略只在本测试的指定请求中复原已钉住的旧系统指令与模型大小写。实际写入隔离库的是保存的 `request-body.json`、`response.bin`、`receipt.json` 字节。新建项目、run 和合成预算只供 `finish` 离线结算历史回执，未调用发送入口。生产 `finish`、`Store::commit_batch`、请求字节校验、编号范围约束均未放宽。

旧明文规则按 `ffed031` 的行为复现：仅测试线程关闭所有相邻方括号例外，真实 `provider::decode` 对同一 S5 响应返回 `EXTRACT_KNOWLEDGE`。这是当前测试二进制执行旧谓词，不声称在旧提交树运行不存在的测试。历史 `ea0ad14` 全放行、`84f2145` 只看左组、`240901a` 双侧形状启发式均不作为本次通过依据。

明文例外只接受紧邻、非嵌套的两组平面化学式，每组至多 32 个 UTF-8 字节、1–8 个大小写准确的元素符号，每个符号可带 1–99 的 ASCII 或下标数字。至少一组以 `+`、`-`、`−`、`⁺` 或 `⁻` 表示电荷，符号前可有一位正整数上标；中性组至少含两个元素符号，避免把 `[B2]` 等标签当作化学式。允许 `[K+][Cl-]`、`[Ca2+][Cl−]`、`[Mg²⁺][SO₄²⁻]` 及 `[H+][H2O]` 等。拒绝 `[A1][B2]`、`[H+][x]`、伪元素、空/隔空标签、追加引用、图片、链接与定义。只校验语法，不判断化学有效性，也无法区分与有效浓度式逐字相同的 Markdown 引用。

## R1–R8 实测

| 判据 | 结果 | 核验 |
| --- | ---: | --- |
| R1 | 48/48 | 验证请求、响应和回执摘要。现行重建的用户消息整体逐字节相同，含 `request_id`、`source_lines`；仅复原表中两字段即与保存请求整包字节相同，包含角色、消息顺序和其余信封。 |
| R2 | 23/23 | 真实解码、提交并回读。按 `(request_id, local_id)` 分类型将新库 UUID 一一映射到旧库 ID，再比单元候选内容、概念引用、证据链接和量值；102 原子、102 概念、138 证据全部一致。 |
| R3 | 13/13 | 原回执 `status=null, complete=false`，响应实存且 0 字节；走 `finish` 传输失败分支，外层 `COMPILE_REQUEST_FAILED`，逐单元 issue `EXTRACT_TIMEOUT`，均无批次。未模拟真实等待。 |
| R4 | 9/9 | 旧规则解码、修复后入库路径均为 `EXTRACT_API_INCOMPLETE`。9 条 `length` 且 `completion_tokens=8192`；推理明细 8192 有 5 条、8116 有 1 条、缺明细 3 条。8 条 content 与推理内容相同，p45 另 1 条是截断 JSON 前缀，**175 字符、217 UTF-8 字节**；完整 JSON 0 条。 |
| R5 | 1/1 | 合法非空响应解出空 `atoms`；`finish` 返回 Ok 但单元失败，issue `COMPILE_NO_ATOMS`，无提交。 |
| R6 | 1/1 | `4e759fff-b893-4f42-8541-b522f30d6144` 全选两个编号，底层 `span` 拒绝整段，旧规则解码和修复后 issue 均为 `COMPILE_EVIDENCE`。保存指令禁止多行整段单引，现行指令更明确地禁止多编号全选；本项保留失败。 |
| R7 | 1/1 | `41e292fd-b44b-46ed-8513-05cddb756222`，请求 `0227c091-da10-40a9-b8e0-985225a5a1fe`。旧规则 RED；新规则经 `finish → commit_batch`，attempt=`accepted`，unit=`confirmed`，1 批，4 条原子中 1 条保留目标浓度公式。唯一转绿项。 |
| R8 | 0 漂移 | 旧库 `mode=ro&immutable=1`，拒绝未合并 WAL/journal。前后文件身份、长度、mtime、SHA 和 11 张 run 表逐表摘要一致。旧 attempts/units/issues/atoms 为 125/125/124/413，旧 confirmed 100、failed 25；新库 48 attempts、24 批、IR 24。 |

原库前后相同的 SHA-256：

```text
compile.sqlite 369671a02c8ba264ed3b36b6c785f1b907742f9e1b6108349b3f7474575cf442
corpus.sqlite  fd2bd980eac83e1561064a2b279ea43a14f52f39582c3d3788a9720a856dbaf2
project.sqlite 96171ccacafe4e0adeaa2e4688ef9c76226229c55dd02f2b2a0f510e3ccde46a
```

旧 run 逐表 SHA-256（按 `rowid` 排序的全列行数组，紧凑 UTF-8 JSON）：

```text
runs          3b10f14c6712fd8221d23b6dcd962c8b35f05ff03c864e38f5d1216345b05900
sources       d2ad8cea945f2cb474263a7068439778dd20b7921f8f2629a1dbea954c0ebabb
pages         ca1879bb9d751e78281f408018597c0756c657d6659f02f3f073615439ba0c46
units         41c58b3fbf7f22a31a0b35941d052c92c452da1037763458ab61e2cdc6c33b92
attempts      f2aeb84b5f643816068d0b63219fe5bdc1683c084be3eae52d39a1c21a483923
batches       c0350a08559af807c2c2abb2be40c13b885f19ba8400f95851064609cd3da4f6
concepts      89a3106aa93ee9ba77b4381ba5b922bb923dea92fea82b8c899a3e3a374764fe
atoms         b3e296b5f0daab3fb6fd58c2b902d7ea662406a2c661b4bc6dc8707072c77688
atom_concepts fd3a630ec15063034e5fc5a9a86b2b8940cf7b839f4150c14ce9c7b037406b6a
evidence      acdc7f20b2d5e8c6982bd2c5f51164e930a794bb1b225788988b7c505f122976
issues        114366849faff2f01b36c512071edd3f932e9ecc28e49841992257a3393eefc0
```

本次回放及相关测试文件 SHA-256（`test_b20_replay.py` 为此前测试，本次未重跑）：

```text
43521b6eb50e317bac54b3cdb9a05affda99d7e9df9bbc19f1f001b9c2cc6ed0  scripts/b20/extract_t01_fixtures.py
b79ef51b78bfde2099d19be73f331a031b29b00a33452f54bf40110ae728e0d3  tests/test_b20_replay.py
df516b1cd35ff4e9043c28d4b6a7992bebefc7c3ca1b842043e7848378de1765  crates/noetome-cli/src/domain.rs
28b1f8a4e151ce3af01d8095ac3b863c30bcc233e1d85bfdf811727d181ea222  crates/noetome-cli/src/production_compile/provider.rs
42ed379ce596bd315c70d3e0b7abed3cb3e01903f51ae57a6a3d911587f79479  crates/noetome-cli/src/production_compile/replay_tests.rs
```
