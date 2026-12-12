# B20-T01 复测小样冻结（T01-E）

日期：2026-12-12。性质：**T02 真实模型结果出现前冻结；L1 离线判据事后登记**。机读版是同目录的 `retest-freeze.json`（含 48 个样本的完整字段）。
本文件不含教材原文与模型响应正文，只含 unit/request ID、页号、层、计数、阈值与失败断言。

## 1. 冻结声明

- 冻结时点：本文件与 `retest-freeze.json` 生成于 **T01-D 离线重放完成之后、任何 B20-T02 真实模型复测运行之前**（T01-D 报告见同目录 `offline-replay.md`）。T01 全程 **0 次模型调用、0 token、0 网络请求**。
- 由此产生一个必须写明的不对称：**L1（离线重放）的判据是事后登记的稳定性口径，不声称对 T01-D 盲**；**L2（真实模型复测）的判据仍是事前冻结**，不得据其结果回改。
- 冻结对象：48 个 compile unit（25 个失败 unit 全量 + 23 个 accepted 对照）、6 个分层、L1/L2 两套阈值、预算上限。
- 冻结后不得增删样本。任何变更须新建 `retest-freeze.json` v2 并在 `change_control` 记理由，不得静默替换。
- 本文件只冻结**判据**，不宣称任何修复已生效或质量已通过。

## 2. 样本设计

| 层 | 名称 | 总体 | 抽中 | 修复后期望 |
| --- | --- | ---: | ---: | --- |
| S1 | `EXTRACT_TIMEOUT` | 13 | 13 | `EXTRACT_TIMEOUT`（稳定，不因修复变绿） |
| S2 | `EXTRACT_API_INCOMPLETE` | 9 | 9 | `EXTRACT_API_INCOMPLETE`（稳定，响应内无 JSON 可救） |
| S3 | `COMPILE_NO_ATOMS` | 1 | 1 | `COMPILE_NO_ATOMS`（管线行为正确） |
| S4 | `COMPILE_EVIDENCE` | 1 | 1 | `COMPILE_EVIDENCE`（契约保持，不是 RED→GREEN） |
| S5 | `EXTRACT_KNOWLEDGE` | 1 | 1 | `confirmed`（RED→GREEN，唯一修复项） |
| S6 | accepted 对照 | 100 | 23 | decode 结果与持久化候选一致 |
| 合计 | — | 125 | **48** | — |

抽样比 48/125 = 38.4%。**S1–S5 是全量普查（census），不是抽样**；只有 S6 是抽样，且为确定性规则（见 §4）。

## 3. 23 页覆盖与交集

| 项 | 值 |
| --- | --- |
| 章范围 | 物理页 34–56（23 页） |
| 出现失败 unit 的页 | 16 页：34, 37, 39, 40, 41, 43, 44, 45, 46, 47, 49, 50, 51, 53, 54, 56 |
| 仅由 S6 对照覆盖的页 | 7 页：35, 36, 38, 42, 48, 52, 55 |
| 并集 | **23 页，无遗漏页** |
| 失败 unit 与对照 unit 的交集 | **0**（23 个对照互不相同，且都不在 25 个失败 unit 中） |
| 每页失败 unit 数 | 最多 3（p40），其次 2（p43/47/49/50/51/54/56） |

## 4. 选择规则

1. S1–S5：`issues` 表 `scope=unit:*` 的 25 条 **全量纳入**，不筛不弃。
2. S6：每个 page 取 `state=accepted` 且 `ordinal` **最小**的 unit。规则确定、可复算、不依赖随机种子；换机器复算结果相同。
3. 交叉校验：23 个对照 unit 互不相同；与 25 个失败 unit 无交集；并集覆盖 23 页。

## 5. 排除理由（谁没进样本，为什么）

| 未纳入 | 数量 | 理由 |
| --- | ---: | --- |
| 未抽中的 accepted unit | 77 | 预算上限；23 页已各有 1 个对照，扩样不增加层面覆盖 |
| 其余 8 个旧 run 的 attempts | 85 | 不在本章范围；旧 run 状态多为 `failed`/`extracting`，不并入 125 分母 |
| 页 1–33 与 57–1227 | 1,194 | 不属于第 1 章范围 |
| 参考侧视觉/公式/未知条目 | 96 | 40 visuals + 36 formulas + 20 unknowns 是参考侧 inventory，不是 compile unit；归 T01-B 工作簿与 T03 视觉/公式门 |

## 6. 样本清单

### 6.1 失败 unit（25，全量）

| 层 | page | ord | unit_id | request_id | 观测失败码 | 修复前 | 修复后 | bytes |
| --- | ---: | ---: | --- | --- | --- | --- | --- | ---: |
| S1 | 34 | 0 | `5ce8c759-2dbb-498b-8620-7775a1a09bef` | `290f5acd-87de-450d-9653-73d4eb030600` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S2 | 37 | 3 | `470e9b08-48cc-4ca1-bcd1-902a618fb1c5` | `fa89766d-49ab-4b91-89f3-697bdc0536b9` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 68822 |
| S1 | 39 | 1 | `98c6df04-c0f5-4d7d-8c2f-975d28fb8295` | `69e47a60-1caf-4080-b9e1-5c8a5db06ff2` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 40 | 0 | `416607b0-29a5-4081-96bc-278b33c18e1f` | `083c333c-accd-4d3d-8ea7-697bfb1c1b4b` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S2 | 40 | 1 | `d4e8fd4f-4e8a-4f9c-a52e-0f34a840d8d3` | `c49fd2b0-22bb-4256-8973-a4ff9e4953e2` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 71755 |
| S2 | 40 | 5 | `71675944-09b4-46cb-b4d8-703094ce161a` | `2e9b7678-2e1a-4f05-8d62-2143c0ab391b` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 59074 |
| S1 | 41 | 1 | `55ba6fb3-73a4-4cce-bde1-d36c0ec0b054` | `b2429280-6f53-4550-9277-1a0bab92ddee` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S2 | 43 | 1 | `6dff481a-8dd6-4ab1-a26c-46d85c83727b` | `134f1c3e-9b55-4ea8-8a5e-9b8699d6fbeb` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 75311 |
| S1 | 43 | 3 | `1d57fa9e-1015-454e-b5db-87a29e898dd2` | `cc665d88-46c5-45bd-a8e1-1d617e16598a` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 44 | 4 | `cbd26f43-72fe-439d-88a4-a3e924d52b93` | `75841c82-ac75-4a0c-8db7-9f2c010e2697` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S2 | 45 | 0 | `4f1094be-b5e8-49e2-8c44-e2cd24808594` | `32ad1b2b-3556-40b6-b62d-9abbb92f4c19` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 31539 |
| S5 | 46 | 6 | `41e292fd-b44b-46ed-8513-05cddb756222` | `0227c091-da10-40a9-b8e0-985225a5a1fe` | EXTRACT_KNOWLEDGE | EXTRACT_KNOWLEDGE | confirmed（RED→GREEN，唯一） | 21282 |
| S2 | 47 | 1 | `1f195a41-12c6-465d-a356-fd76ff92e374` | `7738199b-89af-4b66-811a-de1608e7f660` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 58427 |
| S1 | 47 | 4 | `aceba0fb-1c6d-4489-9574-21cb17703ef9` | `a8a7c471-738a-4265-ad4d-07e4358063b4` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S2 | 49 | 0 | `34ed9161-859e-4c48-bc58-1633bc5c20aa` | `e0ec7a35-6ad8-42de-9d62-778236f305c6` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 64871 |
| S2 | 49 | 3 | `6a70b8de-c224-41a9-908c-44eb8658c3f9` | `f60bd2a2-3fb5-46de-b974-45d240d778dc` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 62313 |
| S1 | 50 | 3 | `b1517d31-5730-4c8c-bb47-0b62c5c2ec5c` | `6f27653f-e40d-408a-ad2e-c9f800895a0a` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S4 | 50 | 4 | `4e759fff-b893-4f42-8541-b522f30d6144` | `0ebf071e-969d-49f1-91b2-51b13eedbf67` | COMPILE_EVIDENCE | COMPILE_EVIDENCE | COMPILE_EVIDENCE（契约保持） | 2940 |
| S1 | 51 | 3 | `f5b56c08-763a-4cb9-bc8e-f261ffdb8bb7` | `6b2107c6-598b-439e-bb01-d4d245c8694e` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 51 | 4 | `23cd27b8-2624-4ae8-93a5-ba7f03f8c2f7` | `067689e7-dfa5-4942-b738-ffa16bbfe6a2` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 53 | 3 | `0e6a0a32-d920-4a77-868e-e10638b0afc3` | `ffa01e30-a553-411d-a32e-a10c80a55a4f` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 54 | 2 | `ca4bda76-ffac-4685-bcee-c70657e89089` | `d04d085f-f989-4b10-8c09-68903f325bda` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S1 | 54 | 3 | `db1be974-8848-4ee1-b219-5eadb0ef11e0` | `13465ac7-91f5-4c83-a2ab-c38c784a091a` | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | EXTRACT_TIMEOUT | 0 |
| S3 | 56 | 1 | `9f19f4bd-2566-4c44-98c5-5b5880fba3d8` | `8fbfc787-ff43-45f9-945e-3607647a88aa` | COMPILE_NO_ATOMS | COMPILE_NO_ATOMS | COMPILE_NO_ATOMS | 1199 |
| S2 | 56 | 2 | `47ac3d9c-5f2d-4f28-baf6-686ccde360d1` | `edb8e1c8-7004-4761-9fcd-204b0b6c00b2` | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | EXTRACT_API_INCOMPLETE | 64599 |

### 6.2 accepted 对照（23，每页 1 个）

| 层 | page | ord | unit_id | request_id | 持久化 atoms/evidence/concepts | bytes |
| --- | ---: | ---: | --- | --- | --- | ---: |
| S6 | 34 | 1 | `1efaa8c7-ab3d-4e5c-bd1e-df51b1f10cb2` | `f9d494ec-09f9-4b25-81a4-4ca37ee47954` | 6/10/6 | 29778 |
| S6 | 35 | 0 | `b9d1dbff-d9d9-466e-a0f3-0d849cf9f7bc` | `65341bdb-f548-4650-9d4c-b98199b2e955` | 6/8/6 | 36534 |
| S6 | 36 | 0 | `05d24f20-b847-4688-9e1b-3173e7f1bbf5` | `4c415b36-642c-41c5-b683-bb7d883a98ff` | 3/3/3 | 12575 |
| S6 | 37 | 0 | `2b0efb83-037b-4b37-a0bd-0312afdaf6da` | `81dcea6c-732b-4cc0-af1d-88ab7a695d52` | 2/2/2 | 9746 |
| S6 | 38 | 0 | `dfc193c6-07b6-40f2-aaa1-e4106000fe79` | `7fa523a8-b864-4ade-bbce-d12300d4f357` | 5/5/5 | 11844 |
| S6 | 39 | 0 | `facc1fde-b423-46da-8fff-b4ad7283869a` | `69fe7fa0-6189-4928-8dfe-74a936cd3380` | 4/4/4 | 12254 |
| S6 | 40 | 2 | `d970915b-a0a6-41f4-93ae-e00821830dc2` | `8802f400-46ee-4741-940c-e89daa5df1b8` | 8/8/8 | 29639 |
| S6 | 41 | 0 | `c0a2e67e-a9e1-40c7-b977-14794fa9551d` | `b9bb2bb6-3a59-4cc6-b2ec-af52bb70a31f` | 5/10/5 | 15170 |
| S6 | 42 | 0 | `df2a6231-eefd-42e2-a8d8-ef6b93155f57` | `c4c14d03-c485-490e-9ee6-2a4d1fcf882e` | 5/6/5 | 22606 |
| S6 | 43 | 0 | `1be0f87b-0622-4714-b037-a69cd60f95d4` | `1695cf54-cb98-4553-873a-5825f357e5ba` | 5/5/5 | 19241 |
| S6 | 44 | 0 | `487b4199-b47a-4eaf-8691-73cbe8c79a06` | `31aa4079-d6da-489c-99e7-40e801e2f906` | 4/4/4 | 14027 |
| S6 | 45 | 1 | `6a821616-56c4-4cfd-af3d-447e88a02e15` | `9842a88b-bdda-46b1-9240-52daf360f91e` | 4/4/4 | 26961 |
| S6 | 46 | 0 | `761d04cd-5d5a-4310-a525-fc05598787da` | `b6851334-cd90-4ec1-a6aa-d0be1144a0ae` | 3/8/3 | 16543 |
| S6 | 47 | 0 | `29c920b7-b609-46a5-9908-3d08a3c5c3a3` | `02610f2d-3cb9-4a9a-967f-608b16c12e2a` | 3/4/3 | 18419 |
| S6 | 48 | 0 | `da6ca8c9-8b80-4b5f-9bb3-0d3d1d9563c5` | `9f45e157-df34-4bf9-9d94-129e1e3896f3` | 5/5/5 | 23091 |
| S6 | 49 | 1 | `a078a8cd-16b9-4a3b-9896-b0d5bc943af3` | `df8ade95-af2c-4da8-91ab-adf57bc3ee04` | 4/7/4 | 26021 |
| S6 | 50 | 0 | `51fbef2f-77d2-4d30-9506-3d2215952ca5` | `d00ff300-c33e-4e29-a0c5-5b75c0562877` | 2/2/2 | 11174 |
| S6 | 51 | 0 | `0cfa8a4e-6e44-4d5d-9589-0a665474e0f0` | `b204ba5f-b1a7-4039-aa38-89b0c03e44f1` | 3/3/3 | 15499 |
| S6 | 52 | 0 | `8d278898-7c6b-41ba-aa6f-4e9e4ceae729` | `91d03846-da87-45c9-972d-d0d176dc81d6` | 6/8/6 | 27295 |
| S6 | 53 | 0 | `2af39bf7-0dd8-45f1-87bd-6328c2e4cd6d` | `0e9fc3a9-2a2a-47c7-b9a9-3785005db324` | 4/4/4 | 17466 |
| S6 | 54 | 0 | `98e087d2-5337-4e44-a1e7-ba67feb055cd` | `0822ae5e-6cf6-4685-adc7-a22cc4fc26ab` | 5/6/5 | 22695 |
| S6 | 55 | 0 | `6acda549-c6b7-4db9-b45b-3d5adaeab8ac` | `9c4d9731-e593-41da-a57e-9d63018ae5d1` | 5/8/5 | 18594 |
| S6 | 56 | 0 | `38889320-7e73-4271-bfe3-54931f58df47` | `663e75ba-542a-48d0-b18f-c1ce5f105231` | 5/14/5 | 18248 |

## 7. 通过阈值

### 7.1 L1：离线重放全绿（T01-D 可执行，0 模型）

**定义**：48/48 样本同时满足 R1–R8，且旧 run/旧 DB 未被写入，才算全绿。任一不满足即不绿，不得用「其余均通过」代替。注意「全绿」= 23 条保持失败 + 1 条契约保持 + 1 条 RED→GREEN，**不是**「全部转 accepted」。

| id | 判据 | 目标 |
| --- | --- | --- |
| R1 | 以保存的 `request-body.json` 固定 transport 请求；重建时 `request_id` 与 `messages[1].source_lines` 逐字节相等，信封字段除 system 指令（记录 `prompt_sha256` 漂移，不计失败）与 model 别名大小写外相等；**不要求整包 `request_sha256` 相等** | 48/48 |
| R2 | 23 个 S6 对照 `decode` 后 atoms/concepts/evidence 数量与 ID 集合等于持久化候选的对应子集 | 23/23 |
| R3 | 13 个 S1 注入 `status=null, complete=false, response_bytes=0` → outcome `EXTRACT_TIMEOUT` | 13/13 |
| R4 | 9 个 S2 注入持久化 response → outcome `EXTRACT_API_INCOMPLETE`（修复前后同） | 9/9 |
| R5 | 1 个 S3 `atoms==[]` → outcome `COMPILE_NO_ATOMS` | 1/1 |
| R6 | S4 修复前后均 outcome `COMPILE_EVIDENCE`：模型选全部编号违反请求契约，规则保留、契约保持（**不得要求转 confirmed**） | 1/1 保持失败 |
| R7 | S5 修复前 `EXTRACT_KNOWLEDGE`（RED），修复后 commit 成功、unit=`confirmed`（GREEN）——本卡**唯一** RED→GREEN | 1/1 |
| R8 | 旧 run 不漂移：`210dde0b` 的 attempts=125 / units=125 / issues=124 / atoms=413 及各表 sha256 不变 | 0 漂移 |

R1 的写法是按真实重放能力修订的：**整包 `request_sha256` 相等在本 run 不可达** —— 25/25 保存请求的 system 指令与当前构建不同（prompt drift），model 别名还有大小写差异。因此 R1 只钉 `request_id`、`messages[1].source_lines`（科学载荷与锚点）以及除 system/model 大小写外的信封；`prompt_sha256` 漂移单独记录，不判失败（依据：`offline-replay.md` §1）。

注意 R3/R4/R5/R6 都是**稳定性/契约**断言：修复不得把 13/9/1 变成 pass，也不得把 S4 转成 confirmed（那是放宽契约）。R7 才是本卡唯一的修复目标。

### 7.2 L2：语义门（需真实模型，T02 授权后执行）

| id | 判据 | 目标 |
| --- | --- | --- |
| G1 | 样本内每条候选原子的主张都有该 unit 跨度内的**逐字**证据支持 | 100% |
| G2 | 无证据或超出跨度的主张 | 0 条 |
| G3 | 条件/单位/符号/细节四类保真按 `report.metrics` 同口径复评，不低于历史分子率（claim 379/413、conditions 382/413、units 397/413、symbols 400/413、details 332/413） | 逐项 ≥ 历史 |
| G4 | 人工盲审「支持/部分/不支持」三分类逐条留痕 | 48/48 有签署栏 |

人工未签即 `pending`，不得称语义门通过。

### 7.3 必要遗漏零容忍

- 判据：本章 27 条 necessary 参考原子中，未解决项必须为 **0**。
- 分母固定 27，不因失败 unit 或抽样变化；历史基线 13/27（14 条未解决），这 14 条不得靠调整分母消失。
- 现状必然不通过（14 > 0），因此本章质量结论在 T02 补齐前保持 pending/blocked。

### 7.4 证据 / 定位 / 笔记零缺失

| 项 | 历史基线 | 复测门 | 分母 |
| --- | --- | --- | --- |
| 证据支持 | 310/413 | 缺失 0 | 本次复测新增候选（须在报告写明） |
| 定位 | 411/413 | 缺失 0 | 同上 |
| 笔记存在 | 407/413 | 缺失 0 | 同上 |

只对本次复测新增候选计门，**不回填、不改写历史 report 的 310/411/407**。

## 8. 盲审材料与盲法

| id | 材料 | 归属 | 状态 |
| --- | --- | --- | --- |
| B1 | `doc/validation/assets/B20-T01/review-workbook.json`（269 条：173 atoms/40 visuals/36 formulas/20 unknowns；signed=0） | T01-B | 已存在；冻结时观察值 734,597 字节 |
| B2 | `doc/validation/assets/B20-T01/review-workbook.md` | T01-B | 已存在；冻结时观察值 56,161 字节 |
| B3 | `doc/validation/assets/B20-T01/signoff-status.json` | T01-B | 已存在；签署状态投影（269 待签） |
| B4 | `/mnt/d/NoetomeBuilds/b20-t01-20261212/blind/sample-index.json` | T01-D/T02 | 待生成（仓库外） |
| B5 | `/mnt/d/NoetomeBuilds/b20-t01-20261212/blind/sheets.json` | T01-D/T02 | 待生成（仓库外） |

盲法规则：不显示 run 版本、修复前后与失败码；unit 顺序按 `sha256(unit_id)` 排序而非页序；参考侧与候选侧标签各自随机化，映射表单独封存。
B1–B3 的权威版本是 T01-B 的最终稿，复测开始时须在 L2 报告登记其 `sha256`；本文件只登记路径与冻结时的观察值（不把易变哈希当冻结约束）。签署状态：**pending**。

## 9. 预算上限与停止规则

| 项 | L1（离线重放） | L2（真实模型，T02） |
| --- | --- | --- |
| 模型调用 | 0 | ≤ 48 attempts（每 unit 至多 1 次） |
| token | 0 | 受既有累计预算约束；`max_output_tokens=8192` 不变 |
| 网络 | 0 | 仅 T02 授权的既有 endpoint |
| 墙钟上限 | 45 分钟 | 60 分钟 |
| 磁盘（仓库外） | ≤ 200 MB | ≤ 200 MB |
| 请求体上限 | — | 观测最大 8,455 字节，不得放宽 |

停止规则：任一预算触顶即停，保留已完成样本与失败断言；不得以「补齐样本」为由超预算或续跑。

## 10. 不自动扩范围

- 冻结后**不自动扩范围**：不新增 unit、不新增页、不新增失败类、不改判据、不因个别失败临时加样。
- 允许：修正本文件笔误并记录版本；在 `change_control` 追加说明（不删旧记录）。
- 禁止：静默替换样本 unit；把 48 扩到 125 或补抽 accepted；把 5 类失败合并成 1 类；用 L2 结果回填 L1。
- 确需扩样时新建 v2（新 `generated_at_utc` + 理由 + 与 v1 差异），由主代理批准后生效。

## 11. 未闭合项

1. S4 已由 T01-D 判明为**契约保持**（模型违反「多编号不能全选」，非误拒），不得再按 RED→GREEN 处理；S5 已判明为真实误拒并最小修复。依据见同目录 `offline-replay.md` 与测试 `b20_t01_replay_whole_unit_model_violation_stays_red` / `b20_t01_replay_plain_text_false_reject_is_green`。
2. L2 语义门、必要遗漏、证据/定位/笔记门依赖真实模型与具名人工签署，在 T01 一律 pending。
3. 13 条超时的传输层注入必须在重放夹具里显式构造（不能靠「跳过网络」蒙过）。
4. B1–B3 由 T01-B 持续修订，冻结时只记观察值；最终哈希须在 L2 报告登记。

