# B19-T03 真实 Berg 页 v6 离线实现报告

日期：2026-12-09
代理：b19-impl-fix（shared task-3）
仓库：/home/lyinn/project/Noetome-mainline，分支 codex/b19-t03-local-provider，基线 HEAD 9985826
范围：离线实现修复与测试；未提交、未推送（按指令禁止 commit/push）

## 1. 修改摘要

只修改两个源码文件，均在授权写范围内：

| 文件 | 变更 |
| --- | --- |
| crates/noetome-cli/src/production_compile/indexed_tests.rs | 真实页离线测试由 2 个失败修复为全部通过；新增 2 个真实页测试（prepare/decode + 身份/摘要拒绝） |
| crates/noetome-desktop/src/workbench.rs | live 显式 request_strategy_version=Some(6)；local 保持 None；两个测试分别断言 |

### 1.1 indexed_tests.rs

修复了交接时存在的两个失败，并补齐真实页覆盖。真实根因与修法：

1. **fixture 路径**：真实页测试改用 `env!("CARGO_MANIFEST_DIR")` 拼接 `tests/fixtures/b19-t03-berg-pages-34-38`，
   不再依赖 workspace 相对路径。cargo test 以 crate 目录为 cwd，原 `Path::new("crates/noetome-cli/tests/fixtures/...")` 找不到文件。
   返回值为 `PathBuf`（Owned），不产生临时 `Path` 引用生命周期问题。
2. **page_sha256 语义**：page_sha256 是整页保存 JSON 的字节 SHA，不是单元文本 SHA。
   `page-34.json` 是精简、缩进排版的 prepare() fixture（manifest 明确省略 parser/page_revision 与空文本区域），
   其字节不可能等于真实保存摘要。因此不伪造重算，而是使用 fixture 中 `page-34-saved.json` 的真实保存字节
   （去掉结尾换行后 SHA256 = `e087d2b7deb081ded80d9e1e93172419bf3b6b5616023319ceeddd3bcffbbe44`），
   与 `units.json` 的 unit.page_sha256 一致，据此验证生产 `corpus::page_revision` 的字节摘要守卫。
3. **v6 请求体形状**：v6 的 wire input 是 `{"request_id","source_lines"}`，没有 `units[]`/`locator`。
   原断言 `input(prepared)["units"][0]["locator"]["page_index"]` 读到 Null。改为断言 `Prepared.units[0].locator`
   结构（kind=pdf、page_index=page_number-1、parse_id/resource_sha256=page_sha256、region_id/resource_id=unit_id）。
4. **编号区间拒绝**：原 `payload(1,2)` 在真实页上是合法区间（生产 `span()` 允许最多 4 个连续锚点），
   decode 正常成功，断言前提错误。改为真正无效的区间：`(2,1)` 逆序与 `(1, expected.len()+1)` 越界，
   均必须被 `COMPILE_EVIDENCE` 拒绝且不发生原文重定位。
5. **未登记来源 ID**：原断言用 `SOURCE="authored-indexed-source"`，生产 `check_page_number` 先以 `SOURCE_INVALID_ID` 拒绝非 UUID v4。
   改用 `Uuid::new_v4()` 生成格式合法但未登记的 ID，才能真实走到 `CORPUS_NOT_FOUND`。

保留未改：60000ms / 6000 字节 / 8192 输出 / 严格 quote / 预算与 unknown / 旧 run 保护。

### 1.2 workbench.rs

`compile_config` live 分支显式 `request_strategy_version: Some(6)`；local 分支保持 `None`（保留旧默认）。
其余常量未动（max_chunk_bytes=6000、max_output_tokens=8192、request_timeout_ms=60000）。
两个测试分别断言：`absent_local_provider_config_keeps_live_compile_config_verbatim` 期望 JSON 含
`"request_strategy_version": 6`；`local_provider_config_produces_local_openai_compile_fields` 断言 `config.request_strategy_version == None`。

## 2. 实际测试输出

命令（CARGO_TARGET_DIR 独立目录，未覆盖既有构建产物）：

```
CARGO_TARGET_DIR=/tmp/noetome-b19-t03-impl-final cargo test -p noetome-cli production_compile::indexed_tests --lib
```

```
running 27 tests
test production_compile::indexed_tests::real_berg_pages_34_to_38_prepare_decode_and_reject_tampering ... ok
test production_compile::indexed_tests::real_berg_page_identity_and_saved_sha_mismatches_are_rejected ... ok
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 974 filtered out; finished in 0.05s
```

```
CARGO_TARGET_DIR=/tmp/noetome-b19-t03-impl-final cargo test -p noetome-desktop workbench::tests --bins
```

```
running 20 tests
test workbench::tests::absent_local_provider_config_keeps_live_compile_config_verbatim ... ok
test workbench::tests::local_provider_config_produces_local_openai_compile_fields ... ok
test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.63s
```

`cargo fmt --all -- --check`：`Diff in` 计数为 0（仅本代理文件此前不合规，已格式化）。

真实页测试实际覆盖（全部离线，无模型请求）：

- manifest 内 8 个条目字节数与 SHA256 逐项核对（含新增 page-34-saved.json）。
- 5 个真实单元：page_number、source_id、source_sha256、page_sha256、text、start/end byte、bbox、status 与 page JSON 一致；
  regions 文本以 LF 拼接后严格等于 unit.text。
- `indexed_anchors::build` 与 `prepare_with_source_page` 结果一致：strategy_version=6、单请求单元、
  编号切片逐条为 `[序号, 锚点文本, bbox]`、字节区间连续且覆盖全页。
- `provider::decode` 解出 1 atom / 1 evidence，binding 与 prepared.binding 相等，evidence 的 quote/字节区间/excerpt_sha256 来自锚点切片。
- 拒绝：逆序与越界编号区间 → COMPILE_EVIDENCE；request_id 不符 → COMPILE_BINDING；
  page.source_id 冲突 → COMPILE_EVIDENCE；未登记来源 → CORPUS_NOT_FOUND；摘要不符 → CORPUS_PAGE_REVISION_NOT_FOUND。

## 3. 未验收边界

- **未发任何真实模型或网络请求**；未重试/恢复/导出旧 run；未安装卸载；未写生产 Vault；未改 dev-log 账本；未 commit/push；未调用 OV。
- 真实页 fixture 来自只读快照（run 1281b9e5-5981-4fd4-877e-fa69681e59ed），本轮仅做离线 prepare/decode 校验，
  **不证明** 真实 PDF 解析、模型抽取正确率或科学正确性。
- `page-34.json` 是精简 fixture（省略 parser/page_revision 与空文本区域，region ordinal 非连续），
  仅用于 prepare/anchor 路径；生产 `checked_page` 的完整校验由 `page-34-saved.json` 真实保存字节覆盖。
- 仅页 34 有真实保存字节 fixture；页 35-38 的 `corpus::page_revision` 摘要守卫未单独用真实保存字节覆盖。
- 桌面仅验证配置构造与断言，未运行真实桌面安装版流程；live v6 的真实端到端行为未在本轮验收。
- `page-34-saved.json` 由并发代理加入 fixture 目录（本轮未重新生成、未改 manifest 哈希）。
