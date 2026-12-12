# B20 本地双模型验证与并行接入终审

日期：2026-12-12。范围：有限真实LM Studio探测及B20接入规划，不是B20实现、模型质量或科学验收。

## 结论

- **真实探测：GO（仅限已执行的鉴权、OCR失败、SVG有限调用和两张图样）。**
- **OCR-2生产可用：NO-GO，当前LM Studio后端不支持`unlimited-ocr2`。**
- **真实教材SVG科学重绘：NO-GO，有限输出存在标签/几何错误，且无具名参考SVG。**
- **B20接入规划：GO，可接续，未启动任何主卡。**

## 独立证据审查

审查者：`local-probe-evidence-review`，只读。P0=0、P1=0、P2=2。

- 核实OCR HTTP400与精确 `unknown model architecture: 'unlimited-ocr2'`、SVG独立data URL拒绝与主代理PNG/JPEG成功的区别。
- 独立重算简单输入/输出SHA和真实教材两次SVG/预览SHA；确认OCR无输出、SVG的HTTP/耗时/usage/XML/错误描述一致。
- 确认简单图只有工程smoke；真实图LUCA重复/拼写、Bacteria缺失、图标重叠与几何偏移均未通过科学质量。
- 两个P2：默认配置“未改”只代表本轮探测，不是完整历史基线；密钥审查覆盖有限，不能声称完整历史库扫描。
- 主代理补做真实LOCAL_API_KEY的进程内字节扫描：新规划、三份回执和隔离证据目录命中0；未输出secret。这个补充只覆盖指定文件，不扩大为所有历史记录。

## 独立规划审查

审查者：`local-model-plan-review`，只读。初审计划级NO-GO；主代理修订后复核**GO，P0=0/P1=0/P2=0**。

初审及修复：

1. 来源晋级依赖：T01候选/parser和离线fixture，T02既有文本修复不消费未审OCR revision；若T03才签来源/科学门，新revision只能进后续明确范围，不能让T02依赖未来结果。
2. 认证基线：T01入口先重放旧local_openai=none/loopback/固定路径、云端env和拒绝负例；T04/T05仅是内部阶段，不增加B20主卡。
3. 独立凭据：新profile的bearer仅用户输入且DPAPI保存，不回退云端env/凭据；none仅loopback无Authorization；远程仅明确授权HTTPS，禁redirect；UI/后端同一校验，变更使旧probe失效。
4. 科学/回退：OCR未知bbox/非法坐标不晋级；SVG消毒后隔离渲染，未审只显示unreviewed，原图回退不写scientific_quality=passed。
5. 旧32页是4页先验+28页后验工程观察，不整体倒签gold；新23页、视觉/公式/未知、交集/并集和排除理由须人签。
6. 卡内A–F互斥新模块/测试，主执行者独占workbench/store/provider/image_fidelity和共享schema，重叠排队；OCR blocked不锁SVG/离线parser。

审查者曾把辅助设计T04/T05误称为主卡，随后已澄清：主三卡保持T01→T02→T03，T04/T05只是内部阶段。最终复核明确没有新增P0/P1/P2。

## 实测摘要

- DSH LOCAL_API_KEY已用于安全鉴权，GET模型接口200；秘密未打印。Noetome正式实现将用独立用户profile，不读DSH凭据仓库。
- OCR2真实文本/图像均HTTP400，日志精确`unknown model architecture: 'unlimited-ocr2'`；没有OCR文字或坐标。
- SVG文本smoke HTTP200空content只证响应；简单PNG真实SVG输出、隔离Edge预览，只有工程smoke。
- 教材JPEG两次temperature0/max_tokens8192均HTTP200/XML有效/可预览：第一次LUCA重复3次、无(LUCA)、Archea错拼；第二次改善但Bacteria缺失、图标重叠/几何差异，科学均未通过。
- 请求temperature0不等同确定性或质量；默认temperature0.6/context32768保持，本轮无全局调参。SVG单槽32768/gpu max估算4.97GiB，OCR估算7.62GiB均不等于加载。
- 本轮加载的unlimited-svg已卸载，lms ps为空；显存曾约11275MiB，卸载后约4183MiB。

## 主代理验证

- `python3 scripts/devlog.py check`：65项通过，未修改账本。
- 规划/回执相对链接：0错误；Markdown空白检查通过。
- 原始证据在隔离 `D:/NoetomeBuilds/b20-local-model-probes-20261212`，仓库只存摘要/指纹；未改产品源码、旧run或生产Vault。
- 文档：[计划](../../execution/B20_GAP_REVIEW_AND_PLAN_20261212.md)、[主回执](B20-lmstudio-local-model-probes-20261212.md)、[独立API回执](B20-lmstudio-api-probe-20261212.md)、[适配设计](B20-local-model-adapter-design-20261212.md)。