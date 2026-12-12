# B20-T01 人工逐条审阅工作簿（AI 生成，待签）

**状态：AI 口径 + human_review=pending。269 条全部待签，已签 0。本文件不是验收结论、科学质量结论、人工 Gold 或发布声明。**

- 工作簿 ID：B20-T01-berg-chapter1-review-workbook-v1
- 生成时间（UTC）：2026-12-12T04:02:13Z
- 冻结参考：B19-T01-berg-chapter1-ai-independent-v1
- 参考 SHA-256：d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442
- 勘误 SHA-256：cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466
- 工作簿 SHA-256：1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f
- 条目：173 atom / 40 visual / 36 formula / 20 unknown = 269 条
- 人工签署：269 / 269 待签；已签 0

> 本工作簿由脚本从冻结输入重新读取生成，没有调用模型，没有复制教材引文。所有 supports 只保留页文件、UTF-8 区间与 SHA-256；原文核对请打开 .artifacts/B19-T01/reference/ 下的页文件。

## 1. 输入与版本绑定

下表 SHA-256 均在生成时对文件字节重新计算；任何一项变化都会使本工作簿和已有签名失效。

| 输入 | 路径 | SHA-256 | 角色 |
| --- | --- | --- | --- |
| 冻结参考 | .artifacts/B19-T01/reference/frozen-reference.json | d0dfef79ad6bcb164a103db7d424991723975ae7e5e326216787e2c355903442 | 173 atom / 40 visual / 36 formula / 20 unknown；annotator=ai，human_review=pending |
| 勘误 v1 | .artifacts/B19-T01/reference-errata/errata-v1.json | cb4dfdc1ed0aeb4476bdeafef531d47eeb3974cf3076b655d2b4fcda3fd18466 | A162 术语精确化；annotator=ai，human_review=pending |
| 候选快照 | .artifacts/B19-T02/review/indexed-v6-chapter/candidate.json | 0252bdda69229add588f2279397f6e87a29a2a8a073d1794372454dbc48682b5 | 413 个候选 atom；用于 candidate_ids 追溯 |
| AI 复评报告 | .artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json | 4eaeaeb09a759c2d66686653d778d09e8f959e08208d6e9d32e65c693ae25f2d | 四条 AI 评审合并；metric_gate_passed=false，gate_passed=false |
| 审阅工作簿 | doc/validation/assets/B20-T01/review-workbook.json | 1072d24bc1483de668d3880bba755496cc30dbde5349e2bcd1a8b354adc89a2f | 本工作簿的机器可读版本 |
| 签署状态表 | doc/validation/assets/B20-T01/signoff-status.json | 见该文件 workbook.sha256 | 待签/已签计数、签名口径和写回清单 |

运行上下文：v6 run 210dde0b-2f51-4012-8ed5-d2ed64325b9b，Berg 第 1 章物理页 34–56（23 页），参考侧 human_review=pending，复评侧 human_review=pending。

## 2. 如何逐条审阅

1. 先读第 3 节字段说明和第 6 节缺陷标签，明确哪些字段是 AI 字段、哪些是人工填写字段。
2. 在 review-workbook.json 的 items[] 找到条目；atom 使用 id A001–A173，visual 使用 V01–V40，formula 使用 F01–F36，unknown 使用 workbook_ref U01–U20（id 保留冻结 ID，如 U-V01）。
3. 对照冻结源：打开 supports[].page_text_file，按 utf8_start–utf8_end 取字节，复核 page_text_sha256、quote_sha256；视觉项还需打开同页 image_file 查看原图。支持数组为空表示该条没有可逐字核对的页面锚点。
4. 判断参考条目本身：atom 核对 effective_claim、conditions、units、exceptions；visual 核对 semantics、conditions、unknowns 与原图；formula 核对 normalized_expression、units、conditions；unknown 核对 issue、status、resolution 与是否被静默排除。
5. 判断候选映射：用 candidate_ids 在候选快照中定位候选；candidate_flags 是 AI 复评的通过计数，defect_tags/defect_evidence 指出被标记的问题。它们只是定位线索，不是人工结论。
6. 逐条作出决定：accept、accept_with_changes 或 reject；accept_with_changes 与 reject 必须在 reason 写明具体缺项、错误或修改要求。
7. 只在 human_review 六个字段内填写；不要改 claim、effective_claim、supports、candidate_*、defect_*、ai_*、item_sha256。
8. 按第 9 节完成签名、更新 signoff-status.json、复算哈希并提交；未签条目的所有质量结论继续保持 pending。

## 3. 字段说明

| 字段 | 含义 | AI/人工 |
| --- | --- | --- |
| id | 冻结参考 ID；atom/visual/formula/unknown 的稳定标识。 | AI/程序 |
| workbook_ref | 人工审阅编号；atom A001–A173、visual V01–V40、formula F01–F36、unknown U01–U20。 | 程序 |
| kind | atom / visual / formula / unknown。 | 程序 |
| physical_page | 条目主物理页；unknown 另见 pages 完整页列表。 | AI/程序 |
| reference_summary | 短摘要；atom 为应用勘误后的主张，visual 为图号+语义，formula 为归一化表达式，unknown 为问题描述。不是教材逐字引文。 | AI |
| classification | atom：critical/necessary；visual/formula：required/optional；unknown：冻结 category。 | AI |
| ai_status | 本工作簿全部为 pending：冻结 AI 产物尚未获得具名人工结论；不是 AI 批准标记。 | 状态 |
| reference_status | 冻结参考中的逐条状态（如 ai_draft_human_review_pending、partial_semantics、open）。 | AI |
| claim / effective_claim | atom 的冻结主张与勘误后主张；A162 两者不同，其余相同。 | AI |
| conditions / units / exceptions / unknowns | 条目级限定、单位、例外与显式未知引用。 | AI |
| supports[] | 页锚点：source_id、physical_page、page_sha256、page_text_sha256、quote_sha256、UTF-8 区间、页文件名；不含引文正文。 | AI/程序 |
| errata | 仅 A162 非空：勘误版本、修正主张、理由、支持页与 quote SHA。 | AI |
| candidate_ids | 映射候选；来自复评报告的 expected_results/inventory_results；没有映射则为空数组。 | AI 复评 |
| candidate_flags | 映射候选的 correct/supported/localized/note_present 通过计数。 | AI 复评 |
| defect_tags / defect_evidence | 从复评报告与 necessary_gaps 映射的缺陷标签及其来源；不是人工判定。 | AI 复评 |
| ai_checks | 该条目的 AI 复评逐项检查（claim/conditions/units/symbols/details/support/localization/note_presence）。 | AI 复评 |
| ai_evaluation | 覆盖/库存处置摘要：atom 的 covered/recall_failed/necessary_gap；视觉/公式/未知的 disposition/inventory_failed。 | AI 复评 |
| item_sha256 | 条目 AI 字段的规范化哈希；用于签名绑定，排除 human_review 与自身。 | 程序 |
| human_review | 人工槽位：status、reviewer、decided_at、decision、reason、signature_slot；当前全部为空/pending。 | 人工 |

视觉附加字段：figure、visual_kind、semantics、text_anchor_scope、spatial_precision、evidence_warning。公式附加字段：normalized_expression、normalization_method。unknown 附加字段：pages、category、issue、status、resolution、silent_exclusion。

## 4. 计数核对（173 / 40 / 36 / 20）

| 类别 | 冻结参考期望 | 工作簿实际 | 说明 |
| --- | --- | --- | --- |
| atom | 173 | 173 | A001–A173 连续；critical 146、necessary 27 |
| visual | 40 | 40 | V01–V40；required 39、optional 1 |
| formula | 36 | 36 | F01–F36；required 36 |
| unknown | 20 | 20 | U01–U20（冻结 ID U-*）；全部 status=open、resolution=human_expert_review_pending |
| 合计 | 269 | 269 | 无重复、无缺失；复算细节见 review-workbook-notes.md |

人工审核计数：human_review.pending=269，signed=0，ai_status=pending=269。

## 5. AI 与人工分列规则

- **AI/程序字段**：reference_summary、claim、effective_claim、conditions、units、exceptions、unknowns、supports、errata、candidate_ids、candidate_flags、defect_tags、defect_evidence、ai_checks、ai_evaluation、item_sha256。这些字段描述冻结 AI 参考和 AI 复评，不是人工结论。
- **人工字段**：仅 human_review.status、reviewer、decided_at、decision、reason、signature_slot。当前 269 条全部 pending，reviewer 为空，decided_at/decision 为 null，reason/signature_slot 为空。
- ai_status=pending 与 human_review.status=pending 是两个不同口径：前者表示冻结 AI 条目尚未获得人工结论，后者是人工签署槽位；两者都不表示质量合格。
- defect_tags 来自 AI 复评报告、necessary_gaps 与库存 failed_ids；它可以指向参考条目的召回缺口，也可以指向映射候选的错误。无标签只表示该 AI 报告未标出缺陷，不等于人工核验无误。
- 人工可以 accept、accept_with_changes 或 reject；签署只改变 human_review，不会把 AI 字段改写成人工金标准。若需修正参考主张，必须走新勘误版本并重新生成工作簿。

## 6. 缺陷标签

标签只统计“含该标签的条目数”，不是候选数；同一条目可含多个标签。

| 标签 | 含义 | 条目数 |
| --- | --- | --- |
| recall_missed | 参考 atom 未被任何候选覆盖（report.metrics.recall.failed_ids）。 | 85 |
| necessary_gap | 参考 necessary atom 属于 report.necessary_gaps 的已知必要遗漏。 | 14 |
| inventory_missing | 库存项（视觉/公式/未知）没有任何候选映射（review.disposition=missing）。 | 70 |
| inventory_unresolved | 库存项未通过库存处置（report.inventory.<kind>.failed_ids）。 | 80 |
| required_inventory_unresolved | 标记为必需范围的库存项未通过库存处置。 | 79 |
| incorrect | 至少一个映射候选被 AI 复评判为 correct=false。 | 94 |
| unsupported | 至少一个映射候选被 AI 复评判为 supported=false。 | 94 |
| not_localized | 至少一个映射候选被 AI 复评判为 localized=false。 | 3 |
| note_missing | 至少一个映射候选被 AI 复评判为 note_present=false。 | 5 |

## 7. 逐页分布（按主物理页）

| 物理页 | atom | visual | formula | unknown | 合计 |
| --- | --- | --- | --- | --- | --- |
| 34 | 2 | 3 | 0 | 3 | 8 |
| 35 | 7 | 1 | 0 | 1 | 9 |
| 36 | 9 | 2 | 0 | 1 | 12 |
| 37 | 7 | 2 | 0 | 0 | 9 |
| 38 | 8 | 3 | 0 | 0 | 11 |
| 39 | 4 | 1 | 0 | 0 | 5 |
| 40 | 15 | 3 | 4 | 1 | 23 |
| 41 | 10 | 4 | 0 | 1 | 15 |
| 42 | 7 | 2 | 0 | 1 | 10 |
| 43 | 9 | 2 | 0 | 1 | 12 |
| 44 | 9 | 0 | 0 | 2 | 11 |
| 45 | 6 | 0 | 7 | 0 | 13 |
| 46 | 6 | 1 | 4 | 1 | 12 |
| 47 | 7 | 2 | 6 | 0 | 15 |
| 48 | 8 | 1 | 1 | 0 | 10 |
| 49 | 8 | 2 | 10 | 1 | 21 |
| 50 | 6 | 1 | 4 | 2 | 13 |
| 51 | 8 | 1 | 0 | 1 | 10 |
| 52 | 6 | 2 | 0 | 2 | 10 |
| 53 | 8 | 1 | 0 | 0 | 9 |
| 54 | 9 | 1 | 0 | 1 | 11 |
| 55 | 13 | 4 | 0 | 0 | 17 |
| 56 | 1 | 1 | 0 | 1 | 3 |
| 合计 | 173 | 40 | 36 | 20 | 269 |

unknown 的多页条目只计入主物理页；完整页列表见 8.4 的“页”列与 JSON 的 pages。

## 8. 逐条索引

索引用于定位；主张/语义/公式/处置的完整字段以 review-workbook.json 为准。“候选”列是候选数，不是通过数。

### 8.1 atom（173）

| 编号 | 页 | 分类 | 候选 | 缺陷标签 | 摘要 |
| --- | --- | --- | --- | --- | --- |
| A001 | 34 | critical | 1 | — | 生物化学研究生命过程的化学。 |
| A002 | 34 | necessary | 0 | recall_missed, necessary_gap | 本章以简单的羧酸基团质子化和去质子化说明复杂生物机器依赖简单化学过程。 |
| A003 | 35 | critical | 1 | recall_missed, incorrect, unsupported | 细胞构成是大型动物、植物与微生物之间的共同特征。 |
| A004 | 35 | necessary | 1 | — | 蛋白质与核酸属于生物大分子。 |
| A005 | 35 | necessary | 1 | — | 葡萄糖和甘油是低分子量代谢物，在生物过程中发生化学转化。 |
| A006 | 35 | critical | 1 | — | DNA在所有细胞生物中储存遗传信息。 |
| A007 | 35 | critical | 1 | — | 本书指出不同生物的蛋白质由相同20种构件构成。 |
| A008 | 35 | critical | 1 | — | 在不同生物中承担相似作用的蛋白质常具有相似三维结构。 |
| A009 | 35 | necessary | 1 | recall_missed, necessary_gap, incorrect, unsupported | 图1.1比较古菌、拟南芥和人的TATA结合蛋白，显示相似形状。 |
| A010 | 36 | necessary | 1 | — | 本书以大肠杆菌与人为例说明葡萄糖和氧气转为二氧化碳和水的代谢转化高度共有。 |
| A011 | 36 | necessary | 1 | — | 植物捕获光能的生化过程与动物从葡萄糖降解捕获能量的步骤有显著共同点。 |
| A012 | 36 | critical | 1 | — | 生化共同性支持所有地球生命具有共同祖先的解释。 |
| A013 | 36 | necessary | 2 | recall_missed, necessary_gap, incorrect, unsupported | 图1.2为可能的演化时间线，标示地球生命约始于35亿年前。 |
| A014 | 36 | critical | 1 | — | 现代生物分为Eukarya、Bacteria、Archaea三域。 |
| A015 | 36 | critical | 1 | — | 真核生物的定义特征是细胞具有明确的细胞核。 |
| A016 | 36 | critical | 3 | — | 本书将缺乏细胞核的细菌等单细胞生物称为原核生物，并将原核生物区分为细菌域和古菌域。 |
| A017 | 36 | necessary | 2 | — | 古菌和细菌在生化上不同，教材叙述其在演化早期已分歧。 |
| A018 | 36 | necessary | 1 | — | 适应新生态需求往往通过既有大分子转用于新作用。 |
| A019 | 37 | critical | 1 | — | 大分子的三维结构是理解功能的框架。 |
| A020 | 37 | critical | 1 | — | DNA是由四类单体构成的线性聚合物。 |
| A021 | 37 | critical | 2 | — | DNA固定骨架由重复的糖—磷酸单元构成，糖为脱氧核糖。 |
| A022 | 37 | critical | 2 | — | DNA中每个糖经不同连接接两个磷酸基团，各糖同向排列使链具有方向性。 |
| A023 | 37 | critical | 1 | recall_missed, incorrect, unsupported | 四类DNA碱基是A腺嘌呤、C胞嘧啶、G鸟嘌呤、T胸腺嘧啶。 |
| A024 | 37 | critical | 0 | recall_missed | 四种碱基均为平面结构。 |
| A025 | 37 | critical | 6 | recall_missed, incorrect, unsupported | 每个DNA单体含糖—磷酸单元及一个连糖碱基，碱基可按任意顺序排列。 |
| A026 | 38 | critical | 2 | — | 大多数DNA分子由两条链构成双螺旋，糖磷酸骨架在外、碱基在内。 |
| A027 | 38 | critical | 1 | — | 双螺旋两链反向平行。 |
| A028 | 38 | critical | 1 | — | Watson–Crick碱基配对为A–T与G–C，通过氢键连接。 |
| A029 | 38 | critical | 2 | recall_missed, incorrect, unsupported | 氢键比共价键弱，可逆断裂；许多氢键同时形成可稳定特定结构。 |
| A030 | 38 | critical | 1 | recall_missed, incorrect, unsupported | A–T与G–C碱基对整体形状相近，使双螺旋兼容不同序列。 |
| A031 | 38 | critical | 2 | — | 遗传信息储存在DNA碱基序列中，DNA序列决定RNA和蛋白质序列。 |
| A032 | 38 | critical | 1 | — | 特异互补配对使一条DNA链的序列决定另一条链的序列。 |
| A033 | 38 | critical | 2 | — | 两链分离后，各单链可通过特异配对为伙伴链合成提供模板。 |
| A034 | 39 | critical | 1 | — | 天然DNA双螺旋的发现提示但不证明互补链在体外能自发形成双链。 |
| A035 | 39 | critical | 3 | recall_missed, incorrect, unsupported | 示例互补短链为CGATTAAT与ATTAATCG；单独时几乎均为单链，混合后双螺旋形成且反应接近完全。 |
| A036 | 39 | critical | 1 | — | 分析DNA结合需要考虑相互作用、能量有利性及溶液酸碱条件。 |
| A037 | 39 | critical | 1 | — | 共价键由相邻原子共享电子对形成。 |
| A038 | 40 | critical | 1 | recall_missed, incorrect, unsupported | 典型C–C共价单键键长1.54 Å、键能355 kJ/mol（85 kcal/mol）。 |
| A039 | 40 | necessary | 0 | recall_missed, necessary_gap | 多个电子对共享形成多重共价键；C=O双键示例约730 kJ/mol且比C–C单键短。 |
| A040 | 40 | critical | 0 | recall_missed | 埃与常用距离单位换算为1 Å=10^-10 m=10^-8 cm=0.1 nm。 |
| A041 | 40 | necessary | 0 | recall_missed, necessary_gap | 1 kJ=1000 J，1 kcal=1000 cal，1 J=0.239 cal。 |
| A042 | 40 | necessary | 0 | recall_missed, necessary_gap | 教材将焦耳定义为克服1牛顿力移动1米所需能量，将卡路里定义为1克水升温1摄氏度所需热量。 |
| A043 | 40 | critical | 0 | recall_missed | 共振式是在相同结构框架内单、双键的不同安排；实际结构为这些共振式的复合。 |
| A044 | 40 | necessary | 1 | recall_missed, necessary_gap, incorrect, unsupported, not_localized, note_missing | 腺嘌呤C4–C5实测键长1.40 Å，处在所举单键1.54 Å与双键1.34 Å之间。 |
| A045 | 40 | critical | 1 | recall_missed, incorrect, unsupported, not_localized, note_missing | 能写成多个近等能共振式的分子比没有多共振式者稳定。 |
| A046 | 40 | critical | 1 | — | 四类主要非共价相互作用为离子、氢键、范德华和疏水相互作用。 |
| A047 | 40 | critical | 1 | recall_missed, incorrect, unsupported | 非共价相互作用在几何、强度、特异性及受水影响的方式上不同。 |
| A048 | 40 | critical | 4 | recall_missed, incorrect, unsupported | 异号带电基团可在同分子或不同分子间吸引；库仑能为E=kq1q2/(Dr)。 |
| A049 | 40 | critical | 2 | recall_missed, incorrect, unsupported | 按教材r用Å时，库仑比例常数k为1389（kJ/mol）或332（kcal/mol）。 |
| A050 | 40 | critical | 1 | — | 吸引的静电能按约定为负。 |
| A051 | 40 | critical | 0 | recall_missed | 相距3 Å的±1离子在水D=80中相互作用约−5.8 kJ/mol（−1.4 kcal/mol）。 |
| A052 | 40 | critical | 0 | recall_missed | 相同离子相距3 Å、己烷D=2时静电能约−232 kJ/mol（−55 kcal/mol）。 |
| A053 | 41 | critical | 2 | — | 氢键主要涉及邻近原子部分电荷的吸引，H由N/O等两个电负性原子部分共享。 |
| A054 | 41 | critical | 2 | recall_missed, incorrect, unsupported | 氢键供体包括与H紧密相连的原子及H，受体是与该H较弱相连的原子。 |
| A055 | 41 | critical | 2 | — | 与H共价结合的电负性原子使H带部分正电，H可吸引部分负电原子。 |
| A056 | 41 | critical | 0 | recall_missed | 氢键能量范围4–20 kJ/mol（1–5 kcal/mol）。 |
| A057 | 41 | critical | 2 | recall_missed, incorrect, unsupported | 氢键H到受体距离约1.5–2.6 Å，两个非氢原子距离约2.4–3.5 Å。 |
| A058 | 41 | critical | 1 | recall_missed, incorrect, unsupported | 最强氢键倾向供体、H、受体近共线，因而能约束分子取向。 |
| A059 | 41 | critical | 1 | — | 范德华吸引源自电子分布瞬时不对称诱导邻原子互补不对称。 |
| A060 | 41 | critical | 2 | — | 范德华接触距离处能量最有利，距离更短时电子云重叠使强排斥占优势。 |
| A061 | 41 | critical | 3 | — | 典型范德华相互作用每原子对贡献约2–4 kJ/mol（0.5–1 kcal/mol），许多接触累积可显著。 |
| A062 | 41 | critical | 3 | recall_missed, incorrect, unsupported | 水是弯曲而非线性分子，氧吸引电子使电荷分布不对称。 |
| A063 | 42 | critical | 5 | recall_missed, incorrect, unsupported | 水的极性与分子间氢键造成内聚性；冰中形成有序开放网络。 |
| A064 | 42 | necessary | 1 | — | 教材估计液态中约四分之一冰态氢键断开。 |
| A065 | 42 | critical | 2 | — | 本章水介电常数取80，其极性及氢键/离子相互作用使其可溶解许多带电与极性物质。 |
| A066 | 42 | critical | 3 | recall_missed, incorrect, unsupported | 本章非极性分子示例不能形成氢键或离子相互作用，与水作用较水–水作用不利。 |
| A067 | 42 | critical | 2 | recall_missed, incorrect, unsupported | 非极性表面邻水比体相更有序；疏水聚集使部分水释放至体相。 |
| A068 | 42 | critical | 1 | — | 疏水效应是非极性分子在水中较在低极性且较少自缔合溶剂中更倾向缔合。 |
| A069 | 42 | critical | 2 | — | DNA链中磷酸基团带负电，两链靠近时产生不利静电相互作用。 |
| A070 | 43 | critical | 2 | recall_missed, incorrect, unsupported | 双螺旋中磷酸基相距大于10 Å，许多排斥相加而反对双螺旋形成。 |
| A071 | 43 | critical | 2 | recall_missed, incorrect, unsupported | 水的高介电常数以及Na+、Mg2+与磷酸作用可减弱负电排斥。 |
| A072 | 43 | critical | 1 | recall_missed, incorrect, unsupported | 单链碱基供体/受体可与水成氢键；成双链时以碱基间氢键替换水氢键。 |
| A073 | 43 | critical | 1 | — | 本例氢键破断数与新形成数相当，因此氢键对双链总体驱动力贡献有限，但强烈贡献配对特异性。 |
| A074 | 43 | critical | 1 | recall_missed, incorrect, unsupported | 非互补碱基不能完整替换原有水氢键，因此非互补双链形成不利。 |
| A075 | 43 | critical | 0 | recall_missed | DNA相邻碱基对平面间距典型3.4 Å，最近原子间距约3.6 Å。 |
| A076 | 43 | critical | 0 | recall_missed | 碱基也可在单链堆积，但双螺旋使堆积与相关范德华接触近最优。 |
| A077 | 43 | critical | 0 | recall_missed | 更完整的碱基堆积减少非极性表面暴露于水，疏水效应有利于双螺旋。 |
| A078 | 43 | critical | 2 | — | 生化结合由多种有利/不利弱相互作用共同决定，表面互补使供受体对齐并减少非极性水暴露。 |
| A079 | 44 | critical | 2 | — | 系统是选定空间中的物质，周围是宇宙其余物质。 |
| A080 | 44 | critical | 1 | — | 热力学第一定律要求系统与周围总能量恒定，能量不可产生或消灭。 |
| A081 | 44 | necessary | 3 | — | 热与分子随机运动的动能相关，势能可在过程中释放或转为其他能量形式。 |
| A082 | 44 | critical | 1 | — | 化学成键释放能量必须用于其他断键、热/光释放或其他形式储存。 |
| A083 | 44 | critical | 1 | — | 本章将熵表述为系统随机性/无序度的度量。 |
| A084 | 44 | critical | 2 | recall_missed, incorrect, unsupported | 本章用系统与周围总熵增加判断自发过程；仅系统熵下降不违反第二定律。 |
| A085 | 44 | critical | 1 | — | 非极性表面水释放到体相较无序，解释疏水效应的熵有利性。 |
| A086 | 44 | critical | 2 | recall_missed, incorrect, unsupported | 局部有序结构形成可由宇宙其他部分等量或更大的熵增加补偿，常借释放热实现。 |
| A087 | 44 | critical | 2 | recall_missed, incorrect, unsupported | 系统放热降低其焓并增加周围熵；同样热量对较冷周围的熵影响较大。 |
| A088 | 45 | critical | 0 | recall_missed | 在本章恒温热交换模型中ΔS_surroundings=−ΔH_system/T。 |
| A089 | 45 | critical | 0 | recall_missed | 总熵变等于系统熵变与周围熵变之和。 |
| A090 | 45 | critical | 3 | recall_missed, incorrect, unsupported | Gibbs自由能变化ΔG=ΔH_system−TΔS_system，把系统熵与周围熵记在同一量中。 |
| A091 | 45 | critical | 2 | recall_missed, incorrect, unsupported | 本章判据是ΔG<0对应总熵增加及过程自发发生。 |
| A092 | 45 | critical | 3 | — | 成双链后匹配的两条DNA需共同运动，且构象选择减少，使本章示例系统熵下降。 |
| A093 | 45 | critical | 2 | recall_missed, incorrect, unsupported | 本章用恒温水浴吸收/释放热量测双链形成焓，周围接收热补偿系统熵降。 |
| A094 | 46 | critical | 0 | recall_missed | 所举短链双螺旋形成实验放热约250 kJ/mol（60 kcal/mol），系统ΔH约−250 kJ/mol。 |
| A095 | 46 | critical | 1 | — | 酸碱反应向分子添加或从分子移去氢离子。 |
| A096 | 46 | critical | 3 | recall_missed, incorrect, unsupported | H+对应质子；水溶液中氢离子与水结合为H3O+，H+是简写。 |
| A097 | 46 | critical | 1 | — | pH=−log10[H+]，本章[H+]以摩尔浓度M计。 |
| A098 | 46 | critical | 0 | recall_missed | pH7.0示例对应[H+]=1.0×10^-7 M。 |
| A099 | 46 | critical | 0 | recall_missed | 水可平衡解离为H+与OH−；K=[H+][OH−]/[H2O]。 |
| A100 | 47 | critical | 0 | recall_missed | 该标准浓度约定下水解离K=1.8×10^-16；平衡常数形式上无量纲但数值依赖所用标准状态。 |
| A101 | 47 | critical | 1 | — | 纯水水浓度为55.5 M，且多数本章条件下可视作恒定。 |
| A102 | 47 | critical | 0 | recall_missed | 本章Kw=K[H2O]=[H+][OH−]=1.0×10^-14，故可由一类离子浓度求另一类。 |
| A103 | 47 | critical | 0 | recall_missed | 用本章Kw，pH7时[H+]=[OH−]=10^-7 M；0.1 M HCl示例pH1、[OH−]=10^-13 M。 |
| A104 | 47 | critical | 3 | recall_missed, incorrect, unsupported | DNA示例在pH7易形成双链；加碱至约9开始解链、9至10接近完全。 |
| A105 | 47 | critical | 2 | recall_missed, incorrect, unsupported | OH−可移去碱基质子，最易受影响的是鸟嘌呤N1所连质子。 |
| A106 | 47 | critical | 0 | recall_missed | 酸HA解离常数Ka=[H+][A−]/[HA]，pKa=−log10Ka。 |
| A107 | 48 | critical | 1 | recall_missed, incorrect, unsupported | pH=pKa时[去质子化形式]=[质子化形式]，去质子化半完成。 |
| A108 | 48 | critical | 2 | recall_missed, incorrect, unsupported | 鸟嘌呤N1的典型pKa为9.7，失去参与氢键的质子可使DNA双链显著不稳定。 |
| A109 | 48 | critical | 1 | — | 低于pH5时一些碱基氢键受体可被质子化，不能维持原氢键并使双链分离。 |
| A110 | 48 | critical | 1 | — | pH改变可通过关键基团的质子化状态破坏大分子结构或启动有害反应。 |
| A111 | 48 | critical | 3 | — | 缓冲液抵抗加酸、加碱及稀释引起的pH改变。 |
| A112 | 48 | necessary | 1 | — | 滴定是在监测结果同时逐渐加入已知量反应试剂。 |
| A113 | 48 | critical | 4 | — | 1 M HCl滴加纯水使pH迅速接近2；100 mM乙酸钠在中段缓慢降pH，低于约3.5后再快降。 |
| A114 | 48 | critical | 3 | — | 添加H+先与乙酸根形成乙酸，消耗加入的H+；乙酸根近耗尽后游离H+累积。 |
| A115 | 49 | critical | 1 | — | Henderson–Hasselbalch式为pH=pKa+log10([A−]/[HA])。 |
| A116 | 49 | critical | 2 | recall_missed, incorrect, unsupported | 乙酸pKa4.75；由HH式[乙酸根]/[乙酸]=10^(pH−pKa)。 |
| A117 | 49 | critical | 3 | recall_missed, incorrect, unsupported | 乙酸体系pH9比值约17800，pH4.75比值1；pH3最终比值约0.02但原文中间幂存在矛盾。 |
| A118 | 49 | critical | 1 | recall_missed, incorrect, unsupported | 缓冲液在其酸组分pKa附近作用最好。 |
| A119 | 49 | critical | 0 | recall_missed | 磷酸三步解离pKa依次2.12、7.21、12.67。 |
| A120 | 49 | critical | 4 | — | 本章生理pH约7.4，血中无机磷酸约1 mM，以H2PO4−和HPO4²−近等量混合起缓冲作用。 |
| A121 | 49 | critical | 3 | — | 1 mM总磷酸在pH7.4时HPO4²−/H2PO4−=1.55，浓度分别0.608和0.392 mM。 |
| A122 | 49 | critical | 1 | — | 纯水由pH7.4变7.3对应[H+]差约1.0×10^-8 M。 |
| A123 | 50 | critical | 0 | recall_missed | 1 mM总磷酸pH7.3时HPO4²−/H2PO4−=1.23，浓度分别0.552和0.448 mM。 |
| A124 | 50 | critical | 1 | recall_missed, incorrect, unsupported | 1 mM磷酸缓冲从pH7.4降7.3消耗0.056 mM H+，约为无缓冲水所需酸量5600倍。 |
| A125 | 50 | necessary | 2 | — | 基因组测序与序列比较使生化研究同时成为信息科学。 |
| A126 | 50 | necessary | 1 | — | 本章人类基因组大小近似30亿碱基对。 |
| A127 | 50 | necessary | 0 | recall_missed, necessary_gap | 所示序列属于血红蛋白基因示例；其染色体9的原书定位未经独立核验，不作为正确生物学定论。 |
| A128 | 50 | critical | 0 | recall_missed | 书中以所示序列A变T说明镰状细胞贫血单碱基变异示例，续句在下一页。 |
| A129 | 51 | critical | 2 | — | 已有一个人类参考基因组可帮助对齐其他个体片段并更快表征其部分或完整基因组。 |
| A130 | 51 | critical | 2 | — | 含参考序列及变体的单链DNA阵列可按互补结合同时检测个体许多基因组位置。 |
| A131 | 51 | necessary | 2 | recall_missed, necessary_gap, incorrect, unsupported | 对复制等生化机制的理解推动测序速率提高与成本下降；图1.19时间窗到2013。 |
| A132 | 51 | necessary | 0 | recall_missed, necessary_gap | 本书估计非近亲个体平均每200碱基差异一位，约0.5%。 |
| A133 | 51 | critical | 0 | recall_missed | 书中强调同一族群内个体平均差异大于不同族群平均值间的差异。 |
| A134 | 51 | critical | 0 | recall_missed | 某些疾病可追溯单基因，另一些疾病和性状由多个基因复杂共同作用。 |
| A135 | 51 | critical | 0 | recall_missed | 多数相关遗传变异提高易感性而不必然导致发病。 |
| A136 | 51 | critical | 3 | — | 健康疾病还受体表与体内微生物群影响；样本DNA测序无需先知道存在物种。 |
| A137 | 52 | critical | 1 | — | 一些微生物只能在复杂群落生长，标准分离方法难以检出。 |
| A138 | 52 | necessary | 2 | recall_missed, necessary_gap, incorrect, unsupported | 原书称微生物细胞约为人体细胞十倍且含更多基因；保留为旧版来源陈述。 |
| A139 | 52 | critical | 2 | recall_missed, incorrect, unsupported | 微生物组依部位、个体及同一个体时间而变，并被认为与肥胖和龋病等有关。 |
| A140 | 52 | critical | 5 | recall_missed, incorrect, unsupported | 比较个体与群体DNA序列可推断人类历史，书中支持非洲起源及随后迁移。 |
| A141 | 52 | critical | 3 | — | 跨物种基因组比较连接生化共性与演化，部分人脑/神经相关基因在细菌有演化或功能亲缘。 |
| A142 | 52 | necessary | 1 | — | 某些人体实验困难或不合伦理，因此模式生物的可研究性有实际价值。 |
| A143 | 53 | critical | 2 | recall_missed, incorrect, unsupported, note_missing | 疾病易感性及其他性状也受环境因素影响，不能仅由宿主与微生物组基因解释。 |
| A144 | 53 | critical | 2 | — | 维生素、微量元素及其衍生物参与生化过程，缺乏病研究揭示过这些作用。 |
| A145 | 53 | critical | 2 | recall_missed, incorrect, unsupported | 食物可提供能释放能量的物质，蛋白质、脂肪、碳水提供构建生命分子的材料。 |
| A146 | 53 | necessary | 2 | recall_missed, necessary_gap, incorrect, unsupported, note_missing | 健康膳食需主要食物组平衡；本书将某些现代高脂高碳水饮食与心脏病/糖尿病联系。 |
| A147 | 53 | critical | 1 | — | 体力活动消耗摄入能量，影响摄入与支出平衡。 |
| A148 | 53 | critical | 1 | — | 运动与情绪反应可激活通路，改变基因表达或激素释放。 |
| A149 | 53 | critical | 1 | — | 生化与行为的影响双向；遗传和生化因素影响但不完全决定行为。 |
| A150 | 53 | necessary | 1 | — | 成瘾研究揭示可影响行为的神经环路与生化通路。 |
| A151 | 54 | critical | 2 | — | 蛋白质也是线性聚合物，教材以20种氨基酸对比DNA的四种单体。 |
| A152 | 54 | critical | 1 | recall_missed, incorrect, unsupported | 本章将蛋白质三维折叠与氨基酸序列相联系，图1.23用不同序列对应不同形状说明。 |
| A153 | 54 | critical | 1 | — | 氢键、范德华及疏水相互作用的平衡可克服蛋白质折叠的构象熵损失。 |
| A154 | 54 | critical | 0 | recall_missed | 基因是遗传信息的基本单位，但基因的精确定义随复杂性而难以概括；本章最简单例为编码蛋白的基因。 |
| A155 | 54 | critical | 0 | recall_missed | 密码子是连续三个碱基，决定蛋白序列中一个氨基酸身份；序列映射规则称遗传密码。 |
| A156 | 54 | necessary | 0 | recall_missed, necessary_gap | 旧版将人类蛋白编码基因估在20000–25000，并在全书采用21000；先前预期约100000。 |
| A157 | 54 | critical | 1 | — | 一个基因可通过不同信息翻译方式产生部分氨基酸序列不同的多个蛋白。 |
| A158 | 54 | critical | 1 | — | 蛋白合成后可添加辅助化学基团，增加基因数之外的分子复杂性。 |
| A159 | 54 | necessary | 3 | recall_missed, necessary_gap, incorrect, unsupported | 本书将蛋白编码区域估为约人基因组3%，其余部分有基因表达调控信息。 |
| A160 | 55 | critical | 0 | recall_missed | 几乎所有人细胞共享DNA基因组，但不同细胞类型产生的蛋白质不同。 |
| A161 | 55 | critical | 1 | — | 血红蛋白表达在红细胞前体中，而其基因存在于几乎所有细胞。 |
| A162 | 55 | critical | 1 | — | 特定的一组基因可响应激素而表达，同一细胞无激素时不表达。 |
| A163 | 55 | critical | 2 | — | 原书明确承认相当部分DNA功能未知；所谓junk DNA可能有功能，也可能仅无显著危害而保留。 |
| A164 | 55 | critical | 2 | — | 甲烷中心碳为四面体，H–C–H角109.5°；甲醛碳键角120°。 |
| A165 | 55 | critical | 1 | — | 实楔形宽端离开中心碳表示键朝向观察者突出纸面。 |
| A166 | 55 | critical | 1 | — | 虚楔形宽端在中心碳处表示键背向观察者进入纸面，其余两键用直线。 |
| A167 | 55 | critical | 2 | — | Fischer投影十字中心为碳，横键朝向观察者，竖键背向观察者。 |
| A168 | 55 | critical | 1 | — | 空间填充模型的原子位置与尺寸由成键特征和范德华半径表示。 |
| A169 | 55 | critical | 1 | — | 范德华半径描述无共价键相连原子可接近程度。 |
| A170 | 55 | critical | 1 | recall_missed, incorrect, unsupported | 本书配色：C黑、H白、N蓝、O红、S黄、P紫。 |
| A171 | 55 | critical | 1 | recall_missed, incorrect, unsupported | 球棍模型把原子球画得小于范德华半径并显式画键，较易看清成键安排。 |
| A172 | 55 | critical | 1 | — | 球棍图中棒的渐缩表示视差，可提示成键原子哪一个更靠近读者。 |
| A173 | 56 | critical | 2 | — | 图1.24将水、乙酸根、甲酰胺、半胱氨酸分别用结构式、球棍和空间填充表示。 |

### 8.2 visual（40）

| 编号 | 页 | 分类 | 图号 | 候选 | 缺陷标签 | 摘要 |
| --- | --- | --- | --- | --- | --- | --- |
| V01 | 35 | required | 1.1 | 2 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.1（molecular_structure_comparison）：古菌、拟南芥和人TATA结合蛋白外形相似；仅冻结可观察共性。 |
| V02 | 36 | required | 1.2 | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.2（timeline）：标注为possible的生化演化时间线：地球形成、原核生物、氧气、真核与多细胞等事件。 |
| V03 | 36 | required | 1.3 | 2 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.3（phylogenetic_tree）：共同祖先到细菌、古菌和真核三域的possible路径与分支。 |
| V04 | 37 | required | 1.4 | 3 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.4（covalent_structure）：DNA相邻糖由磷酸连接，重复糖/磷酸主链，四类碱基接在糖上。 |
| V05 | 38 | required | 1.5 | 3 | — | FIGURE 1.5（double_helix_structure）：DNA两链缠绕、糖磷酸主链在外、碱基在内、链方向相反。 |
| V06 | 38 | required | 1.6 | 3 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.6（base_pair_structure）：A–T图有2条氢键，G–C图有3条氢键；冻结构配对语义，不重建所有原子编号。 |
| V07 | 38 | required | 1.7 | 1 | — | FIGURE 1.7（replication_arrows）：两链分开各作模板，按互补规则形成两条双链。 |
| V08 | 39 | required | 1.8 | 2 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.8（reaction_scheme）：含8碱基的互补单链混合形成双链；箭头和链配对方向保留。 |
| V09 | 41 | required | 1.9 | 2 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.9（hydrogen_bond_geometry）：极性供氢体与受体、部分电荷、虚线表示氢键。 |
| V10 | 41 | required | 1.10 | 3 | — | FIGURE 1.10（energy_distance_plot）：接触距离处势能最小；更近时强排斥，更远时吸引减弱。 |
| V11 | 42 | required | 1.11 | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.11（water_network）：冰的开阔氢键网络，虚线为氢键。 |
| V12 | 42 | required | 1.12 | 2 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.12（hydrophobic_aggregation）：非极性分子聚集使有序水释放，水的熵增推动疏水效应。 |
| V13 | 43 | required | 1.13 | 3 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.13（charge_structure）：DNA磷酸负电荷在相邻链产生排斥；水和溶液离子减弱该作用。 |
| V14 | 43 | required | 1.14 | 3 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.14（stacking_geometry）：相邻碱基近于平面堆叠，邻近原子和面距区分。 |
| V15 | 46 | required | 1.15 | 2 | — | FIGURE 1.15（entropy_reaction_diagram）：混合可自由转动/平移的互补单链形成更有序双链；系统熵下降而向环境放热。 |
| V16 | 47 | required | 1.16 | 4 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.16（denaturation_curve）：横轴pH约7–11，纵轴双链比例0–1；略高于pH9处半变性，随后双链比例下降。 |
| V17 | 48 | required | 1.17 | 4 | — | FIGURE 1.17（titration_curve）：1 M HCl滴定纯水与0.1 M乙酸钠；水近立即降至pH2，缓冲区下降较缓，低于约3.5后更快。 |
| V18 | 49 | required | 1.18 | 3 | — | FIGURE 1.18（linked_titration_curves）：同一滴定横轴，pH与乙酸百分比叠加；平台对应乙酸根转为乙酸过程。 |
| V19 | 51 | required | 1.19 | 2 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.19（historical_cost_plot）：2001–2013每人基因组测序成本（美元）对数纵轴下降，注释接近1000美元。 |
| V20 | 52 | required | 1.20 | 3 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.20（venn_diagram）：不同身体部位微生物组交集和特异性，椭圆大小及交叠作物种多样性示意。 |
| V21 | 52 | required | 1.21 | 3 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.21（migration_map）：DNA序列比较支持人类非洲起源及后续全球迁移；箭头和日期属固定来源地图。 |
| V22 | 53 | required | 1.22 | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.22（nutrition_diagram）：水果、蔬菜、蛋白、谷物、乳品组与碳水、蛋白、脂肪、维生素、矿物质的图示对应。 |
| V23 | 54 | required | 1.23 | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | FIGURE 1.23（protein_folding）：两条不同氨基酸序列各对应一种不同折叠；正确箭头与交叉否定箭头。 |
| V24 | 56 | required | 1.24 | 4 | — | FIGURE 1.24（representation_grid）：水、乙酸根、甲酰胺、半胱氨酸分别以结构式、球棍、空间填充三种方式表示。 |
| V25 | 34 | required | — | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 未编号视觉（intro_molecular_assembly）：开篇复合分子装置展示跨多原子复杂结构与简单过程的关系。 |
| V26 | 34 | required | — | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 未编号视觉（protonation_reaction）：羧酸基去质子化/质子化结构和双向箭头，显示H+的加入/移除。 |
| V27 | 34 | optional | — | 0 | inventory_missing, inventory_unresolved | 未编号视觉（portrait）：开篇人物照片仅为背景说明；不是分子结构证据。 |
| V28 | 37 | required | — | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（base_structures）：A、G、C、T四种含氮碱基结构式及命名。 |
| V29 | 40 | required | — | 2 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported, not_localized, note_missing | 未编号视觉（adenine_resonance_structures）：腺嘌呤在相同原子框架内两种近等能单/双键分布，以双向箭头连接，实际结构为共振复合。 |
| V30 | 40 | required | — | 3 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（ionic_distance_scheme）：带q1/q2的两个电荷及距离r，对应库仑能变量。 |
| V31 | 41 | required | — | 4 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（polar_water_geometry）：弯曲水分子H–O–H、部分正负电荷与电偶极方向。 |
| V32 | 47 | required | — | 4 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（guanine_deprotonation）：鸟嘌呤N-1质子去除；结构双向箭头标出H+、pKa9.7及电荷变化。 |
| V33 | 49 | required | — | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 未编号视觉（phosphate_dissociation）：H3PO4逐级失去3个质子至PO4^3−；三个pKa为2.12、7.21、12.67。 |
| V34 | 50 | required | — | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 未编号视觉（genomic_sequence_block）：固定来源举出血红蛋白基因起点附近的碱基序列段和省略号，不代表完整基因。 |
| V35 | 55 | required | — | 2 | — | 未编号视觉（methane_formaldehyde_geometry）：甲烷四面体109.5°与甲醛120°的结构式对照。 |
| V36 | 55 | required | — | 2 | — | 未编号视觉（wedge_convention）：实楔朝向观察者、虚楔背向观察者；线形符号说明立体化学。 |
| V37 | 55 | required | — | 3 | — | 未编号视觉（fischer_projection_equivalence）：W/X/Y/Z标记的Fischer十字图与楔线立体图等价；横键向前竖键向后。 |
| V38 | 55 | required | — | 2 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（element_color_legend）：C黑H白N蓝O红S黄P紫模型配色。 |
| V39 | 41 | required | — | 4 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 未编号视觉（hydrogen_bond_direction_geometry）：N–H···O近共线180°示例，N–H标0.9 Å、H···O标2.0 Å。 |
| V40 | 40 | required | — | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 未编号视觉（unit_conversion_sidebar）：距离与能量单位说明框；1 Å=10−10 m=10−8 cm=0.1 nm，1 J=0.239 cal等换算。 |

### 8.3 formula（36）

| 编号 | 页 | 分类 | 候选 | 缺陷标签 | 归一化表达式 |
| --- | --- | --- | --- | --- | --- |
| F01 | 40 | required | 4 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | E = k q1 q2 / (D r) |
| F02 | 40 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | Ewater(q1=+1,q2=−1,r=3 Å,D=80)≈−5.8 kJ mol−1; Ehexane(D=2)≈−232 kJ mol−1 |
| F03 | 45 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | ΔSsurroundings = −ΔHsystem/T |
| F04 | 45 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | ΔStotal = ΔSsystem + ΔSsurroundings |
| F05 | 45 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | ΔStotal = ΔSsystem − ΔHsystem/T |
| F06 | 45 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | −T ΔStotal = ΔHsystem − T ΔSsystem |
| F07 | 45 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | ΔG = ΔHsystem − T ΔSsystem |
| F08 | 45 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | ΔSsystem > ΔHsystem/T |
| F09 | 45 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | ΔG = ΔHsystem − T ΔSsystem < 0 |
| F10 | 46 | required | 1 | — | pH = −log10[H+] |
| F11 | 46 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | pH 7.0 ⇒ [H+] = 10^(−7.0) = 1.0×10−7 M |
| F12 | 46 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | H2O ⇌ H+ + OH− |
| F13 | 46 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | K = [H+][OH−]/[H2O] |
| F14 | 47 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | Kw = K[H2O] = [H+][OH−] |
| F15 | 47 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | Kw ≈ 1.8×10−16 ×55.5 = 1.0×10−14 |
| F16 | 47 | required | 1 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | [OH−]=10−14/[H+]; [H+]=10−14/[OH−] |
| F17 | 47 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | pH7 ⇒ [H+]=[OH−]=10−7 M; 0.1 M HCl ⇒ pH1,[OH−]=10−13 M |
| F18 | 47 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | Ka = [H+][A−]/[HA] |
| F19 | 47 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | pKa = −log10(Ka) |
| F20 | 48 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | pH=pKa ⇒ −log[H+]=−log([H+][A−]/[HA]) ⇒ [H+]=[H+][A−]/[HA] ⇒ [A−]/[HA]=1 ⇒ [A−]=[HA] |
| F21 | 49 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | log(Ka)=log[H+]+log([A−]/[HA]) |
| F22 | 49 | required | 2 | — | pH=pKa+log10([A−]/[HA]) |
| F23 | 49 | required | 1 | — | [Acetate]/[Acetic acid]=[A−]/[HA]=10^(pH−pKa) |
| F24 | 49 | required | 1 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | pH9: ratio=10^(9−4.75)=10^4.25≈17800 |
| F25 | 49 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | pH4.75: ratio=10^(4.75−4.75)=10^0=1 |
| F26 | 49 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | SOURCE WRITES pH3: 10^(3−4.75)=10^(−1.25)=0.02; subtraction discrepancy unresolved in source |
| F27 | 49 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | H3PO4 ⇌ H2PO4− ⇌ HPO4^2− ⇌ PO4^3−; pKa=2.12,7.21,12.67 |
| F28 | 49 | required | 1 | — | Δ[H+]unbuffered =10−7.3−10−7.4≈1.0×10−8 M |
| F29 | 49 | required | 1 | — | at pH7.4: [HPO4^2−]/[H2PO4−]=10^(7.4−7.21)=10^0.19≈1.55 |
| F30 | 49 | required | 3 | — | [HPO4^2−]+[H2PO4−]=1 mM; [HPO4^2−]=(1.55/2.55)×1mM=0.608mM; [H2PO4−]=0.392mM |
| F31 | 50 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | at pH7.3: [HPO4^2−]/[H2PO4−]=10^(7.3−7.21)=10^0.09≈1.23 |
| F32 | 50 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | at pH7.3 and total1mM: [HPO4^2−]=0.552mM; [H2PO4−]=0.448mM |
| F33 | 50 | required | 1 | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | acid consumed=(0.608−0.552)mM=0.056mM=5.6×10−5 M |
| F34 | 50 | required | 1 | inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | buffer/unbuffered acid requirement=(5.6×10−5)/(1.0×10−8)=5600 |
| F35 | 40 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 1 Å = 10−10 m = 10−8 cm = 0.1 nm |
| F36 | 40 | required | 0 | inventory_missing, inventory_unresolved, required_inventory_unresolved | 1 kJ = 1000 J; 1 kcal = 1000 cal; 1 J ≈0.239 cal |

### 8.4 unknown（20）

| 编号 | 冻结 ID | 页 | 分类 | 候选 | AI 处置 | 缺陷标签 | 描述 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| U01 | U-V01 | 34 | complex_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 复合分子装置的完整原子连接、功能组成和3D坐标未重建。 |
| U02 | U-V02 | 35 | complex_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 三种TATA蛋白的原子一一对应、序列和坐标未重建。 |
| U03 | U-V03 | 36 | source_scope | 2 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | possible演化时间线/树只作来源示意；完整年代、拓扑和置信度未经外部科学核验。 |
| U04 | U-V04 | 34,37-38,40-41,47-48 | chemical_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 化学图已目视，但未逐原子重建完整键表、所有电荷/原子编号/几何；不可默认为自动结构抽取通过。 |
| U05 | U-V05 | 42 | complex_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 冰/水网络全部节点、氢键边及3D坐标未知。 |
| U06 | U-V06 | 43 | complex_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | DNA磷酸与堆叠结构完整几何、原子映射和坐标未知。 |
| U07 | U-V07 | 51 | undigitized_plot | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 成本曲线所有点和误差范围未数值化，非实时报价。 |
| U08 | U-V08 | 52 | undigitized_venn | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 微生物组集合全部元素、确切数量和面积未重建。 |
| U09 | U-V09 | 52 | complex_map | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 迁移图全部路线/箭头/节点/日期未逐项转录核验；保留图像供后续复核。 |
| U10 | U-V10 | 54 | complex_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 蛋白质折叠三维坐标、拓扑细节以及生物条件例外未重建。 |
| U11 | U-V11 | 56 | chemical_visual | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 图1.24全部化学图的逐原子连接、手性和球半径尚待复核。 |
| U12 | U-V12 | 41,47-49 | undigitized_plot | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 曲线定性方向已记录；完整点集、实验条件/体积与误差未给出或未数值化。 |
| U13 | U-T01 | 44-46 | thermodynamic_conditions | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 本章以恒温生物系统推导自由能；恒压等完整前提未全展开，不能将ΔG<0推广到任意过程。 |
| U14 | U-T02 | 44-45 | source_simplification | 2 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | Second Law写always increases而后文equal or greater；可逆/平衡边界未详述，原文不默改。 |
| U15 | U-T03 | 46-47,49 | chemical_conditions | 2 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | pH、Kw、pKa采用教材浓度近似和给定数值；未补写来源未给的温度/活度/离子强度。 |
| U16 | U-TEXT01 | 40,44-50 | extraction_noise | 2 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | cid字符、正负号/等号/指数损坏、断词及p46严重列间交错；逐字anchor保留原字节，规范化语义仅AI页图读取。 |
| U17 | U-SRC01 | 49 | source_internal_inconsistency | 1 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 来源pH3计算写10^(3−4.75)=10^(−1.25)=0.02；减法应为−1.75。保留原式并隔离争议，不作为正确算术答案。 |
| U18 | U-SRC02 | 50 | unverified_source_statement | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | 原书将血红蛋白基因例定位chromosome9；仅记录来源陈述，未外部核准，不作为科学事实通过。 |
| U19 | U-HIST01 | 50-52,54 | fixed_version_statistics | 1 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved, incorrect, unsupported | 测序成本/基因组与蛋白编码基因数/编码比例/菌细胞比等为固定版本历史估计，未更新为当前统计。 |
| U20 | U-SCI01 | 34-56 | scientific_review | 0 | missing | inventory_missing, inventory_unresolved, required_inventory_unresolved | AI独立参考不等于人工Gold或科学达标；简化措辞、一般化条件和全章必要性分级尚待领域专家复核。 |

## 9. 签署后如何写回

1. 先确认版本绑定：复算 reference_sha256、errata_sha256、review-workbook.json 的 SHA-256，并与 signoff-status.json 的 workbook.sha256 比对；任一不一致立即停止。
2. 逐条填写 human_review：status 改为 signed，填写 reviewer（具名人类）、decided_at（ISO-8601 UTC）、decision、reason、signature_slot。不要修改任何 AI/程序字段。
3. 保存签名证据：分离式 PGP 签名、具名 attestation 或湿签扫描件；把可核验定位符写入 signature_slot。签名载荷至少绑定 id、item_sha256、reference_sha256、errata_sha256、reviewer、decided_at、decision、reason。
4. 逐条复算 item_sha256（排除 human_review 与自身）；若与条目内记录不一致，停止并调查 AI 字段是否被改动。
5. 更新 signoff-status.json：pending_items 减、signed_items 增，按 kind/classification/decision 重算计数，记录 current_workbook_sha256，并把签署条目从 pending_item_refs/pending_frozen_ids 移除。
6. 若签署人对某条 accept_with_changes 或 reject，保留具体 reason，在状态表单列未闭合项；不得把未闭合项计入已签或质量合格。
7. 同时提交工作簿、签署状态表和签名证据；提交信息写清签署范围与未闭合项。不要 force push。
8. 若参考、勘误或 AI 字段变化，必须重新生成工作簿并重新签署；旧签名按 signoff_schema.invalidations 失效。

## 10. 当前不能作出的宣称

- 不得声称本章或整书科学质量合格、人工 Gold 已签、正式 200 原子基准完成。
- 不得把 AI 复评指标、候选映射或缺陷标签当作人工验收结论。
- 不得声称生产 Vault 内容保护、全格式/全版本 Obsidian 兼容、性能/成本/24h 稳定或跨平台可用。
- 本工作簿的 269 条全部待签；未签之前相关质量结论一律保持 pending。

## 11. 自检

生成后已用独立 Python 程序重新读取工作簿、指南和状态表，核对计数、ID 唯一性、冻结参考/候选可追溯性、条目哈希、页锚点 SHA、待签槽位与无长引文；命令、数字和未做事项见同目录 review-workbook-notes.md。

