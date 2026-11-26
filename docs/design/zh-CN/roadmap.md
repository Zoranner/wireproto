# wireproto 路线

[English](../roadmap.md) | 中文

## 第一阶段范围

按 `provider-relay` 现有的协议面确定，不按「市面上常用」确定。

事实依据：`prelay-protocol` 的 `ProviderProtocol` 只有 `ChatCompletions`、`Responses`、`ImagesGenerations` 三个值；`prelay-server` 的入站目录是 `inbound/v1/{chat, responses, images, models}`，没有 `messages`。

因此第一阶段做三个协议，每个都要双向：入站解码 + 出站编码。

| 模块 | 入站 | 出站 |
|:---|:---|:---|
| `chat_completions` | 解析 `/v1/chat/completions` 请求，编码响应与 SSE | 编码上游请求，解析响应与 SSE |
| `responses` | 解析 `/v1/responses` 请求，编码响应与事件流 | 同上 |
| `openai_images` | 解析 `/v1/images/*` 请求，编码结果 | 同上 |

`messages`、`gemini`、语音、实时语音不在第一阶段：它们不在 prelay 的协议面上，提前做只会推迟可用时间。

## 里程碑

### M0 骨架与模板

交付：

- workspace 与 `crates/wireproto`
- 协议目录模板与新增协议的操作说明
- `openai_images`，仅 `/images/generations`，JSON 请求与响应
- fixture 驱动的测试框架
- CI：`cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test --all-features`
- 协议隔离检查：`protocols/<a>` 中出现 `protocols::<b>` 即失败

本阶段只做 `openai_images` 的 `/images/generations` JSON 请求与响应。`sse` / `frame` / `body` 共享模块等到第二个消费者出现再引入，multipart 与 `/images/edits` 留到后续阶段。

完成标志：三条 CI 全绿；round-trip 与未知字段保留用例通过；新增协议的步骤可照着走通。

### M1 chat_completions

交付：消息与内容片段（文本、图像、音频、文件）、工具定义与 `tool_calls`、采样参数、`extra`、SSE 双向编解码、`delta` 与工具调用累加器、错误体、头常量。

这一阶段引入 `sse` 与 `frame`：chat 与 responses 两个协议都要流式，准入条件成立。

完成标志：fixture round-trip 通过；同一份 SSE 转录按 1 字节切片喂入，事件序列与整体喂入一致；非法 JSON、缺必填字段、未知枚举值各自落到预期错误。

### M2 responses

交付：input items、output items、工具调用、推理项、事件流、错误体。

这一阶段把与 `chat_completions` 共用的 `body` 抽出来（图像 multipart 与音频二进制是后续消费者，但 responses 的请求体形态已经足够验证 `Json` 分支）。

完成标志：同 M1；另加与 prelay 现有 fixture 的结构等价断言。

规范版本在开工前 pin 住，并写进模块文档；规范演进时以新版本号新增，不原地改语义。

### M3 prelay 迁移与对拍

交付：`provider-relay` 依赖 `wireproto`，删除 `codec/providers/{chat_completions,responses}` 与图像 codec；保留 `codec/bridge/*`、能力矩阵、路由、鉴权与计量。

完成标志：

- 同一批 fixture 喂两套实现，解码结构、编码字节、SSE 事件序列一致
- `provider-relay` 现有测试全绿
- 删除本地实现后没有残留引用

## 后续阶段

| 阶段 | 内容 | 前置 |
|:---|:---|:---|
| 对话协议补齐 | `messages`（Anthropic Messages）、`gemini`（`generateContent`，含图像与音频 parts） | 无，可并行 |
| 语音 | `openai_audio`：转写（multipart 请求）与合成（二进制响应） | `body` 抽象已稳定 |
| 实时语音 | 事件枚举、文本/二进制帧、顺序校验器 | `frame` 抽象已稳定 |
| 传输层 | `wireproto-http`、`wireproto-ws`、`wireproto-axum` | 同一段发送代码在第三个仓库重复出现后 |
| 一致性验收 | 对 Open Responses 一致性套件提供测试适配 | `responses` 稳定 |

## 新增一个协议的步骤

1. 收集真实报文：成功响应、流式转录、错误体各至少一份，落成 fixture
2. 建目录，先写 `Request` / `Response` / `StreamEvent`，字段以 fixture 为准
3. 写 `ErrorBody`、`headers` 常量、`validate`
4. 加 Cargo feature，在 README 的能力表加一行
5. 补三类测试：round-trip、逐字节喂流、拒绝用例
6. 检查是否出现了「第二个协议也需要」的能力；有才抽到共享层

## 待确认的问题

以下内容在动手前按官方文档确认，确认后再写进类型：

- Gemini 图像与音频输出的具体字段（`responseModalities`、`speechConfig` 等）
- 实时语音的事件名与帧类型（OpenAI Realtime、Gemini Live 各自版本）
- `openai_images` 是否支持流式部分图，若支持，事件形状是什么
- Open Responses 具体采用哪个不可变版本

## 边界

本库止于协议编解码。embedding、rerank、MCP、A2A、厂商抽象、跨协议转换、会话管理与重试策略由外围 SDK 或网关承担。
