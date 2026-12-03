# OpenAI 三条链路协议规范

状态：评审草案。

## 背景与目标

`wireproto` 当前只维护三条 OpenAI 字节层链路：Chat Completions、Responses 和 Images。

三条链路都已经具备请求、响应、流事件、错误体和校验入口，但公开类型、流式契约、错误体和测试口径还没有统一。

本规范的目标是把这三条链路收口到同一套可执行、可验收的契约，补齐缺口，不扩大协议面。

覆盖面已经足够。本阶段不新增协议，只把现有三条链路做扎实。

## 范围与非目标

纳入本规范：

- `chat_completions`：`POST /chat/completions`
- `responses`：`POST /responses`
- `openai_images`：`POST /images/generations`

不纳入本规范：

- 其他协议、端点或共享层抽象
- HTTP、TLS、认证、路由、重试、连接复用和计量
- canonical model、跨协议转换和供应商兼容性
- 传输层 header 常量
- 为其他协议预埋 `body`、multipart 或组装器

三条链路之外的内容不属于本规范。

## 当前事实与问题

三条链路都有 request、response、stream event、error body 和 `validate`。覆盖面不是缺口，缺口在契约一致性。

公开类型中仍有 raw 字段，但已经按 `raw-by-design` 分类。Responses 的 `tool_choice`、`reasoning`、`text`、`error` 和 `input.output` 已改为 typed；剩余 `Value` 字段都有登记和理由。

Chat 的 `tool_choice` 是 typed enum；Responses 现在使用 typed `ToolChoice`。两者按协议原生形状保留差异。

Chat 有 `StreamAccumulator`；Responses 和 Images 依赖终止快照。架构模板已经改为只在终止事件不携带完整结果时要求 accumulator。

三个模块各有一份 `ErrorBody` 和 `ErrorDetail`。重复是刻意设计，结构一致性测试已经加入。

模块名 `openai_images` 与 `chat_completions`、`responses` 不对称。

架构模板已经改为：`headers.rs` 只在协议拥有头名常量时存在，accumulator 只在终止事件不携带完整结果时存在。

fixtures 全部是 synthetic，没有 captured conforming sample。

Responses 的 partial `Response` 快照在 typed decode 时失败。这个严格性符合官方契约，本文明确把它排除在合规输入之外。

## 规范决策

### 协议面

三条链路是本阶段的完整协议面，不新增其他协议。

每条链路必须同时具备四类消息：请求、响应、流事件和错误体。缺少任何一类都不算达到验收状态。

公开入口名称固定如下：

| 模块 | 请求 | 响应 | 流事件 | 错误体 |
|:---|:---|:---|:---|:---|
| `chat_completions` | `Request` | `Response` | `StreamEvent` | `ErrorBody` |
| `responses` | `Request` | `Response` | `StreamEvent` | `ErrorBody` |
| `openai_images` | `GenerationRequest` | `GenerationResponse` | `StreamEvent` | `ErrorBody` |

`openai_images` 的名称保持不变。该前缀标识 OpenAI 图像生成族；与另外两个模块的不对称是有意保留的，本阶段不重命名。

### 类型边界

每个模块拥有自己的协议原生类型。协议模块不得引用其他协议模块；`tests/module_isolation.rs` 负责检查。

每个请求、响应和错误体必须带有 `#[serde(flatten)] pub extra: Map<String, Value>`。

未知字段必须在每个已建模层级双向保留。

规范标记为可选的已知字段在缺失时，编码后必须仍然缺失。

必填字段必须与官方定义一致。缺少必填字段属于 JSON 解码错误，不是校验错误。

已知枚举值必须是 `String` 加 `pub const`。规范后续新增的值仍然必须可以解码。

内联二进制数据必须保持字符串。库不解码 base64。

稳定的协议形状必须使用明确类型。`serde_json::Value` 不能作为 typed 字段的通用替代。

### Raw 字段政策

`Value` 只允许出现在以下类别：

- 形状属于其他规范的任意 JSON Schema 或 grammar 内容
- 没有稳定协议类型的供应商相关细节
- 为了双向保真而保留的废弃字段

`extra` 是未知字段的唯一位置。公开的 `Value` 字段必须有记录在案的理由，不能作为尚未完成建模工作的逃逸口。

每个模块必须维护 raw 字段登记表，记录字段名、类别、理由和目标状态：`raw-by-design` 或 `typed-before-stable`。

### Chat Completions raw 字段

| 字段 | 类别 | 目标 |
|:---|:---|:---|
| `Request.function_call`、`Message.function_call` | 废弃的旧调用 | `raw-by-design` |
| `AudioParam.voice` | 字符串或对象 | `raw-by-design` |
| `ResponseFormat.json_schema` | JSON Schema | `raw-by-design` |
| `FunctionDefinition.parameters`、`Tool.function.parameters` | JSON Schema | `raw-by-design` |
| `Choice.logprobs`、`StreamChoice.logprobs` | 供应商相关 logprob 细节 | `raw-by-design` |

### Responses raw 字段

| 字段 | 类别 | 目标 |
|:---|:---|:---|
| `InputPart.image_url` | 不同规范版本中的字符串或对象 | `raw-by-design` |
| `OutputPart.annotations` | 多种引用标注 | `raw-by-design` |
| `TextFormat.schema` | JSON Schema | `raw-by-design` |
| `Tool.parameters` | JSON Schema | `raw-by-design` |

### Images raw 字段

| 字段 | 类别 | 目标 |
|:---|:---|:---|
| `StreamEvent.usage` | 事件形状的 usage 细节 | `raw-by-design` |

### 解码与校验

`from_slice` 只检查结构。它必须拒绝缺少必填字段、错误 JSON 类型和非法 UTF-8。

`validate` 必须检查文档化约束：必填字符串非空、数值范围、互斥参数和必需伴随字段。

校验失败必须指出字段和规则。

必填字段不得通过默认值接受部分快照。

`validate` 不得拒绝官方规范允许的值，包括后来新增的字符串枚举值。

### 错误体

`ErrorBody.error` 必须存在并且是对象。

`ErrorDetail.message`、`ErrorDetail.kind`、`ErrorDetail.param` 和 `ErrorDetail.code` 必须是可选的，使部分错误体仍可解码。

每个协议模块拥有自己的 `ErrorBody` 和 `ErrorDetail` 类型。三份定义必须与 OpenAI 错误对象结构一致。

重复是有意保留的：协议模块保持独立，每个模块拥有自己的错误面。必须增加结构一致性测试，防止三份定义漂移。

### 流契约

`sse::Decoder` 必须遵循 WHATWG 事件流规则：去掉一个前导 BOM，接受 CRLF、CR 和 LF，忽略注释，多行 `data` 以 LF 连接，空行分发事件，流结束时未闭合的事件丢弃。

`sse::encode` 必须写出标准 `text/event-stream` 字节。

Responses 和 Images 以 JSON 的 `type` 字段为准。SSE 的 `event` 名只是提示，不要求与 `type` 一致。

Chat Completions 用 `StreamEvent::Chunk` 表示单个 JSON chunk，用 `StreamEvent::Done` 表示以 `[DONE]` 开头的 data。

Responses 没有 `[DONE]`。`response.completed`、`response.failed` 和 `response.incomplete` 是终止事件。

Responses 的 `response.created`、`response.completed`、`response.failed` 和 `response.incomplete` 在带 `response` 字段时，必须携带完整的 `Response` 快照。

部分 `Response` 快照不是合规事件。库不得放宽 `Response` 必填字段或增加默认值来接受它。

Images 使用 `image_generation.partial_image` 和 `image_generation.completed`。它没有 `[DONE]`；流在 completed 事件后结束。

只有终止事件不携带完整结果时，才需要流组装器。

Chat Completions 必须提供 `StreamAccumulator`，因为 chunk 是片段，`[DONE]` 不携带结果。

Responses 和 Images 不要求组装器，因为终止事件携带完整结果。架构模板不得再要求每个流式模块都有 accumulator。

### 共享层

这三个模块的共享层是 `sse`、`frame` 和 crate 级 `Error`。

三个协议的请求体和响应体都是 JSON。本规范不要求 `body` 或 multipart 抽象。

HTTP 头名属于传输层。本规范不为这些协议增加 `headers` 模块。

协议错误体留在各自协议模块内。共享 `error` 模块只承载 codec 级的解码、校验和 UTF-8 错误。

### 命名

`GenerationRequest` 和 `GenerationResponse` 是 Images 的固定名称。

`openai_images` 是 Images 的固定模块名。

本规范不重命名任何模块或公开类型。命名不对称作为已知契约保留，不通过改名扩大本次变更。

## 影响面

- `src/protocols/chat_completions/`
- `src/protocols/responses/`
- `src/protocols/openai_images/`
- `src/sse.rs`
- `tests/module_isolation.rs`
- `tests/fixture_origin.rs`
- `docs/design/architecture.md` 的协议模板

## 测试与 fixtures

每个协议必须提供请求、响应、流和错误体 fixtures。

每个 fixture 必须记录来源。文档推导的样本在文件名中带 `.synthetic`。真实抓取的合规样本不带标记，并在协议的 `tests/mod.rs` 中记录来源。

协议的 `tests/mod.rs` 和 README 必须说明 synthetic 与 captured 来源；`tests/fixture_origin.rs` 负责检查。

测试必须覆盖：

- 每个已建模字段的解码
- 可选字段缺失
- 每个已建模层级的未知字段保留
- 缺少必填字段
- 错误字段类型
- 初次发布后新增的已知枚举值
- SSE chunk 边界、CRLF、CR、注释、多行 data 和未完成的最终事件
- 协议特定的终止条件
- 部分错误体
- 三份错误体的结构一致性

除 synthetic 样本外，每个协议应至少包含一个真实抓取的合规 fixture。

## 验收

只有以下条件全部成立，三个模块才算达到发布状态：

- 每个 raw `Value` 字段都出现在模块登记表中，并有目标状态
- 标记为 `typed-before-stable` 的字段不再是公开 `Value`
- 每个请求、响应、流事件和错误体符合官方必填性
- 每个模块具备上述必需的 fixtures 和测试；真实抓取 fixture 仍为 SHOULD 级
- 三份错误体通过结构一致性测试
- 架构模板与本文的流式、共享层和命名规则一致
- `cargo fmt --all -- --check` 通过
- `cargo clippy --all-targets --all-features -- -D warnings` 通过
- `cargo test --all-features` 通过
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features` 通过

## 风险与未决

- Responses 的 `ToolChoice` 在反序列化时按 `type` 检查变体必填字段；未知 `type` 仍保留为 `Object`，以便规范扩展。手动构造的 `ToolChoiceObject` 仍由请求的 `validate()` 兜底。
- 真实合规 fixtures 依赖可用的符合规范流量；没有样本时只能保留 synthetic，并在验收说明中写明。
- 三份错误体定义可能随时间漂移；结构一致性测试是必需项。
- 架构模板已同步到本规范；后续新增协议仍需按同一规则维护。
- Responses partial `Response` 快照不在接受范围内；不要把放宽必填字段当作兼容方案。
- 模块命名不对称在本阶段保留，不通过重命名增加迁移成本。

## 完成条件

- 三条链路各自具备请求、响应、流事件和错误体的完整公开契约。
- 所有公开 `Value` 字段都有登记和明确目标，不再存在未分类的 raw 字段。
- 流式终止条件和组装器规则在代码、测试和架构文档中一致。
- 三条链路的 schema、fixtures 和负向测试达到验收要求。
- 不新增协议，不扩大共享层，不改变 crate 的字节层边界。
