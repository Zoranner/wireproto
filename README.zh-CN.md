# wireproto

面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，不做网络层。

`wireproto` 把 LLM API 的 JSON 与 SSE 报文转成类型化的 Rust 值，再转回字节。客户端与服务端共用同一套协议原生类型，每个协议保留自己的字段名与语义，你手里已有的字节可以直接交给它。

## 特性

- 每个已支持协议的请求、响应、错误与流式事件类型
- 纯 serde 类型：任意 JSON 库可用，未知字段往返保留
- 结构化解码，协议要求的约束交给 `validate()`
- 增量 SSE 分帧，任意切片边界都能正确解析
- 只依赖 `serde` 与 `serde_json`

## 支持的协议

| 协议 | 端点 | 请求 | 响应 | 流式 |
|:---|:---|:---|:---|:---|
| OpenAI Chat Completions | `POST /chat/completions` | 解码、编码 | 解码、编码 | SSE |
| OpenAI Responses | `POST /responses` | 解码、编码 | 解码、编码 | SSE |
| OpenAI Images | `POST /images/generations` | 解码、编码 | 解码、编码 | SSE |

## 安装

```text
cargo add wireproto
```

## 快速开始

解码请求并应用协议要求的约束：

```rust
use wireproto::protocols::chat_completions::{Request, validate};

let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
let request = Request::from_slice(body)?;
validate(&request)?;
```

读取流式响应：

```rust
use wireproto::protocols::chat_completions::{StreamAccumulator, StreamEvent};
use wireproto::sse;

let mut decoder = sse::Decoder::new();
let mut accumulator = StreamAccumulator::new();
for event in decoder.push(chunk)? {
    accumulator.push(&StreamEvent::from_event(&event)?);
}
let assembled = accumulator.finish();
```

所有类型都 derive `Serialize` 与 `Deserialize`，可以用任意 JSON 库：

```rust
let request: wireproto::protocols::chat_completions::Request =
    serde_json::from_value(value)?;
```

## 解码行为

- `from_slice` 保证结构正确，协议文档里的约束由 `validate()` 检查
- 未知字段通过 `extra` 双向往返保留
- 已知取值是字符串，配 `pub const` 常量，API 新增取值仍能解码
- 内联图像与音频数据保持 base64 字符串

## 后续协议

Anthropic Messages、Gemini、语音、实时语音，以及带 multipart 请求体的图像编辑。

## 文档

- [架构](docs/design/architecture.zh-CN.md)
- [路标](docs/design/roadmap.zh-CN.md)
- [新增协议](docs/design/extension.zh-CN.md)
- [仓库规则](AGENTS.zh-CN.md)

英文版本是主版本，位于同名文件：[README](README.md)、[仓库规则](AGENTS.md) 以及每份设计文档。

## 许可

MIT
