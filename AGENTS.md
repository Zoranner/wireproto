# wireproto 工作规则

本文件是本仓库的常驻规则。每次改动代码、文档、测试或依赖前先读一遍，再读 `docs/design/architecture.md`（边界与分层）和 `docs/design/roadmap.md`（范围与分期）。三份文件冲突时停下来报告，不自行改方向。

## 定位

面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，客户端与服务端共用同一套协议原生类型。不是 SDK，不是统一抽象层，不是网关。理由见 `docs/design/architecture.md`。

## 设计哲学

### 字节是唯一契约

库只做 bytes → 类型 → bytes。`serde_json::Value` 是调用方的中间态，不作为公开 API 的形状，只有 `#[serde(flatten)] extra` 例外。调用方手里已经有 `Value` 时，自己用 `serde_json::from_value` 转换；库不为某一种调用方管道新增入口。

### 协议原生不做归一化

没有 canonical request、没有 canonical event、没有跨协议转换。谁有 canonical 模型，谁在自己的仓库写 bridge。`provider-relay` 的 `InternalRequest` 映射属于它的 `codec/bridge/`，不属于本库的公开接口。

### 宽容解码显式校验

- `from_slice` 只保证结构正确；规范约束（必填、取值范围、互斥参数）放显式 `validate()`
- 未知字段双向保留，空的已知字段不因缺省而被拒绝
- 已知取值用 `String` + `pub const`，不写会因规范新增取值而整条报错失败的 enum
- 错误体这类来自上游和网关的结构，字段用 `Option` 收下缺字段的情况

### 共享层两个消费者才准入

只有两个以上协议同时需要的能力才允许进 `sse` / `frame` / `body` / `error`。单消费者的便利留在协议目录内。提前抽象和重复实现一样有害。

### 依赖是最小承诺

目前只允许 `serde`（derive）与 `serde_json`。新增依赖必须说明协议本身为什么需要它，并在提交正文写出理由。不引 `thiserror`（自己实现 `Display` + `std::error::Error`）、不引 `reqwest` / `tokio` / `axum` / `anyhow` / `base64`。

### 证据顺序官方规范优先

- 字段名只从官方类型定义或真实报文抄，不凭记忆写；模块文档注明来源与读取日期
- 下游代码只证明「这条规范面有没有人用」，不决定字段形状
- 下游需要某个未实现端点时，先确认它是否属于协议本身的必答面，再决定做不做；不为单个下游提前补协议面
- 标准行为（SSE 分帧等）以规范为准，不向下游已有的简化实现看齐

## 落地要求

- 每个请求、响应、错误体都带 `#[serde(flatten)] pub extra: Map<String, Value>`
- 公开入口命名：`Request` / `Response` / `StreamEvent` / `ErrorBody` / `validate`；模块内只有一个端点时用这套名字，多个端点时用带端点语义的名字
- 内联图像、音频数据保持字符串，库不解码
- fixture 必须标明来源：真实抓包不带 `.synthetic`，按文档构造的必须带 `.synthetic`，并在该协议的 `tests/mod.rs` 与 README 标注；没有真实报文时不写「真实响应」
- 新增协议按 `docs/design/extension.md` 的六步走，最后一步是共享层准入复查
- 库代码不使用 `unwrap` / `expect`；测试代码可以用，但失败信息要能定位
- 协议模块之间禁止互相引用，`tests/module_isolation.rs` 会检查

## 文档

- 段落和列表项各写一行，不手动折行；只有在段落、列表项或章节之间才换行
- 标题不写序号，步骤顺序靠章节先后表达
- 命令示例没有平台专属语法时用 `text` 代码块，只有确实依赖某个终端时才标注 `powershell` 或 `sh`
- 文档只写稳定的原则、事实和边界，不写过程记录、推测和待办清单

## 非目标

HTTP、TLS、鉴权、连接池、重试、路由、计量、会话管理；厂商目录、能力矩阵、默认端点；canonical 模型与跨协议转换；embedding、rerank、MCP、A2A。传输层是兄弟 crate，不在本仓库。

## 验证

提交前必须运行：

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

无法执行时说明原因和影响范围，不把未验证写成通过。`rust-version = "1.85"` 目前只是声明，本机工具链高于它，MSRV 未实测。

## 提交

标题用英文祈使句，一个提交只表达一个可独立审查的交付物；正文写能被 diff 证明的事实，不写验证命令和执行过程。提交、推送、打标签、发布分别授权。
