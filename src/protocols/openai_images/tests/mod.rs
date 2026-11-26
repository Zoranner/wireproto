//! `openai_images` 的 fixture 驱动测试。
//!
//! `fixtures/*.synthetic.json` 全部是**按官方文档构造的样例**，不是真实抓包。
//! 官方字段来源见 `crate::openai_images` 的模块文档。拿到真实报文后逐个替换，
//! 并去掉文件名里的 `.synthetic` 后缀。

mod error_body;
mod request;
mod response;
mod stream;
