//! `/images/generations` 请求的规范约束。

use crate::error::{Error, Result};

use super::GenerationRequest;

/// 检查规范约束。`from_slice` 不做这些检查，网关可以先收下再判断。
///
/// M0 只有一条：`prompt` 去掉首尾空白后不能为空。长度上限、`n` 的取值范围、
/// 模型与参数组合等到出现真实需求再加。
pub fn validate(request: &GenerationRequest) -> Result<()> {
    if request.prompt.trim().is_empty() {
        return Err(Error::Validation {
            field: "prompt",
            message: "must not be empty",
        });
    }

    Ok(())
}
