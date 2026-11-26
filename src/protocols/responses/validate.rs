//! `/responses` 请求的规范约束。

use crate::error::{Error, Result};

use super::{Input, Request};

/// 检查规范约束。`from_slice` 不做这些检查。
///
/// 覆盖模型不能为空、输入不能为空；其余范围与组合约束留到出现真实需求再加。
pub fn validate(request: &Request) -> Result<()> {
    if request.model.trim().is_empty() {
        return Err(Error::Validation {
            field: "model",
            message: "must not be empty",
        });
    }

    let empty = match &request.input {
        Input::Text(text) => text.trim().is_empty(),
        Input::Items(items) => items.is_empty(),
    };
    if empty {
        return Err(Error::Validation {
            field: "input",
            message: "must not be empty",
        });
    }

    Ok(())
}
