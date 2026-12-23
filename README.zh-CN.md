# wireproto

![wireproto](https://raw.githubusercontent.com/Zoranner/wireproto/HEAD/docs/assets/wireproto-header.svg)

[![crates.io](https://img.shields.io/crates/v/wireproto.svg)](https://crates.io/crates/wireproto)
[![downloads](https://img.shields.io/crates/d/wireproto.svg)](https://crates.io/crates/wireproto)
[![docs.rs](https://img.shields.io/docsrs/wireproto)](https://docs.rs/wireproto)
[![license](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![stars](https://img.shields.io/github/stars/Zoranner/wireproto)](https://github.com/Zoranner/wireproto)

[English](README.md) | 中文

wireproto 是面向 AI 模型 API 的 Rust 线协议编解码库。

OpenAI 的 JSON 报文和 SSE 流可以直接解析成带类型的消息，修改后写回字节。客户端与服务端共用同一套类型。

本库以官方协议类型为准。针对单一消费方的兼容策略留在消费方。

## 支持的协议

| 协议 | 模块 | 端点 | 报文 | 流式 |
|:---|:---|:---|:---|:---|
| OpenAI Chat Completions | `chat_completions` | `POST /chat/completions` | 请求、响应、错误体 | SSE，`[DONE]` 结束 |
| OpenAI Responses | `responses` | `POST /responses` | 请求、响应、错误体 | SSE，以 `response.completed`、`response.failed` 或 `response.incomplete` 结束 |
| OpenAI Images | `openai_images` | `POST /images/generations` | 请求、响应、错误体 | SSE，部分图像事件与 `image_generation.completed` |

每个 fixture 都记录来源。依据官方类型构造的样例在文件名中带 `.synthetic`；真实抓包不带标记，并在协议的 `tests/mod.rs` 中写明来源。

Anthropic Messages、Gemini、语音与实时语音在 [路标](docs/design/zh-CN/roadmap.md) 里。

## 安装

```text
cargo add wireproto
```

依赖 `serde`（derive）与 `serde_json`，源码全部是 safe Rust。

## 使用

解码请求并检查规范约束：

```rust
use wireproto::protocols::chat_completions::{Request, validate};
use wireproto::Result;

fn main() -> Result<()> {
    let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
    let request = Request::from_slice(body)?;
    validate(&request)?;
    println!("{}", request.model);
    Ok(())
}
```

改写字段后编码回字节：

```rust
use wireproto::protocols::chat_completions::{Request, validate};
use wireproto::Result;

fn main() -> Result<()> {
    let body = br#"{"model":"gpt-5.4","messages":[{"role":"user","content":"hi"}]}"#;
    let mut request = Request::from_slice(body)?;
    request.model = "gpt-5.4-mini".to_owned();
    validate(&request)?;
    let outgoing = request.to_vec()?;
    println!("{}", outgoing.len());
    Ok(())
}
```

读取流式响应并还原完整结果：

```rust
use wireproto::protocols::chat_completions::{StreamAccumulator, StreamEvent};
use wireproto::{sse, Result};

fn main() -> Result<()> {
    let transcript = r#"data: {"id":"chatcmpl-1","object":"chat.completion.chunk","created":1735689600,"model":"gpt-5.4","choices":[{"index":0,"delta":{"content":"Hi"},"finish_reason":null}]}

data: [DONE]

"#;

    let mut decoder = sse::Decoder::new();
    let mut accumulator = StreamAccumulator::new();
    for event in decoder.push(transcript.as_bytes())? {
        accumulator.push(&StreamEvent::from_event(&event)?);
    }
    let assembled = accumulator.finish();
    assert_eq!(assembled.choices[0].content, "Hi");
    Ok(())
}
```

## 观察非规范报文

```rust
use wireproto::observe::{Captured, FieldState, Limits};
use wireproto::protocols::responses::{Request, observation};

let bytes = br#"{"model":"gpt-5.4","metadata":["upstream"]}"#;
let captured = Captured::borrowed(bytes);
let observed = observation::request(&captured, Limits::default());

assert_eq!(observed.field("model").unwrap().state(), FieldState::Decoded);
assert_eq!(observed.field("metadata").unwrap().state(), FieldState::TypeMismatch);
assert!(Request::from_slice(bytes).is_err());
```

观察保留原输入供转发使用，并报告能够独立读取的字段及其位置。观察结果不能进入编码入口。修改后的报文仍需构造成严格协议类型并通过 `validate()`。

响应和单个流事件的 JSON 正文使用同一组操作：

```rust
use wireproto::observe::{Captured, FieldState, Limits};
use wireproto::protocols::responses::observation;

let response = br#"{"id":"resp_1","metadata":["upstream"]}"#;
let captured = Captured::borrowed(response);
let observed = observation::response(&captured, Limits::default());
assert_eq!(observed.field("id").unwrap().state(), FieldState::Decoded);
assert_eq!(observed.field("output").unwrap().state(), FieldState::MissingRequired);

let event = br#"{"type":"response.created","response":{"id":"resp_1"}}"#;
let captured = Captured::borrowed(event);
let observed = observation::event(&captured, Limits::default());
assert_eq!(observed.field("kind").unwrap().state(), FieldState::Decoded);
```

SSE 事件把解释得到的 `data` 字节交给 `observation::event`。SSE 解码器和事件边界仍属于流处理层。

也可以先在字节边界保留完整记录，再进入协议观察：

```rust
use wireproto::observe::Limits;
use wireproto::protocols::responses::observation;
use wireproto::sse::observation::Splitter;

let transcript = b"data: {\"type\":\"response.created\"}\n\n";
let mut splitter = Splitter::new(4096);
let mut records = Vec::new();
splitter.feed(transcript, |record| records.push(record));
assert_eq!(records[0].wire(), Some(transcript.as_slice()));
let data = records[0].data().unwrap().unwrap();
let captured = wireproto::observe::Captured::owned(data.into_bytes());
let event = observation::event(&captured, Limits::default());
assert_eq!(event.field("kind").unwrap().state(), wireproto::observe::FieldState::Decoded);
```

## 报文保真

- 字段名与枚举取值取自官方类型定义，各模块文档记录来源与读取日期
- 未建模的字段保存在 `extra` 中并保留逻辑值；精确字节、重复成员和数字写法通过观察取得
- 已知枚举是 `String` 配 `pub const` 常量，规范后来新增的取值照样解码
- 内联图像与音频数据保持 base64 字符串

## 校验与报错

- `from_slice` 只做结构检查，`validate()` 检查必填非空字段和各模块 `validate()` 文档中列出的范围
- `Error` 区分 JSON 解码失败（带位置）、校验失败（带字段名）与非 UTF-8 的流式文本，并实现 `std::error::Error`

## 类型

| 角色 | 类型 | 职责 |
|:---|:---|:---|
| 报文 | `Request` / `Response` / `ErrorBody` | 承载协议原生字段；`from_slice` 解码，`to_vec` 编码 |
| 流式事件 | `StreamEvent` | 把一条 SSE 事件转换成协议事件 |
| 流式累积 | `chat_completions::StreamAccumulator` | 按索引合并增量片段并给出完整结果 |
| SSE 分帧 | `sse::Decoder` / `sse::encode` | 增量解码任意切片，输出标准 `text/event-stream` 文本 |
| 帧 | `frame::Frame` | `Text` 与 `Binary` 两种线上帧，SSE 与 WebSocket 共用 |
| 观察 | `observe::Captured` / `observe::Observation` | 保留字节、报告独立字段读取结果，不提供编码入口 |
| SSE 观察 | `sse::observation::Splitter` / `Record` | 保留线上记录、报告保留限制并解释 `data`，不要求先解码协议事件 |
| 错误 | `wireproto::Error` | 解码与校验报文时产生的 JSON、UTF-8 与约束错误 |

Images 模块的报文类型按端点命名为 `GenerationRequest` 与 `GenerationResponse`。报文类型都实现 `Serialize` 与 `Deserialize`，可以用 `serde_json::from_value` 与 `to_value` 接进已有的 `Value` 流程。

## 文档

- [架构](docs/design/zh-CN/architecture.md)：分层、边界、数据模型规则与消费方中立。
- [路标](docs/design/zh-CN/roadmap.md)：当前协议面与后续工作。
- [新增协议](docs/design/zh-CN/extending.md)：从样例到测试的接入步骤。
- [仓库规则](AGENTS.md)：实现、文档与提交约定。

## 许可证

MIT，见 [LICENSE](LICENSE)。
