# B19-T03 五页 v6 第二跑（修复版 53352a9）结果

本记录只描述事实与阻塞，不构成闭环通过。

## 对象

- 源码/构建：`53352a9adc80e8b4d07b483e95b0e4cac7dc0fa0`（含 D1/D2 修复）；安装根 `C:\Users\Lyinn\AppData\Local\Programs\Noetome-B19-T03-53352a9`，desktop `3e9c028c…`、cli `5ce6d656…`，安装收据 `b86b886b…`。
- run：`0aa63b12-fe39-48e1-a91e-f86c5b3ea5b9`，终态 `needs_review`；证据根 `…\evidence\pdf-53352a9-live-20261210-2057`。

## 逐页事实（receipt.json）

| 页 | 结果 | 细节 |
| --- | --- | --- |
| 34 | failed | `EXTRACT_TIMEOUT`，0 字节，请求发出 21:09:27，恰好 60 s |
| 35 | failed | `EXTRACT_TIMEOUT`，0 字节，21:10:27 |
| 36 | failed | `EXTRACT_TIMEOUT`，0 字节，21:11:27 |
| 37 | confirmed | HTTP 200，4,408 B |
| 38 | confirmed | HTTP 200，2,612 B |

## 判定

- D2（超限跨度不再整页作废）在本跑生效：页 37/38 通过，前次它们因 18/5 锚点跨度整页失败。
- D1（暂停不掐断在途请求）本轮未被触发：驱动在两次确认后才点暂停，而本跑 3 次超时后已达终态，驱动以 `RUN_FINISHED_BEFORE_PAUSE` 退出。
- 剩余阻塞是**上游 60 s 超时**：三页连续 60 s 无响应，属服务端延迟；既有约束要求保持 `request_timeout_ms=60000`，当前实现不重试，超时即判该单元 failed，run 收束为 `needs_review`。

## 需要决策（花费相关）

给 `EXTRACT_TIMEOUT`（以及同类可重试网络失败）加一次有界重试（`attempt_no=2`，schema 已允许），会额外消耗模型预算；当前账本剩余约 763 万 token。不做重试则五页闭环依赖上游稳定性，本次三连超时说明仅靠运气不够。
