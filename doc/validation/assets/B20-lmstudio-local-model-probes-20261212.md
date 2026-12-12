# B20 本地 Unlimited-OCR-2 / Unlimited-SVG 真实探测回执

日期：2026-12-12。范围：DSH已保存本地凭据的LM Studio鉴权、两个目标模型的有限真实调用，以及一张冻结教材图的SVG对照。未启动B20任务、未改产品代码或旧run、未写生产Vault、未改LM Studio全局默认参数。

## 1. 凭据与服务

- 端点：`http://127.0.0.1:1234/v1/models`、`/api/v0/models`、`/v1/chat/completions`。
- 凭据来源：DSH已保存本地凭据，引用名 `LOCAL_API_KEY`。脚本仅在进程内读取并解析，未打印密钥、Authorization头或凭据正文；Noetome正式实现不得复制DSH凭据仓库。
- 两个模型列表接口均HTTP200，目录包含 `unlimited-ocr-2`、`unlimited-svg`，均登记VLM；最初state=not-loaded。目录存在不证明已加载或图像能力。
- 独立API代理使用合成320×120 PNG，OCR一次HTTP400；SVG data URL一次HTTP400，错误为 `{"error":"'url' field must be a base64 encoded image."}`。详见 [独立API报告](B20-lmstudio-api-probe-20261212.md)。
- 主代理后续使用PNG/JPEG data URL成功调用SVG，故SVG-data URL协议拒绝不能写成SVG架构不支持。

## 2. Unlimited-OCR-2：当前运行时阻断

- 本机 `D:/lmstudiomodels/AtomicChat/Unlimited-OCR-2-GGUF/Unlimited-OCR-2-BF16.gguf`，5,884,466,304 B；`mmproj-Unlimited-OCR-2-F16.gguf`，825,245,856 B。
- 资源估算 `-c 32768 --gpu max --parallel 1` 为7.62 GiB，只是估算。
- 主代理真实文本smoke：2026-12-12 10:42:43 +08:00，temperature=0、max_tokens=16、HTTP400、1,299 ms，没有模型输出或usage。
- 独立图像探针：temperature=0、max_tokens=256、HTTP400、1.223 s，服务端message=`Failed to load model "unlimited-ocr-2". Error: Failed to load model.`，type=`invalid_request_error`，param=`model`；没有OCR文本、finish_reason或usage。
- LM Studio日志精确错误：`error loading model: unknown model architecture: 'unlimited-ocr2'`；`LMSTUDIO_STARTUP_ERROR` code=`model_load_failed`。
- [转换仓库说明](https://huggingface.co/AtomicChat/Unlimited-OCR-2-GGUF)要求专用llama.cpp支持路径。本轮未安装补丁运行时、未测试其他llama.cpp、未宣称官方原生模型路径不可用。当前结论是**本机LM Studio的现有后端与此GGUF不兼容**。

## 3. Unlimited-SVG：真实调用成功但质量门未过

### 3.1 简单图形探针

- 本机 `D:/lmstudiomodels/markldn/Unlimited-SVG-GGUF/Unlimited-SVG-Q8_0.gguf`，3,125,988,384 B；`mmproj-Unlimited-SVG-F16.gguf`，825,245,696 B。
- 文字smoke：HTTP200、6,973 ms，输出空content、completion_tokens=1；只证明服务可加载/响应，不证明文本能力。
- 合成PNG输入SHA256 `7b00d92af2c10b55b401ba8529ff18a549d94091537d959fc75bb9b196ae0705`，`<image> SVG:`、temperature=0、max_tokens=4096。HTTP200、1,362 ms、finish_reason=stop、764字符、completion_tokens=276。
- SVG SHA256 `81f431622ae4edd1538ec041582cb7e9705967f401b60a61f03ef40b08074bab`；含圆、矩形、连接线和`A to B`。隔离Edge预览PNG SHA256 `673acf63d6654de98679a38b37d5260f8b99eb461614004092cc7d92cbdcd0a8`；结构可见，位置/比例与原图不完全一致，仅工程smoke。

### 3.2 冻结真实教材图探针

- 来源：既有 `.artifacts/B16-T02/ocr/mineru-32/page-01/raw/images/page_0_chart_11.jpg`，真实教材三域系统发育图。
- 原图SHA256 `b3d5fb79998f0fafc42cd0540d3e31b6588b18ec780a42f134569f9d3e933098`。
- 两次请求都用 `<image> SVG:`、temperature=0、max_tokens=8192；保留原始SVG，未自动改正标签。

| 项目 | 第一次 | 第二次 |
| --- | --- | --- |
| HTTP/耗时/finish | 200 / 4,509 ms / stop | 200 / 4,187 ms / stop |
| 字符/输出token | 4,761 / 1,513 | 4,467 / 1,457 |
| SVG SHA256 | `e03c6a77c2b2ec1a7db159885ae0d6f4719a49808234647153864f6cb6df41c2` | `2f2daa520cf5ad50e6b1a67353a4ccc16ec88e2e88b51ede63c25fd220f57999` |
| XML（严格UTF-8） | pass | pass |
| 标签/语义 | LUCA中文重复3次，无`(LUCA)`，`Archea`拼写错误；分支组误称growth-curves；文字/图标重叠、几何偏移 | LUCA一次且有`（LUCA）`（全角括号），Archaea正确；Bacteria标签缺失；图标与文字重叠、几何偏移 |
| 科学质量 | 未通过 | 未通过 |
| 隔离预览PNG SHA | `7c41fc10914d641d4303621e251222d5e5a1c2490160e54457d0068be6972f79` | `443b4094a45b10a9c131a55816e71e394170624971ade5d8cddaf81407b96b98` |

- 原始教材没有具名人工签署的参考SVG，不能用工程fixture或这两次输出称真实教材科学重绘通过。
- 第一次校验曾因Windows PowerShell默认编码读UTF-8无BOM文件产生乱码/解析失败；严格`UTF8Encoding(false,true)`和`LoadXml(string)`后XML通过，未把读取器编码问题错误归到模型。
- SVG sanitize当前只核了结构/元素/脚本/外部引用等有限项目；不能外推完整恶意SVG安全、Obsidian兼容或科学坐标正确。

## 4. 参数与配置决策

- 已验证请求参数：`<image> SVG:`、temperature=0、教材max_tokens=8192。两次有效XML但SHA不同且错误变化，**低温不是确定性或科学通过保证**。
- 教材响应约4.2–4.5秒，只覆盖这一张小图，不证明整书吞吐。
- 模型默认`llm.prediction.temperature=0.6`、`llm.load.contextLength=32768`；加载实例仍`parallel=4`、`ttlMs=3600000`、`engineConfigFileEnabled=false`。
- 本轮**未修改全局默认**。原因是尚未得到科学质量通过的参数；仅对单次请求使用temperature=0，不把实验值写成全局优化。
- SVG `-c 32768 --gpu max --parallel 1`估算4.97 GiB；实际加载时整机显存曾约11,275 MiB/空闲723 MiB，不是隔离进程峰值。后续优先单槽/串行、空闲卸载，实测视觉投影位置与Flash Attention后再决定。
- 当前CLI无`--flash-attn` load选项，不能把后端配置猜测当成CLI参数。

## 5. 冻结OCR样本与下一步

- 32张真实OCR原页已在本机 `.artifacts/B16-T02/ocr/source-pages/page-XX.png`，与ZIP逐字节SHA相符。
- ZIP `D:/Noetome/.artifacts/B16-T02/ocr-evidence-20261114-v2.zip`，35,750,285 B，SHA256 `a6415cd409477ef873de0ce3c7944b601d84afe5f3a380ab37b83b180a7b1f4b`。
- page-01原页SHA `0f065141cab736ac52bcdf424a22e5af145429abcd14c1ce5c56024a86b915d6`；page-02 `3383e9d449a49945aa625d533df6c9c7cbcfa4d7beb43971e13888e36c7d3ef9`。
- 旧引擎最终规范化结果须按版本定位：Paddle0.8.3最终`normalized`在ZIP `ocr/paddle-32-batch1/page-XX/`，现存解压目录前11页为旧Paddle1.6/失败记录，不能混用。
- 前4页16项观察是有限先验对照，其余为后验锚点核对；没有32页完整科学gold或全书召回率。
- B20执行：先补隔离兼容OCR运行时，再在这些原页做单页对照；SVG先生成隔离候选、核对文字/关系/几何，失败保留原图，不进入知识事实。

## 6. 证据位置和边界

- 原始隔离证据根：`D:/NoetomeBuilds/b20-local-model-probes-20261212/`。包含OCR/SVG smoke、合成图、教材两次SVG、XML回执、预览PNG、Edge日志和隔离profile。
- 原始数据不入公开仓库；仓库只保留不含密钥的摘要/指纹。Edge profile和原始模型输出不作为生产资产。
- 未测：OCR专用运行时实际兼容、OCR质量/坐标/速度、SVG重复性超过两次、全教材SVG科学质量、原生DPAPI、产品适配器、整书、24小时或跨平台。
- B20完整插入方案：[B20_GAP_REVIEW_AND_PLAN_20261212.md](../../execution/B20_GAP_REVIEW_AND_PLAN_20261212.md)。独立适配设计：[B20-local-model-adapter-design-20261212.md](B20-local-model-adapter-design-20261212.md)。