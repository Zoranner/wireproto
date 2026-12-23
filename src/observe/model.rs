use std::any::{Any, TypeId};

use serde::de::DeserializeOwned;

use crate::error::Result;

/// A generated operation that decodes one complete field value.
pub type FieldDecoder = fn(&[u8]) -> std::result::Result<Decoded, serde_json::Error>;

/// How a modeled field participates in the wire object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// The member must be present for strict decoding.
    Required,
    /// The member may be absent.
    Optional,
    /// The member receives fields not named by the model.
    Extension,
}

/// A field operation generated from a protocol model declaration.
#[derive(Clone, Copy)]
pub struct FieldSpec {
    /// Canonical public field name.
    pub name: &'static str,
    /// Additional wire names accepted by strict Serde decoding.
    pub aliases: &'static [&'static str],
    /// Requiredness on the wire.
    pub presence: Presence,
    /// Rust type used by strict decoding.
    pub type_name: &'static str,
    /// Strict field decoder. Extension maps have no isolated decoder.
    decoder: Option<FieldDecoder>,
}

impl std::fmt::Debug for FieldSpec {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FieldSpec")
            .field("name", &self.name)
            .field("presence", &self.presence)
            .field("type_name", &self.type_name)
            .finish()
    }
}

impl FieldSpec {
    /// Builds a generated field operation.
    pub fn new(
        name: &'static str,
        aliases: &'static [&'static str],
        presence: Presence,
        type_name: &'static str,
        decoder: FieldDecoder,
    ) -> Self {
        Self {
            name,
            aliases,
            presence,
            type_name,
            decoder: Some(decoder),
        }
    }

    /// Builds an extension map operation. Extension members remain in captured JSON.
    pub fn extension(name: &'static str) -> Self {
        Self {
            name,
            aliases: &[],
            presence: Presence::Extension,
            type_name: "",
            decoder: None,
        }
    }

    pub(crate) fn decode(
        &self,
        bytes: &[u8],
    ) -> Option<std::result::Result<Decoded, serde_json::Error>> {
        self.decoder.map(|decoder| decoder(bytes))
    }
}

/// A value decoded through the same Rust `Deserialize` implementation as a field.
pub struct Decoded {
    type_id: TypeId,
    value: Box<dyn Any>,
}

impl Decoded {
    fn new<T: 'static>(value: T) -> Self {
        Self {
            type_id: TypeId::of::<T>(),
            value: Box::new(value),
        }
    }

    pub(crate) fn downcast_ref<T: 'static>(&self) -> Option<&T> {
        if self.type_id == TypeId::of::<T>() {
            self.value.downcast_ref()
        } else {
            None
        }
    }
}

/// Decodes one exact JSON value through a Rust type's Serde implementation.
pub fn decode_field<T: DeserializeOwned + 'static>(
    bytes: &[u8],
) -> std::result::Result<Decoded, serde_json::Error> {
    serde_json::from_slice::<T>(bytes).map(Decoded::new)
}

/// Information generated from a strict protocol model declaration.
pub trait Model: Sized {
    /// Fields in declaration order.
    fn fields() -> &'static [FieldSpec];

    /// Whether the protocol declares whole-object constraints.
    fn has_constraints() -> bool;

    /// Runs the strict model's protocol constraints.
    fn validate_constraints(&self) -> Result<()>;

    /// Runs a constraint whose declared inputs are available as one decoded field.
    fn check_field(_name: &str, _decoded: &Decoded) -> Option<Result<()>> {
        None
    }
}
