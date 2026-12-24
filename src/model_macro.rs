macro_rules! protocol_model {
    (
        $(#[$type_meta:meta])*
        $visibility:vis struct $name:ident {
            $($fields:tt)*
        }
        validate = $validate:path;
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$(#[$type_meta])*] $visibility $name [$validate] [$crate::model_macro::no_field_constraint]) [] []
            $($fields)*
        }
    };
    (
        $(#[$type_meta:meta])*
        $visibility:vis struct $name:ident {
            $($fields:tt)*
        }
        validate = !;
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$(#[$type_meta])*] $visibility $name [!] [$crate::model_macro::no_field_constraint]) [] []
            $($fields)*
        }
    };
    (
        $(#[$type_meta:meta])*
        $visibility:vis struct $name:ident {
            $($fields:tt)*
        }
        checks = $checks:path;
        validate = $validate:path;
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$(#[$type_meta])*] $visibility $name [$validate] [$checks]) [] []
            $($fields)*
        }
    };
}

macro_rules! protocol_model_with_constraints {
    (
        $(#[$type_meta:meta])*
        $visibility:vis struct $name:ident {
            $($fields:tt)*
        }
        constraints {
            $($field:ident => $check:path),* $(,)?
        }
        validate = $validate:path;
    ) => {
        $crate::model_macro::protocol_model! {
            $(#[$type_meta])*
            $visibility struct $name {
                $($fields)*
            }
            checks = $name::__wireproto_field_constraint;
            validate = $validate;
        }

        impl $name {
            fn __wireproto_field_constraint(
                name: &str,
                decoded: &$crate::observe::model::Decoded,
            ) -> Option<$crate::error::Result<()>> {
                let _assert_fields = |value: &$name| {
                    $(
                        let _ = &value.$field;
                    )*
                };
                match name {
                    $(
                        stringify!($field) => Some($check(decoded)),
                    )*
                    _ => None,
                }
            }
        }
    };
}

macro_rules! __protocol_model_parse {
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [!] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
    ) => {
        $($type_meta)*
        $visibility struct $name {
            $($field_tokens)*
        }

        impl $crate::observe::model::Model for $name {
            fn fields() -> &'static [$crate::observe::model::FieldSpec] {
                static FIELDS: std::sync::OnceLock<Vec<$crate::observe::model::FieldSpec>> =
                    std::sync::OnceLock::new();
                FIELDS
                    .get_or_init(|| vec![$($spec_tokens)*])
                    .as_slice()
            }

            fn has_constraints() -> bool {
                false
            }

            fn validate_constraints(&self) -> $crate::error::Result<()> {
                Ok(())
            }

            fn check_field(
                name: &str,
                decoded: &$crate::observe::model::Decoded,
            ) -> Option<$crate::error::Result<()>> {
                $checks(name, decoded)
            }
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [!] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        optional $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [!] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(
                    rename = $wire,
                    default,
                    skip_serializing_if = "Option::is_none"
                    $(, alias = $alias)*
                )]
                #[doc = "Model field."]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [$($alias),*],
                    $field_type,
                    optional,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [!] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        required $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [!] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(rename = $wire $(, alias = $alias)*)]
                #[doc = "Model field."]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [$($alias),*],
                    $field_type,
                    required,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [!] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        extension $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [!] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(flatten)]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [],
                    $field_type,
                    extension,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [$validate:path] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        optional $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [$validate] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(
                    rename = $wire,
                    default,
                    skip_serializing_if = "Option::is_none"
                    $(, alias = $alias)*
                )]
                #[doc = "Model field."]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [$($alias),*],
                    $field_type,
                    optional,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [$validate:path] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        required $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [$validate] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(rename = $wire $(, alias = $alias)*)]
                #[doc = "Model field."]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [$($alias),*],
                    $field_type,
                    required,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [$validate:path] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
        extension $wire:literal [$($alias:literal),*] {
            $(#[$field_meta:meta])*
            $field_visibility:vis $field:ident: $field_type:ty,
        }
        $($rest:tt)*
    ) => {
        $crate::model_macro::__protocol_model_parse! {
            @parse ([$($type_meta)*] $visibility $name [$validate] [$checks])
            [
                $($field_tokens)*
                $(#[$field_meta])*
                #[serde(flatten)]
                #[doc = "Model field."]
                $field_visibility $field: $field_type,
            ]
            [
                $($spec_tokens)*
                $crate::model_macro::__protocol_model_field_spec! {
                    stringify!($field),
                    $wire,
                    [],
                    $field_type,
                    extension,
                },
            ]
            $($rest)*
        }
    };
    (
        @parse ([$($type_meta:tt)*] $visibility:vis $name:ident [$validate:path] [$checks:path])
        [$($field_tokens:tt)*]
        [$($spec_tokens:tt)*]
    ) => {
        $($type_meta)*
        $visibility struct $name {
            $($field_tokens)*
        }

        impl $crate::observe::model::Model for $name {
            fn fields() -> &'static [$crate::observe::model::FieldSpec] {
                static FIELDS: std::sync::OnceLock<Vec<$crate::observe::model::FieldSpec>> =
                    std::sync::OnceLock::new();
                FIELDS
                    .get_or_init(|| vec![$($spec_tokens)*])
                    .as_slice()
            }

            fn has_constraints() -> bool {
                true
            }

            fn validate_constraints(&self) -> $crate::error::Result<()> {
                $validate(self)
            }

            fn check_field(
                name: &str,
                decoded: &$crate::observe::model::Decoded,
            ) -> Option<$crate::error::Result<()>> {
                $checks(name, decoded)
            }
        }
    };
}

macro_rules! __protocol_model_field_spec {
    (
        $name:expr,
        $wire:literal,
        [$($alias:literal),*],
        $field_type:ty,
        optional,
    ) => {
        $crate::observe::model::FieldSpec::new(
            $name,
            &[$wire $(, $alias)*],
            $crate::observe::model::Presence::Optional,
                stringify!($field_type),
            $crate::observe::model::decode_field::<$field_type>,
        )
    };
    (
        $name:expr,
        $wire:literal,
        [$($alias:literal),*],
        $field_type:ty,
        required,
    ) => {
        $crate::observe::model::FieldSpec::new(
            $name,
            &[$wire $(, $alias)*],
            $crate::observe::model::Presence::Required,
                stringify!($field_type),
            $crate::observe::model::decode_field::<$field_type>,
        )
    };
    (
        $name:expr,
        $wire:literal,
        [$($alias:literal),*],
        $field_type:ty,
        extension,
    ) => {
        $crate::observe::model::FieldSpec::extension($name)
    };
}

pub(crate) use {
    __protocol_model_field_spec, __protocol_model_parse, protocol_model,
    protocol_model_with_constraints,
};

pub(crate) fn no_field_constraint(
    _name: &str,
    _decoded: &crate::observe::model::Decoded,
) -> Option<crate::Result<()>> {
    None
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_json::{Map, Value};

    use crate::observe::model::{Model, Presence};
    use crate::observe::{Actual, Captured, Category, Expected, FieldState, Limits, observe};

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    enum TaggedChoice {
        Text { value: String },
        Image { url: String },
    }

    crate::model_macro::protocol_model! {
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        struct Example {
            required "renamed" ["old"] {
                pub renamed: String,
            }
            optional "optional_value" [] {
                pub optional_value: Option<u32>,
            }
            optional "choice" [] {
                pub choice: Option<TaggedChoice>,
            }
            extension "extra" [] {
                pub extra: Map<String, Value>,
            }
        }
        validate = validate_example;
    }

    fn validate_example(_value: &Example) -> crate::Result<()> {
        Ok(())
    }

    #[test]
    fn declaration_supplies_wire_names_presence_and_extension_routing() {
        let fields = Example::fields();
        assert_eq!(fields[0].name, "renamed");
        assert_eq!(fields[0].aliases, ["renamed", "old"]);
        assert_eq!(fields[0].presence, Presence::Required);
        let captured = Captured::borrowed(br#"{"old":"value","unknown":7}"#);
        let observed = observe::<Example>(&captured, Limits::default());

        assert_eq!(
            observed.field("renamed").expect("field").state(),
            FieldState::Decoded
        );
        assert_eq!(
            observed.field("renamed").expect("field").value::<String>(),
            Some(&"value".to_owned())
        );
        assert_eq!(
            observed.field("optional_value").expect("field").state(),
            FieldState::MissingOptional
        );
        assert!(observed.report().findings().iter().any(|finding| {
            finding.category == Category::Unmodeled
                && finding.expected == Expected::Extension(Some("extra".to_owned()))
                && finding.actual == Actual::Number
        }));
    }

    #[test]
    fn canonical_name_and_alias_together_are_ambiguous_for_observation() {
        let captured = Captured::borrowed(br#"{"renamed":"one","old":"two"}"#);
        let observed = observe::<Example>(&captured, Limits::default());

        assert_eq!(
            observed.field("renamed").expect("field").state(),
            FieldState::Ambiguous
        );
        assert!(serde_json::from_slice::<Example>(br#"{"renamed":"one","old":"two"}"#).is_err());
    }

    #[test]
    fn absent_optional_fields_do_not_create_wire_values() {
        let captured = Captured::borrowed(br#"{"renamed":"value"}"#);
        let observed = observe::<Example>(&captured, Limits::default());
        let strict =
            serde_json::from_slice::<Example>(br#"{"renamed":"value"}"#).expect("optional field");

        assert_eq!(
            observed.field("optional_value").expect("field").state(),
            FieldState::MissingOptional
        );
        assert_eq!(strict.optional_value, None);
    }

    #[test]
    fn tagged_enum_fields_use_serdes_tag_and_variant_rules() {
        let valid =
            Captured::borrowed(br#"{"renamed":"value","choice":{"kind":"image","url":"u"}}"#);
        let observed = observe::<Example>(&valid, Limits::default());
        assert_eq!(
            observed.field("choice").expect("field").state(),
            FieldState::Decoded
        );

        let wrong_variant =
            Captured::borrowed(br#"{"renamed":"value","choice":{"kind":"image","value":"wrong"}}"#);
        let observed = observe::<Example>(&wrong_variant, Limits::default());
        assert_eq!(
            observed.field("choice").expect("field").state(),
            FieldState::TypeMismatch
        );
        assert!(
            serde_json::from_slice::<Example>(
                br#"{"renamed":"value","choice":{"kind":"image","value":"wrong"}}"#
            )
            .is_err()
        );
    }
}
