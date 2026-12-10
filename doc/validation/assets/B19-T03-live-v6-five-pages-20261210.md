# B19-T03 真实五页 v6 首跑结果（2026-12-10 晚间）

结论：**真实 live v6 已跑通两页（34、35 确认），另三页失败，run 终态 needs_review，未导出**。本轮不构成闭环通过。

## 固定对象

- 源码 `b2c18ff…`；安装版 `C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-b2c18ff`（desktop `51fa0b4c…`、cli `243183d4…`）。
- 运行 `06a1a581-365d-4da7-8a34-5b2a8156f069`，项目 `D:\Noetome\.artifacts\b19-t03\ui\projects\b19-t03-b2c18ff-live-20261210-1950`，证据根 `…\evidence\pdf-b2c18ff-live-20261210-1950`。
- run 配置：`transport_mode=live`、`model=DeepSeek-Flash`、`request_timeout_ms=60000`、`max_output_tokens=8192`、`max_chunk_bytes=6000`、`request_strategy_version=6`；`config_sha256=1803d1ec…`。

## 逐页结果（compile.sqlite）

| 页面 | 单元状态 | attempt | 事实 |
| --- | --- | --- | --- |
| 34 | confirmed | accepted | 请求/响应/收据三方 SHA 齐全 |
| 35 | confirmed | accepted | 同上 |
| 36 | failed | failed | `failure_code=COMPILE_PAUSED`，`response.bin` 0 字节 |
| 37 | failed | failed | HTTP 200（4,804 B），`COMPILE_EVIDENCE` |
| 38 | failed | failed | HTTP 200（3,784 B），`COMPILE_EVIDENCE` |

## 两个根因

1. **索引跨度超出上限（页 37、38）**。v6 合约是每段最多 4 个连续锚点、384 字节（`indexed_anchors.rs:5-6`）。保存的请求/响应按同一算法复算：页 37 第 14 个 atom 引用锚点 79–96（18 个），页 38 第 3 个 atom 引用 17–21（5 个）。验证直接拒绝整个单元，同一页其余合规 atom 也一并作废。这是模型未遵守上限，但产品对单条超限的处置是整页失败，且没有针对性重试或降级。
2. **暂停把在途请求判成永久失败（页 36）**。驱动在 2 个单元确认后点击暂停；页 36 的在途 attempt 以 `COMPILE_PAUSED` 收尾、响应 0 字节，恢复后没有重新排队，于是终态保留 failed。暂停语义与「可恢复」不一致。

## 预算与暂停恢复

- 预算窗口（step 09）：accounted 1,482,795、pending 814,909、remaining 7,702,296、approved 10,000,000；暂停边界前后守恒检查全部 PASS，`budget.product_matches_ledger` 未发现重复记账。
- 暂停/重启/恢复链路 PASS：drain 4,211 ms、前缀保留、确认单元基线保留、attempt 不可变。

## 驱动缺陷（已修，未重跑）

query-evidence 阶段断言 `evidence.page_object.page_sha256` 非空，但产品 page 对象本就没有该列（`export.rs:1476` 注释明确「page JSON 本身没有 page_sha256 列」），导致真实失败被误报为查询阶段错误。已改为比较 `page_number` 与 `page_revision` 与语料行一致，并以 `evidence.page_sha256` 对齐页面摘要；驱动现为 237,581 字符 / SHA `71fc7116…`，`node --check` 通过。

## 未验收

同快照一致导出、Obsidian 双版阅读、卸载/重装生命周期；页 37/38 的严格证据通过、页 36 的可恢复暂停均未达成。旧失败 run `1281b9e5…` 未动。
