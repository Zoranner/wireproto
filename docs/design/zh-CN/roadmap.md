# wireproto 路线

[English](../roadmap.md) | 中文

## 协议现状

| 模块 | 端点 | 方向 | 流式 |
|:---|:---|:---|:---|
| `chat_completions` | `/v1/chat/completions` | 解码请求、编码响应 | SSE |
| `responses` | `/v1/responses` | 解码请求、编码响应 | SSE |
| `openai_images` | `/v1/images/generations` | 解码请求、编码响应 | SSE |

## 后续

| 工作 | 内容 | 前置 |
|:---|:---|:---|
| Anthropic Messages | `messages` 协议 | 无 |
| Gemini | `generateContent`，含图像与音频 parts | 无 |
| 语音 | `openai_audio`：转写与合成 | `body` 抽象 |
| 实时语音 | 事件类型、文本与二进制帧、顺序校验 | `frame` 抽象 |
| 传输层 | `wireproto-http`、`wireproto-ws`、`wireproto-axum` | 多个消费方出现重复发送代码 |
| 消费方接入 | 网关依赖本库并删除本地 codec | 已支持协议稳定 |
| 一致性验收 | Open Responses 套件适配 | `responses` 稳定 |

## 待确认的问题

以下内容在动手前按官方文档确认，确认后再写进类型：

- Gemini 图像与音频输出的具体字段（`responseModalities`、`speechConfig` 等）
- 实时语音的事件名与帧类型（OpenAI Realtime、Gemini Live 各自版本）
- `openai_images` 是否支持流式部分图，若支持，事件形状是什么
- Open Responses 具体采用哪个不可变版本
