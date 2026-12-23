//! OpenAI-style error response body.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Error, Result};

crate::model_macro::protocol_model! {
    /// Error response body.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct ErrorBody {
        required "error" [] {
            /// Error detail.
            pub error: ErrorDetail,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

crate::model_macro::protocol_model! {
    /// Error detail. All four fields are optional because error bodies come from many
    /// upstreams and gateways; a partial body still decodes.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    pub struct ErrorDetail {
        optional "message" [] {
            /// Human-readable error description.
            pub message: Option<String>,
        }
        optional "type" [] {
            /// Error category.
            pub kind: Option<String>,
        }
        optional "param" [] {
            /// Related parameter name.
            pub param: Option<String>,
        }
        optional "code" [] {
            /// Machine-readable error code.
            pub code: Option<String>,
        }
        extension "extra" [] {
            /// Fields without a model, preserved as-is.
            pub extra: Map<String, Value>,
        }
    }
    validate = !;
}

impl ErrorBody {
    /// Decodes from bytes.
    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        serde_json::from_slice(bytes).map_err(Error::Json)
    }

    /// Encodes to bytes.
    pub fn to_vec(&self) -> Result<Vec<u8>> {
        serde_json::to_vec(self).map_err(Error::Json)
    }
}
