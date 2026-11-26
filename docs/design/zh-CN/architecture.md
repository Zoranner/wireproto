# wireproto 架构与边界

[English](../architecture.md) | 中文

## 定位

面向 AI 模型 API 的线协议编解码库。客户端与服务端共用同一套类型，只处理报文字节，不处理报文如何送达。

## 范围

本库负责：

- 协议原生的请求、响应、事件与错误类型
- 每个已支持协议的字节级编码与解码
- 增量 SSE 分帧
- 由 `validate()` 承担的规范约束检查

客户端、端点、鉴权、路由、重试、计量与会话状态由嵌入它的 SDK 或网关承担。需要 canonical 模型的调用方在这套类型之上自建映射层。

## 为什么这样切

`lmkit` 0.1.1 的形状是 SDK：`Provider` 枚举 × 模态矩阵 × `reqwest`。结果是 `memo-brain` 和 `refinery-app` 各 vendored 一份完全相同的副本，`provider-relay` 又自建了六千多行 codec，三处都要跟着协议演进走。

对话协议的差异不在字段名，而在语义：带签名的思考块要回放、`tool_result.is_error` 有意义、缓存用量有三种口径、`stop_reason` 可能是 `refusal`、不支持的参数会被静默忽略。任何统一模型只能把这些压成 `Value`，然后调用方各写一遍解包。

所以边界定成：协议原生类型在各自模块里，公共层只留与语义无关的管道。

## 分层

```text
byte-level shared   sse / frame / body / error
protocol modules    chat_completions / responses / messages / gemini / openai_images / openai_audio
```

依赖只允许一个方向：协议模块依赖共享层，共享层不知道任何协议存在。协议模块之间禁止互相引用，这条由 CI 脚本检查。

## 共享层准入

只有**两个以上协议同时需要**的能力才允许进共享层，否则留在协议目录内。这条防的是公共层慢慢长成第二个统一 SDK。

当前规划的共享内容：

- `sse`：SSE 分帧的双向编解码（增量解码器 + 编码器）
- `frame`：`Text` / `Binary` 帧抽象，SSE 与 WebSocket 共用
- `body`：`Json` / `Multipart` / `Bytes` 三种请求体
- `error`：codec 级错误（JSON 解码失败、缺字段、规范校验失败），不含传输错误

## 协议模块模板

每个协议一个目录，包含：

| 文件 | 内容 |
|:---|:---|
| `mod.rs` | `Request` / `Response` / 内容片段 / 协议枚举 |
| `stream.rs` | `StreamEvent` 与累加器；无流式的协议不建此文件 |
| `error.rs` | 该协议的错误体结构 |
| `headers.rs` | 规范要求的头名常量 |
| `validate.rs` | 规范约束检查，可选 |
| `tests/` | fixture 驱动的测试 |

对外入口命名统一：`Request`、`Response`、`StreamEvent`、`ErrorBody`、`validate`。形状各写各的，名字保持一致。

## 数据模型约定

- **serde 直接派生**。调用方可以用任意 JSON 库，不必经过本库的包装函数。
- **未知字段保留**。请求、响应、错误体都带 `#[serde(flatten)] extra: Map<String, Value>`，两个方向都不丢。
- **枚举不穷尽规范取值**。已知取值给常量和辅助方法，字段类型保持字符串，或用带 `Unknown` 变体的枚举。规范新增取值时不能因为反序列化失败而拒绝整条报文。
- **解码不校验**。`from_slice` 只保证结构正确；规范约束（例如 Messages 的 `max_tokens` 必填）放在显式 `validate()`。网关需要先收下再判断，解码即拒会堵死这条路。
- **base64 保持字符串**。图像与音频的内联数据不在这里解码，调用方需要时自行处理，库不因此引入依赖。

## 命名与发布

crate 名 `wireproto`，仓库 `Zoranner/wireproto`，首版 `0.1.0`。旧的 `lmkit` 冻结在 0.1.1，不再演进。

传输层将来是兄弟 crate：`wireproto-http`、`wireproto-ws`、`wireproto-axum`，依赖单向指向 `wireproto`。传输层只搬字节，不认识协议语义，也不允许出现厂商地址表或鉴权预设。

## 边界

本库止于字节层。传输与连接池、重试与退避、厂商目录、能力矩阵、默认端点、跨协议转换、embedding、rerank、MCP、A2A，以及实时语音的连接与会话状态机，由外围 SDK 或网关承担。实时语音的事件编码与顺序校验在本库内。
