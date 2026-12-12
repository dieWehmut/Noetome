# B20-T01 续接核验

基线为 14ff7697。原审查在较早提交上执行，其发现保留。离线重放的最新运行口径见 [重放记录](offline-replay.md)。旧版参考、AI 报告、勘误和签署表保持原件。下列核对仅适用于 Berg 物理页 34–56、运行 210dde0b-2f51-4012-8ed5-d2ed64325b9b。

## 历史证据的解释

- 对 [证据审查](review-evidence.md) P2-2 的复核。原评估报告 `indexed-v6-chapter/evaluation-validated/report.json` 中 A044 的八项文字检查通过，映射的候选 `d346e0bd-840a-4f57-82ca-04bfab61d543` 同时绑定图示 V29。V29 的主张、细节、支持、定位、笔记存在均失败。`scripts/evaluate_chapter.py:756–794` 汇集该候选所有文字及清单检查，再联合判定 covered。故 A044 的 covered=false 可以复算。保留 13/27 及 14 项未通过的历史联合口径，不据此认定 14 项均为文字遗漏。新一轮分列主张、图示、定位与最终笔记，未解决项仍阻断正式验收。
- P2-3 的编号说明。269 个条目 ID 唯一，四类连续序列指 workbook_ref。20 个未知项使用不同语义前缀，不能按连续数字查找。签署状态待审，不将 AI 评审算作人工签署。
- 对原登记的两项疑似误拒，S4 违反索引范围契约，S5 化学浓度才是误拒。保留原 start 事件及清单更正记录。冻结离线判据与后续付费抽取分开，不得以本轮重放推断模型或教材质量。

## 真实旧版失败复核

另外在独立临时目录导出 `5e1f333` 的编译输入与测试，单独从 `ffed031` 提取修复前的 `crates/noetome-cli/src/domain.rs`。两个提交的 crates 差异仅有该文件、回放测试注册及回放测试本身。首次导出少了 B04-T02 的四份编译期内嵌文件，补入同提交文件后执行下列命令。

```bash
B20_T01_FIXTURES=/mnt/d/NoetomeBuilds/b20-t01-20261212/fixtures-recheck-2 \
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline -j4 -p noetome-cli --lib \
  b20_t01_replay_plain_text_false_reject_is_green -- --ignored --nocapture
```

退出 101，单元 `41e292fd-b44b-46ed-8513-05cddb756222` 实际 EXTRACT_KNOWLEDGE，预期 ACCEPTED，0 通过、1 失败。单独的 `5e1f333` 已包含首次修复，不能称为修复前版本。以上旧版实验与现版本测试中模拟旧判据的分支分别记录。
