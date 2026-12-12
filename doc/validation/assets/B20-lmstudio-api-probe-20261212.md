# B20 LM Studio 本机 API 独立探测（2026-12-12）

## 结论

- Windows 本机通过 DSH 已保存的 `LOCAL_API_KEY` 调用 `GET http://127.0.0.1:1234/v1/models`，鉴权得到 **HTTP 200**；响应列出 5 个模型，包含 `unlimited-ocr-2` 和 `unlimited-svg`。该事实仅证明 API 鉴权及模型目录响应成功。
- `POST http://127.0.0.1:1234/v1/chat/completions` 对 `unlimited-ocr-2` 的按需调用返回 **HTTP 400**，错误为 `Failed to load model`。没有生成结果、OCR 文本、`finish_reason` 或 `usage`，**不能据此宣称 OCR 可用**。
- 在 OCR 调用失败后，单独调用 `unlimited-svg` 返回 **HTTP 400**：`'url' field must be a base64 encoded image.`。本次 `data:image/svg+xml;base64,...` 输入未被接口接受；没有 SVG 输出，**不宣称图表重绘成功或 SVG 模型可用**。
- 未执行 CLI 模型加载，未改变 LM Studio 配置，未使用其他模型替代，未重复请求失败调用；未写生产 Vault，未读取私人图片。

## 范围与凭据处理

- 凭据来源：Windows 文件 `C:\Users\Lyinn\.dsh\.credentials.yaml` 的 `refs.LOCAL_API_KEY`；使用 PyYAML `safe_load` 在进程内解析。文件未含 `!secret` 标签，因此没有跟随 credentials records secret 的需要。
- 请求仅将密钥放入进程内的 HTTP `Authorization: Bearer ...` 请求头；报告不保存密钥、请求头、base64 图像或完整凭据正文。
- 接口为本机回环地址 `127.0.0.1:1234`。仅执行一次模型目录 GET 及两个指定模型各一次 POST；每个请求有独立 300 秒上限，无自动重试。
- `/v1/models` 的响应对象未逐一解析为加载状态，因此目录列出**不等同于已加载**。OCR 的实际按需加载尝试失败；SVG 请求没有成功生成，不能确认其加载成功。

## 可复核事实

以下时间为响应记录中的 UTC 时间；对应中国标准时间 UTC+08:00。耗时为 Python `time.perf_counter()` 在单次请求前后的实测值。

| 探测 | 开始时间（UTC） | 方法、端点与关键输入 | HTTP | 耗时 | 结果 |
| --- | --- | --- | --- | ---: | --- |
| 鉴权与目录 | 2026-12-12T02:43:47.628392+00:00 | GET `/v1/models` | 200 | 0.082 s | 5 个模型：`unlimited-svg`、`unlimited-ocr-2`、`google/gemma-4-e4b`、`ornith-1.5-9b-2`、`text-embedding-nomic-embed-text-v1.5` |
| OCR | 2026-12-12T02:43:47.742741+00:00 | POST `/v1/chat/completions`；`model=unlimited-ocr-2` | 400 | 1.223 s | `HTTPError`；模型加载失败，无生成结果 |
| SVG | 2026-12-12T02:43:48.966108+00:00 | POST `/v1/chat/completions`；`model=unlimited-svg` | 400 | 3.181 s | `HTTPError`；图像 data URL 被拒绝，无生成结果 |

`GET /v1/models` 的响应 Content-Type 为 `application/json; charset=utf-8`。

## 输入与命令摘要

- 探测实现：Windows Python 3.12.7，标准库 `urllib.request`；请求超时参数 `timeout=300`。
- OCR 图像为临时在内存中生成的 320×120 RGB PNG（1585 bytes）：白底、蓝色边框、黑色可见文本 `LOCAL OCR TEST 42`。图像未写入项目目录；使用 `data:image/png;base64,...`。
- OCR 用户提示逐字为 `Return only the visible text in this image.`；`max_tokens=256`，`temperature=0`。消息为一个 user 消息，content 包含 text 与 image_url 两项。
- SVG 输入为临时在内存中构造的 160×100 简单图形 SVG（288 bytes XML）：边框、圆和三角形；以 `data:image/svg+xml;base64,...` 传输。用户提示逐字为 `Return only SVG`；`max_tokens=256`，`temperature=0`。
- 两个 POST 的 `finish_reason`、`usage`、输出正文均**未获得**，因为 HTTP 层已经失败。OCR 响应 `Content-Type` 未另行记录，不据此推断服务端加载阶段或专用 llama.cpp 的具体版本。

等价于以下不含密钥的调用形态（实际由 Python 在进程内添加鉴权头；不是建议反复重试的命令）：

```text
GET  http://127.0.0.1:1234/v1/models
POST http://127.0.0.1:1234/v1/chat/completions
     model=unlimited-ocr-2; PNG data URL; max_tokens=256; temperature=0
POST http://127.0.0.1:1234/v1/chat/completions
     model=unlimited-svg; SVG data URL; max_tokens=256; temperature=0
```

## 服务端原始错误正文（无密钥）

### `unlimited-ocr-2`

```json
{
    "error": {
        "message": "Failed to load model \"unlimited-ocr-2\". Error: Failed to load model.",
        "type": "invalid_request_error",
        "param": "model",
        "code": null
    }
}
```

这是模型加载失败的直接证据。它本身不能证明专用 llama.cpp 缺失或其具体原因；需另行核验运行时兼容性。

### `unlimited-svg`

```json
{"error":"'url' field must be a base64 encoded image."}
```

## 未测项与边界

- 未测真实 PDF/扫描页、多页或私人资料 OCR；未测中文、表格、公式、版面、准确率、吞吐或长任务性能。
- 未测 `unlimited-svg` 的 PNG/JPEG 光栅图输入；本次只测约定的简单 SVG 图形 data URL，故不能从该响应推断模型本身一定不可加载，或换格式后一定可用。
- 未获得任何 OCR 或 SVG 成功样例，无法核验文字忠实度、SVG 合法性、渲染一致性或图表重绘。
- 未执行 CLI load/unload、服务端日志读取、运行时/引擎切换、模型配置修改或其他模型替代；未验证专用 llama.cpp 的安装与版本。
- 本报告只记录本次有界 API 事实，不是 B20 模型兼容性通过证明。