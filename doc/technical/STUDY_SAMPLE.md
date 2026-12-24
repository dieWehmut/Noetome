# 离线主题样章 v1

B20-R10 在普通持久编译项目上读取已保存的候选。学习者从「章节导读」进入「主题笔记」，按段落摘录搜索「来源索引」，争议和缺页见「待核对」。手工编排的计划明确指定主题、段落、合并与暂缓采用项。此阶段验证编译、对账和来源定位，计划作者仍须判断原文是否支持改写。自动编排、桌面交互及科学审定另行验收。

## 本地操作

```text
noetome compile study-input PROJECT RUN selection.json
noetome compile export-study PROJECT RUN plan.json PLAN_SHA256 NEW_VAULT
noetome compile verify-study PROJECT RUN plan.json PLAN_SHA256 VAULT
```

输入文件为 UTF-8 JSON，无 BOM、重复键或额外字段。把选页、计划和预先确认的计划文件 SHA-256 放在输出库以外的可信私有位置。复验时沿用同一摘要。更换计划和摘要等于重新指定写作内容，摘要不代表人工签署。三个命令都不启动模型，不重试解析或抽取，不改用量。技术导出 `export-reading` 和固定历史来源的 [draft](STUDY_DRAFT.md) 各自维持原契约。

1. 从 `compile status PROJECT RUN` 读取运行、修订和来源身份。选页格式为 `{"schema_version":1,"run_id":"运行ID","ir_revision":1,"pages":[["来源ID",3],["来源ID",4]]}`。页号从 1 起算，须在原运行范围内。先用 `study-input` 取得 `input_sha256` 与选页数据。输出含引文，按私有材料处理。
2. 在同一事务里核对页状态、已封存的候选处置、请求和回执，按接受记录筛选输入。逐条校验来源原件、页版本、单元、引文摘要和 UTF-8 切片。版本含本运行已结束的尝试，不打开外部账本，不另存技术导出的预算快照。缺少逐项处置的旧运行不能用此格式。
3. 按下例编写计划，使用实际的选页、指纹与原子身份。冻结计划后，用 `export-study` 在项目外的全新私有目录中发布。父目录须事先存在，Windows 继承其 ACL，Unix 暂存目录以 0700 创建。不要在共享可写目录中操作。
4. 复验从项目和外部固定计划重新生成全部预期字节，逐文件比对。缺失、改名、错误映射、替换或正文编辑均停止复验，不会覆盖手改内容。只忽略 Obsidian 自建的 `.obsidian` 配置，其他新增文件也会触发不一致。复验失败后不可沿用先前的高亮位置。

## 自编计划示意

下列值是示例，不能直接套用到真实材料。

```json
{
  "schema_version": 1,
  "selection": {"schema_version":1,"run_id":"运行ID","ir_revision":1,"pages":[["来源ID",3]]},
  "input_sha256": "study-input 返回的摘要",
  "title": "读图",
  "topics": [{
    "title": "图中以厘米标注边长",
    "paragraphs": [{
      "text": "图一的边长为 3 cm。",
      "claims": [{
        "atom_id": "输入ID",
        "phrase": "图一的边长为 3 cm。",
        "anchors": [["边长", "边长"], ["3 cm", "3 cm"]],
        "conditions": [["图一", "图一"], ["cm", "cm"]]
      }]
    }]
  }],
  "pending": []
}
```

- 每个输入有唯一主要去向。每个 `phrase` 必须在段内唯一出现，所有范围的并集覆盖完整段落。按顺序保留 `qualifiers`，`conditions` 逐项给出原字段及正文中的对应文字。已知测量值和单位须在同一处连续出现，未知测量或反证进入 `pending`，每项含 `atom_id`、`reason`。
- `anchors` 至少一对，分别是支持引文中可查的片段和正文的必留文字。原文忽略空白，可跨连续切片。它能查漏词和变更，无法自行证明同义、因果或数值换算成立。编辑须逐项选择有区分力的核对词，按需用 `explanation` 说明推导，`caveat` 单列未采用的细节。合并用 `merge_into` 指向同段代表原子，合并文字必须落在其规范解释内。
- 标题和段落为单行纯文本，可使用 Unicode 上标和单位。固定文件名及章节链接由编译器生成。独立的 `.noetome-study.json` 保存输入、文件摘要、段落、主张和去向。以正文 UTF-8 半开区间定位，按原子回查证据角色，再用 `compile evidence PROJECT RUN EVIDENCE_ID` 读取原页核对。文档没有附带 PDF。
- 样章入口最多选 32 页，运行最多 10,000 个物理页、20,000 个单元、20,000 条原子、40,000 条处置、100,000 条证据。选页文件上限 64 KiB，计划 1 MiB，每类查询累计 32 MiB，选页数据 8 MiB，每个 Markdown 文件 16 MiB。限额用于控制本地内存，与模型费用无关。
