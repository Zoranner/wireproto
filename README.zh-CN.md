# wireproto

面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，不做网络层。

`wireproto` 负责解码和编码 AI 模型 API 的线格式，让客户端与服务端共用同一套协议原生类型。调用方交给它请求体或响应流，拿回类型化结构；发送、鉴权和路由由调用方负责。

## 范围

本库负责一层：

- 每个已支持协议的字节级解码与编码
- 协议原生的请求、响应、事件与错误类型
- 增量 SSE 分帧
- 由 `validate()` 承担的规范约束检查

HTTP、TLS、鉴权、路由、重试、计量与会话状态属于传输层，以及嵌入本库的网关。需要 canonical 模型的网关在这套类型之上自建映射层。

## 安装

```text
cargo add wireproto
```

## 协议

| 协议 | 端点 | 入站 | 出站 | 流式 |
|:---|:---|:---|:---|:---|
| `chat_completions` | `POST /chat/completions` | 请求解码、响应编码 | 请求编码、响应解码 | SSE |
| `responses` | `POST /responses` | 请求解码、响应编码 | 请求编码、响应解码 | SSE |
| `openai_images` | `POST /images/generations` | 请求解码、响应编码 | 请求编码、响应解码 | SSE（中间图） |

共享层：`sse` 承担增量事件流分帧，`frame` 提供文本帧与二进制帧。

`responses` 只建模稳定核心：消息、函数调用、推理项、用量与错误体；shell、MCP、apply_patch 等条目通过 `extra` 映射双向保留。

[路标](docs/design/roadmap.zh-CN.md)列出了接下来的协议：Anthropic Messages、Gemini、语音、实时语音、`/images/edits` 与 multipart 请求体。

## 用法

解码请求并应用规范约束：

```rust
use wireproto::protocols::chat_completions::{Request, validate};

let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
let request = Request::from_slice(body)?;
validate(&request)?;
```

消费流式响应：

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

类型直接 derive serde，调用方可以用任意 JSON 库：

```rust
let request: wireproto::protocols::chat_completions::Request =
    serde_json::from_value(value)?;
```

## 设计原则

- **字节是唯一契约。** 库负责字节与协议原生类型之间的转换。公开 API 是类型化的；除 `extra` 映射外，`serde_json::Value` 只作为调用方的中间态。
- **协议原生。** 每个协议保留自己的字段名与语义；canonical 模型与跨协议转换留在库外。
- **宽容解码，显式校验。** 解码只保证结构正确，规范约束放在 `validate()`。未知字段双向保留，已知枚举用 `String` 加常量，规范新增取值不会导致解码失败。
- **共享层两个消费者才准入。** 只有第二个协议也需要时，能力才进入 `sse`、`frame` 或 `body`。
- **依赖最小。** 只依赖 `serde` 与 `serde_json`。

## 验证状态

| 协议 | 证据 |
|:---|:---|
| `responses` | 官方类型定义，加上 `provider-relay` 的生产流量验证 |
| `chat_completions` | 官方类型定义，加 synthetic fixture，尚无生产流量 |
| `openai_images` | 官方类型定义，加 synthetic fixture，尚无生产流量 |

「官方类型定义」指按 OpenAPI spec 生成的 `openai-python` 类型逐字段核对。synthetic fixture 只能证明编码解码自洽，不能证明与真实上游一致。

## fixture

`src/protocols/*/tests/fixtures/` 下的文件要么是真实抓包，要么是按文档构造的样例。按文档构造的样例一律带 `.synthetic` 标记；拿到真实报文后替换。

## 发布

推送 `vX.Y.Z` 标签会触发 `.github/workflows/release.yml`：先跑格式检查、clippy 与测试，再校验标签版本与 `Cargo.toml` 一致，最后发布到 crates.io。仓库没有常驻 CI，检查只在发布时执行。

## 文档

- [设计边界](docs/design/architecture.zh-CN.md)
- [路标](docs/design/roadmap.zh-CN.md)
- [新增协议](docs/design/extension.zh-CN.md)
- [仓库规则](AGENTS.zh-CN.md)

英文版本是主版本，位于同名文件：[README](README.md)、[仓库规则](AGENTS.md) 以及每份设计文档。

## 许可

MIT
