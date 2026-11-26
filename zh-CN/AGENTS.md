# wireproto 仓库规则

[English](../AGENTS.md) | 中文

本文件是本仓库的常驻规则。改动代码、文档、测试或依赖前先读一遍，再读 `../docs/design/zh-CN/architecture.md`（边界与分层）与 `../docs/design/zh-CN/roadmap.md`（范围与顺序）。三份文件冲突时停下来报告，不自行选择方向。

## 定位

面向 AI 模型 API 的线协议编解码库：吃字节、吐字节，客户端与服务端共用同一套协议原生类型。本库位于字节层；传输与网关职责由调用方承担。判断依据见 `../docs/design/zh-CN/architecture.md`。

## 设计原则

### 字节是唯一契约

库负责字节与类型之间的双向转换。公开 API 保持类型化；`serde_json::Value` 是调用方的中间态，`#[serde(flatten)] extra` 是明确记录的例外。调用方手里已有 `Value` 时，用 `serde_json::from_value` 转换。

### 协议原生

每个协议保留自己的字段名与语义。canonical 模型与跨协议转换由调用方承担；`provider-relay` 的 `InternalRequest` 映射属于它的 `codec/bridge/`。

### 宽容解码，显式校验

- `from_slice` 只保证结构正确；规范约束（必填字段、取值范围、互斥参数）放在 `validate()`
- 未知字段双向保留，缺省的已知字段保持缺省
- 已知取值用 `String` 加 `pub const`，规范新增取值仍可解码
- 来自上游与网关的错误体用 `Option` 字段，缺字段的错误体也能解码

### 共享层两个消费者才准入

只有第二个协议也需要时，能力才进入 `sse`、`frame`、`body` 或 `error`。单消费者的便利留在协议目录内。

### 依赖是一项承诺

依赖集合是 `serde`（derive）与 `serde_json`。新增依赖必须在提交正文写出协议层面的理由。`Display` 与 `std::error::Error` 直接实现；网络、运行时与编码类 crate 留在库外。

### 官方规范优先

- 字段名取自官方类型定义或真实报文，模块文档记录来源与读取日期
- 消费方代码说明某条规范面是否在用，字段形状以规范为准
- 消费方需要尚未实现的端点时，先核对该端点是否属于协议的必答面
- 标准行为（如 SSE 分帧）以规范为准，由消费方跟进对齐

## 实现要求

- 每个请求、响应与错误体都带 `#[serde(flatten)] pub extra: Map<String, Value>`
- 公开入口命名：`Request`、`Response`、`StreamEvent`、`ErrorBody`、`validate`；单端点模块用这套名字，多端点模块用带端点语义的名字
- 内联图像与音频数据保持字符串
- fixture 记录来源：真实抓包不带标记，按文档构造的样例带 `.synthetic`，并在该协议的 `tests/mod.rs` 与 README 写明来源
- 新增协议按 `../docs/design/zh-CN/extension.md` 的六步执行，最后一步是共享层复查
- 库代码避免 `unwrap` 与 `expect`；测试可以使用，失败信息要能定位
- 协议模块之间保持独立，`tests/module_isolation.rs` 负责检查

## 文档

- 写清楚代码做什么、负责什么；用正面表述描述能力
- 段落与列表项各写一行；行尾换行只用于分隔段落、条目与章节
- 标题不带序号，顺序由章节先后表达
- 命令示例用 `text` 代码块，只有命令依赖特定终端时才标注具体 shell
- 记录稳定的原则、事实与边界；过程记录、推测与待办清单留在文档外
- 英文是源语言；每个语言的译文放在原版旁边的 `<locale>/` 目录，例如 `README.md` 旁边的 `zh-CN/README.md`，并链接回英文原文

## 边界

本库止于字节层。传输层与嵌入本库的网关负责 HTTP、TLS、鉴权、连接池、重试、路由、计量与会话状态。厂商目录、能力矩阵、默认端点、canonical 模型与跨协议转换由调用方承担。传输层是兄弟仓库。

## 验证

提交前运行：

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

某项检查无法执行时，说明原因与影响范围，未验证的内容不进入结论。`rust-version = "1.85"` 目前是声明值，本机工具链更高，MSRV 验证待执行。

## 提交

标题用英文祈使句，一个提交只表达一个可独立审查的交付物。正文写 diff 能证明的事实，不写验证命令与过程描述。提交、推送、打标签、发布分别授权。
