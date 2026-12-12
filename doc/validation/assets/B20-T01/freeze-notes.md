# B20-T01 冻结清单说明（T01-A 附注，兼 freeze report）

日期：2026-12-12。本文件说明同目录三份机读清单的口径、复算方式与已知偏差；它同时承担执行清单里 T01-A 的 `freeze-report.md` 角色，**不另建第七个文件**。

## 1. 本文件是什么 / 不是什么

- 是：冻结输入的**索引**——谁（哪份 PDF、哪个 run、哪份参考、哪份评审）参与了 B20-T01，它们的 SHA-256、字节数、条目数、页号范围，以及这些数字怎么复算。
- 是：对「25 failed 到底是几类失败」的口径说明与不可相加规则。
- 不是：质量结论、人工 gold、科学正确率声明。参考与评审仍是 AI 产出、`human_review=pending`。
- 不是：教材或响应的搬运。仓库内**只有** ID、页号、哈希、字节数、失败码和判据文字。

## 2. 冻结了哪些输入

| 类 | 位置 | 关键指纹 | 条目 |
| --- | --- | --- | --- |
| 教材 PDF | `/mnt/d/同步/生物竞赛/教材/Biochemistry (Berg, Tymoczko, Gatto & Stryer, Internet Archive).pdf` | `129405d0…c43c37b` / 55,663,426 字节 / 1227 页 | — |
| 章范围 | 物理页 34–56 | 23 页 / 77,563 UTF-8 字节 | 23 页指纹 |
| 语料库 | `…/project/.noetome-corpus/corpus.sqlite` | `fd2bd980…0a856dbaf2` / 172,867,584 字节 | pages 1227 |
| 编译库 | `…/project/.noetome-compile/compile.sqlite` | `369671a0…575cf442` / 4,755,456 字节 | 9 run |
| 冻结 run | `210dde0b-2f51-4012-8ed5-d2ed64325b9b` | `needs_review` / `finished` / IR 100 | 125 attempts |
| AI 参考 | `.artifacts/B19-T01/reference/frozen-reference.json` | `d0dfef79…355903442` | 173/40/36/20 |
| errata | `.artifacts/B19-T01/reference-errata/errata-v1.json` | `cb4dfdc1…da3fd18466` | 1 条（A162） |
| 候选 | `.artifacts/B19-T02/review/indexed-v6-chapter/candidate.json` | `0252bdda…86c48682b5` | 413 atoms |
| 评审报告 | `…/evaluation-validated/report.json` | `4eaeaeb0…3ae25f2d` | 173/413/96/14 |
| 合并评审 | `…/evaluation-validated/independent-review.json` | `3f55ce6c…548c7e1da` | 173/413/96 |
| 四份评审 | `…/parts/part-1..4-review.json` | `92f7b15d` / `5fc46e62` / `2341564b` / `987844c0` | 58/58/57/0 expected |

机读版：`freeze-manifest.json`（含 125 条 attempt 索引、25 条失败 unit、23 页指纹）、`failure-attribution.json`、`retest-freeze.json`。

## 3. 复算结果

| 项 | 期望 | 实测 | 结论 |
| --- | --- | --- | --- |
| PDF SHA-256 | `129405d0b3e7…c43c37b` | 同 | ✅ 一致 |
| PDF 字节 | 55,663,426 | 55,663,426 | ✅ |
| 章页数 | 23（34–56） | 23 | ✅ |
| 页指纹数 | 23 | 23，且 compile.pages 与 corpus.pages 逐页相同 | ✅ |
| attempt 三件套 | 125 × 3 = 375 个文件 | 375 检查 / 0 不符 | ✅ |
| attempts | 125 | 125（100 accepted + 25 failed） | ✅ |
| units | 125 | 125（100 confirmed + 25 failed） | ✅ |
| batches / atoms / evidence / concepts / issues | 100 / 413 / 678 / 413 / 124 | 同 | ✅ |
| 失败码分布 | 13/9/1/1/1 | 13/9/1/1/1 | ✅ |
| 参考 / 候选 / 评审 SHA | 见 §2 | 全部一致（含 pins.json 的原记录） | ✅ |

注：表中「attempt 三件套一致」指**保存文件**的实测哈希与库内记录、与清单里的值三者相同，即冻结原件未被篡改；它**不是**「用当前构建重建的请求与保存请求整包相同」——后者在本 run 不可达（25/25 保存请求的 system 指令与当前构建不同，即 prompt drift），判据已按可执行口径改写为 `retest-freeze.md` 的 R1。

## 4. 分母、交集与不可相加

四个分母，互不相通：

| 分母 | 值 | 谁在用 |
| --- | ---: | --- |
| attempt | 125（本 run）/ 210（全库） | 失败码统计 |
| unit | 125 | 复测样本（48）从这里抽 |
| page | 23 | 页覆盖、页指纹 |
| atom | 413（候选）/ 173（参考） | 召回、准确率、证据、定位、笔记 |

交集与不相交：

- 25 个失败 unit ∩ 413 个候选原子 = **空**：413 个原子全部来自 100 个 accepted unit。
- 25 个失败 unit ∩ 23 页 = **16 页**（另 7 页无失败：35/36/38/42/48/52/55）。
- 48 个复测样本 ∩ 125 个 unit = **48**（25 全量 + 23 对照）；对照与失败 unit 交集为 **0**。
- 173 参考 ∩ 413 候选：**不同产线**，只能比召回，不能相加。

不可相加（写死在 `failure-attribution.json` 的 `non_additivity`）：

1. `100 + 25 = 125` 是 attempt/unit 数，不能与 413（atom）或 23（page）相加。
2. 失败数 25 与召回 88/173、准确 315/413 之间没有加减关系。
3. 25 个失败不是 25 个独立质量单元（16 页、5 类、其中 13 条同一种传输故障）。

## 5. 复算命令与实测输出

以下命令在 `/home/lyinn/project/Noetome-mainline` 下执行，全部只读。

### 5.1 PDF

```bash
sha256sum "/mnt/d/同步/生物竞赛/教材/Biochemistry (Berg, Tymoczko, Gatto & Stryer, Internet Archive).pdf"
stat -c '%s bytes' "/mnt/d/同步/生物竞赛/教材/Biochemistry (Berg, Tymoczko, Gatto & Stryer, Internet Archive).pdf"
```

实测：`129405d0b3e7ade5f7da01a91b99dc738e3b1a9e1ed21bdee08265044c43c37b` 与 `55663426 bytes`。

### 5.2 23 页指纹

```bash
python3 - <<'PY'
import sqlite3
p='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project'
c=sqlite3.connect('file:'+p+'/.noetome-corpus/corpus.sqlite?mode=ro',uri=True)
rows=c.execute('select page_number,page_sha256 from pages where page_number between 34 and 56 order by page_number').fetchall()
print('pages',len(rows))
for n,h in rows: print(n,h)
PY
```

实测：`pages 23`，首行 `34 f99b61c69d9bea311fd770677f347470a191d2c844722dc9e6c0c859e4c5b7a6`，末行 `56 791cee17244f229f40bc9001237355ec4a87f8697192947d179ec5308fd83a50`；23 条全表见 `freeze-manifest.json` 的 `page_fingerprints`。

### 5.3 125 个 attempt 的三件套哈希

```bash
python3 - <<'PY'
import sqlite3,hashlib,os
p='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project'
run='210dde0b-2f51-4012-8ed5-d2ed64325b9b'
root=p+'/.noetome-compile/runs/'+run+'/attempts'
c=sqlite3.connect('file:'+p+'/.noetome-compile/compile.sqlite?mode=ro',uri=True)
rows=c.execute('select request_id,request_sha256,receipt_sha256,response_sha256 from attempts where run_id=?',(run,)).fetchall()
bad=[]
for rid,req,rec,resp in rows:
    for name,want in (('request-body.json',req),('receipt.json',rec),('response.bin',resp)):
        h=hashlib.sha256(open(os.path.join(root,rid,name),'rb').read()).hexdigest()
        if h!=want: bad.append((rid,name))
print('attempts',len(rows),'files_checked',len(rows)*3,'mismatch',len(bad))
PY
```

实测：`attempts 125 files_checked 375 mismatch 0`。

### 5.4 计数

```bash
python3 - <<'PY'
import sqlite3
p='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project'
run='210dde0b-2f51-4012-8ed5-d2ed64325b9b'
c=sqlite3.connect('file:'+p+'/.noetome-compile/compile.sqlite?mode=ro',uri=True)
q=lambda s: c.execute(s,(run,)).fetchone()[0]
print('attempts',q('select count(*) from attempts where run_id=?'),'units',q('select count(*) from units where run_id=?'),'issues',q('select count(*) from issues where run_id=?'))
print(c.execute('select state,count(*) from attempts where run_id=? group by state',(run,)).fetchall())
print(c.execute('select code,count(*) from issues where run_id=? and scope like ? group by code',(run,'unit:%')).fetchall())
PY
```

实测：`attempts 125 units 125 issues 124`；`[('accepted', 100), ('failed', 25)]`；`[('EXTRACT_TIMEOUT', 13), ('EXTRACT_API_INCOMPLETE', 9), ('COMPILE_NO_ATOMS', 1), ('COMPILE_EVIDENCE', 1), ('EXTRACT_KNOWLEDGE', 1)]`。

### 5.5 参考 / 候选 / 评审指纹

```bash
sha256sum .artifacts/B19-T01/reference/frozen-reference.json .artifacts/B19-T01/reference-errata/errata-v1.json \
  .artifacts/B19-T02/review/indexed-v6-chapter/candidate.json \
  .artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/report.json \
  .artifacts/B19-T02/review/indexed-v6-chapter/evaluation-validated/independent-review.json \
  .artifacts/B19-T02/review/indexed-v6-chapter/parts/part-{1,2,3,4}-review.json
```

实测（逐行）：`d0dfef79…903442`、`cb4dfdc1…d18466`、`0252bdda…682b5`、`4eaeaeb0…e25f2d`、`3f55ce6c…c7e1da`、`92f7b15d…4ded61`、`5fc46e62…e4f74c`、`2341564b…4c14fb0e`、`987844c0…a962747105`；条目数 173/40/36/20、1、413/413/124、173/413/96/14、58/58/57/0。

## 6. 仓库洁净检查（无教材长段 / 无响应正文）

做法不是「看一眼」，而是两条机器检查 + 一条人工复核：

1. **教材窗口比对**：把 23 页 `page.text` 每 60 字符切一个窗口（跳过空白占比 > 1/3 的），在三个 JSON + 三个 MD 拼成的文本里找子串。
2. **形状检查**：所有字符串不得含换行；不得出现 JSON 片段（`{"` 之类）；长度上限与人工复核中文串清单。
3. **人工复核**：列出全部含中文的字符串（119 条），逐条确认都是本批撰写的口径文字，没有教材句子或模型输出。

```bash
python3 - <<'PY'
import json,sqlite3,re
p='/mnt/d/Noetome/.artifacts/b19-t02-chapter-20261120/project'
d='/home/lyinn/project/Noetome-mainline/doc/validation/assets/B20-T01'
blob=''.join(open(d+'/'+f,encoding='utf-8').read() for f in ('freeze-manifest.json','failure-attribution.json','retest-freeze.json','failure-attribution.md','retest-freeze.md','freeze-notes.md'))
c=sqlite3.connect('file:'+p+'/.noetome-corpus/corpus.sqlite?mode=ro',uri=True)
tested=hits=0
for pn,pj in c.execute('select page_number,page_json from pages where page_number between 34 and 56'):
    t=json.loads(pj).get('text') or ''
    for i in range(0,max(0,len(t)-60),60):
        w=t[i:i+60]
        if len(re.sub(r'\s','',w))<40: continue
        tested+=1
        if w in blob: hits+=1
print('windows',tested,'hits',hits)
PY
```

实测：`windows 1223 hits 0`。

## 7. 与派发说明/执行清单的偏差（两处，均须记录）

### 7.1 `reasoning_tokens` 不是 9/9 = 8192

派发说明与 `doc/execution/B20_EXECUTION_CHECKLIST_20261212.md` 都写「9 个 `finish_reason=length` 且 `reasoning_tokens=8192`」。实测只有 **5/9** 为 8192，1 条 **8116**，3 条 **usage 无 `completion_tokens_details`**（这 3 条 response id 长度 41/45/41，其余 6 条为 29）。
稳定判据改为：`finish_reason == length`（9/9）+ `completion_tokens == 8192`（9/9）+ `content` 不能解析为 JSON（9/9）。`reasoning_tokens` 只作旁证。

### 7.2 `COMPILE_EVIDENCE` 不是校验器误拒

静态阶段曾把 `indexed_anchors.rs` 的整片段多锚点规则列为「疑似误拒」。T01-D 重放判明：请求指令已明示「本次请求有多个编号时，不能选取全部编号」，模型把 2 个编号全选属**违反契约**，规则保留、契约保持（测试 `b20_t01_replay_whole_unit_model_violation_stays_red`）。因此：

- 责任层由 `pipeline-validator` 改判 `model-semantics`，根因记为 `model_evidence_span_violation`；
- 本卡**唯一**的 RED→GREEN 是 `EXTRACT_KNOWLEDGE`（`plain_text()` 把 `]` 后紧跟 `[` 误判为未声明链接，`ea0ad14` 最小修复）；
- 复测样本 S4 的期望是**保持失败**，不是转 confirmed；R6 已按此改写。

## 8. 未闭合项

1. 参考 173/40/36/20 与四份评审全部 `human_review=pending`；本清单不构成人工 gold。
2. 9 条截断与 13 条超时只能稳定复现，不能离线救回；章节质量结论继续 pending。
3. 必要遗漏 14 条（13/27）仍在，零容忍门必然不通过，须 T02 处理。
4. `review-workbook.json` / `signoff-status.json` 由 T01-B 持续修订，本批只记观察值（734,597 / 18,370 字节），最终哈希须在 L2 报告登记。
5. 复核命令全部为只读；本批未修改任何旧 run、旧 DB、旧验收文件。

## 9. 与同批其他文件的边界

- `review-workbook.json` / `review-workbook.md` / `signoff-status.json`：T01-B 产出，本批只引用、不修改、不代签。
- `offline-replay.md`：T01-D 产出，本批引用其结论（23 保持 / S4 契约保持 / S5 GREEN），不重复重放。
- 本文件与三份机读清单：T01-A/C/E 产出，只读、可复算、不含原文。
