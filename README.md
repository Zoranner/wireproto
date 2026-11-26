# wireproto

LLM wire protocol codecs — client and server, no I/O.

面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，客户端与服务端共用同一套协议原生类型。不做网络层，不管报文怎么送达。

## 状态

已实现 `chat_completions`、`responses` 与 `openai_images`。共享层有 `sse` 分帧与 `frame` 帧抽象。

`responses` 只建模稳定核心（消息、函数调用、推理项、用量、错误体），shell、mcp、apply_patch 等条目按未建模字段双向保留。

Messages、Gemini、语音与实时语音尚未实现；`/images/edits`、multipart 请求体也不在已实现范围内。分期见 `docs/design/roadmap.md`。

## 能力表

| 协议 | 端点 | 入站 | 出站 | 流式 |
|:---|:---|:---|:---|:---|
| `chat_completions` | `POST /chat/completions` | 请求解码、响应编码 | 请求编码、响应解码 | 是（SSE） |
| `responses` | `POST /responses` | 请求解码、响应编码 | 请求编码、响应解码 | 是（SSE） |
| `openai_images` | `POST /images/generations` | 请求解码、响应编码 | 请求编码、响应解码 | 是（partial image 事件） |

## 验证状态

| 协议 | 证据 |
|:---|:---|
| `responses` | 官方类型定义 + prelay 生产流量验证 |
| `chat_completions` | 官方类型定义 + synthetic fixture，无生产使用 |
| `openai_images` | 官方类型定义 + synthetic fixture，无生产使用 |

「官方类型定义」指按 OpenAPI spec 生成的 `openai-python` 类型逐字段核对，读取日期记在对应模块的文档注释里。synthetic fixture 只能证明编码解码自洽，不能证明与真实上游一致；没有真实报文的协议不能当作已验证。

## 不含

HTTP、TLS、鉴权、连接池、重试、路由、计量、会话管理。没有 `Provider` 枚举，没有默认 `base_url`，没有 canonical request/event，不做跨协议转换。这些属于传输层和网关，见 `docs/design/architecture.md`。

## 数据模型

- 所有类型直接 derive serde，调用方可以用任意 JSON 库。
- 请求、响应、错误体都带 `#[serde(flatten)] extra`，未知字段两个方向都保留。
- 已知枚举取值给 `pub const`，字段类型保持 `String`，规范新增取值不会导致反序列化失败。
- `from_slice` 只保证结构正确，规范约束走显式 `validate()`。
- 内联图像数据保持 base64 字符串，库不解码。

## 测试 fixture

`src/protocols/*/tests/fixtures/*.synthetic.json` 全部是按官方文档构造的样例，不是真实抓包。拿到真实报文后逐个替换，并去掉 `.synthetic` 后缀。

## 发布

打 `vX.Y.Z` 标签推送即触发 `.github/workflows/release.yml`：先跑 fmt、clippy、test，再校验标签版本与 `Cargo.toml` 版本一致，最后发布到 crates.io。仓库没有常驻 CI，检查只在发布时执行。

## 文档

- `docs/design/architecture.md`：边界与分层
- `docs/design/roadmap.md`：分期与里程碑
- `docs/design/extension.md`：新增一个协议的步骤
- `AGENTS.md`：本仓库的工作规则与设计哲学，改动前先读

## 许可

MIT
