//! `/chat/completions` 请求的规范约束。

use crate::error::{Error, Result};

use super::Request;

/// 检查规范约束。`from_slice` 不做这些检查，网关可以先收下再判断。
///
/// 覆盖 `model` 与 `messages` 不能为空；温度、惩罚系数范围、`n` 的取值、
/// 工具与 `tool_choice` 的组合等留到出现真实需求再加。
pub fn validate(request: &Request) -> Result<()> {
    if request.model.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }

    if request.messages.is_empty() {
        return Err(Error::Validation {
            field: "messages",
            message: "must not be empty",
        });
    }

    Ok(())
}
