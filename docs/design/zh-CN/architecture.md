# wireproto 架构与边界

[English](../architecture.md) | 中文

## 定位

面向 AI 模型 API 的线协议编解码库。本库负责报文字节，送达由调用方负责。

## 规范与消费方中立

官方类型定义和合规报文定义协议面。消费方需求可以说明协议面的哪一部分被使用，但不改变字段形状、必填性或校验规则。

需要不同容错或厂商字段的消费方，把该策略留在本库之外。

## 分层

```text
byte-level shared   sse / frame / body / error
protocol modules    chat_completions / responses / messages / gemini / openai_images / openai_audio
```

依赖只允许一个方向：协议模块依赖共享层，共享层不知道任何协议存在。协议模块之间禁止互相引用，这条由 `tests/module_isolation.rs` 检查。

## 观察

严格解码与观察产生不同的结果。严格类型、`from_slice`、`validate()` 与编码定义协议符合性。观察保留字节、定位 JSON 成员，并报告独立字段和约束的结果，不要求形成完整协议值。观察结果没有协议编码入口。

模型声明生成字段的必填性、名称、类型、未知字段归属和约束入口，序列化与反序列化继续由 Serde 派生实现。单字段观察把该字段的精确 JSON 范围交给同一 Rust 字段类型的 `Deserialize` 实现。需要完整父对象的转换只能通过严格解码取得，观察路径可以保留其原文。

精确字节指送达观察边界的字节。SSE 事件数据等解释后的载荷拥有自己的范围和来源，不会表示成输入流中的一个精确切片。观察限制只影响分析和保留。严格解码与不透明转发不继承这些限制。

## 共享层准入

只有**两个以上协议同时需要**的能力才允许进共享层，否则留在协议目录内。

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
| `stream.rs` | `StreamEvent`；只有终止事件不携带完整结果时才包含累加器 |
| `error.rs` | 该协议的错误体结构 |
| `headers.rs` | 协议拥有的头名常量；传输层拥有时省略 |
| `validate.rs` | 规范约束检查，可选 |
| `tests/` | fixture 驱动的测试 |

OpenAI 协议面见 `docs/specs/2026-12-03-openai-protocol-surface-design.md`。

对外入口命名统一：`Request`、`Response`、`StreamEvent`、`ErrorBody`、`validate`。形状各写各的，名字保持一致。

## 数据模型约定

- **serde 直接派生**。调用方可以用任意 JSON 库，不必经过本库的包装函数。
- **未知字段保留**。请求、响应、错误体都带 `#[serde(flatten)] extra: Map<String, Value>`，两个方向都不丢。
- **枚举不穷尽规范取值**。已知取值给常量和辅助方法，字段类型保持字符串，或用带 `Unknown` 变体的枚举。规范新增取值时不能因为反序列化失败而拒绝整条报文。
- **解码不校验**。`from_slice` 只保证结构正确；规范约束（例如 Messages 的 `max_tokens` 必填）放在显式 `validate()`。网关需要先收下再判断，解码即拒会堵死这条路。
- **base64 保持字符串**。图像与音频的内联数据保持 base64 字符串。

## 边界

本库覆盖协议原生的请求、响应、事件与错误类型、每个已支持协议的字节级编码与解码、增量 SSE 分帧，以及 `validate()` 承担的约束检查。传输与连接池、重试与退避、鉴权、路由、计量、会话状态、厂商目录、能力矩阵、默认端点、canonical 模型、跨协议转换、embedding、rerank、MCP、A2A，以及实时语音的连接与会话状态机，由外围 SDK 或网关承担。实时语音的事件编码与顺序校验在本库内。
