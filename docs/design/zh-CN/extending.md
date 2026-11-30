# 新增一个协议

[English](../extending.md) | 中文

每步都要留下可检查的产物。

## 记录规范来源

- 在模块文档里写明官方类型定义或文档页面，以及读取日期
- 消费方报文只能说明协议面被使用，不能定义字段形状
- 写类型前先记录必填字段、可选字段、取值范围和互斥参数

## 收集真实报文

- 优先使用合规的真实抓包；单一消费方的流量只是证据，不是规范
- 成功响应、流式转录、错误体各至少一份，落到 `src/protocols/<module>/tests/fixtures/`
- 真实抓包的文件不带后缀，文件名和来源要写进 `tests/mod.rs`
- 按官方文档构造的样例带 `.synthetic` 后缀，`tests/mod.rs` 要说明它们不是真实抓包
- README 标注 fixture 来源

## 建目录与最小类型

- 新建 `src/protocols/<module>/mod.rs`，在 `src/protocols/mod.rs` 加 `pub mod <module>;`
- 先写 `Request` / `Response`，字段以 fixture 为准；只有流式协议才建 `StreamEvent`
- 模块只有一个端点时用 `Request` / `Response`；多个端点时用带端点语义的名字，例如 `GenerationRequest` 与 `EditRequest`
- 每个请求、响应、错误体都带 `#[serde(flatten)] pub extra: Map<String, Value>`
- 已知取值写成 `pub const`，字段类型保持 `String`；不要用会因规范新增取值而反序列化失败的 enum

## 补齐错误体头常量与校验

- `ErrorBody`：错误信封和错误详情都带 `extra`，字段用 `Option` 收下缺字段的错误体
- `headers.rs`：只有协议自带、编解码层需要识别的头名常量时才建，例如 `anthropic-version`
- `Authorization` / `Content-Type` 属于传输层，不进协议模块
- `validate.rs`：规范的必填、取值范围、互斥参数放这里，`from_slice` 只做结构。每条约束都要有测试，厂商策略不进本库

## 接入能力表

- 在 README 能力表加一行，写清模块、端点、报文类型、是否流式
- Cargo feature 只在协议可以被调用方裁掉时才加；单个协议、没有裁剪需求时不加空 feature

## 补测试组

- round-trip：解码 → 编码 → 再解码，结构相等
- 逐字节喂流：同一份流式转录按 1 字节切片喂入，事件序列与整体喂入一致；无流式的协议跳过，并在测试文件里写明跳过原因
- 拒绝用例：非法 JSON、缺必填字段、非 UTF-8 字节各自落到预期错误；已知字段的未知取值必须能解码并原样回写
- 校验：每条规范约束都有边界测试；`from_slice` 接受形状，`validate()` 拒绝违规值

## 复查共享层准入

- 新协议需要的能力，是否已有第二个协议也在用？有才抽到 `sse` / `frame` / `body` / `error`
- 只有一个消费方时留在协议目录内，不进共享层

## 收尾检查

- `cargo test --all-features` 通过，其中 `tests/module_isolation.rs` 与 `tests/fixture_origin.rs` 会自动把新协议纳入检查
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
