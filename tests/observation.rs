use wireproto::observe::{
    Actual, Captured, Category, Completeness, ConstraintStatus, FieldState, LimitKind, Limits,
};
use wireproto::protocols::responses::observation;
use wireproto::protocols::responses::{Request, validate};

#[test]
fn strict_encoding_remains_the_serde_encoding() {
    let bytes = br#"{
        "model": "gpt-test",
        "temperature": 1.00,
        "metadata": {"trace": "original"},
        "vendor_field": {"kept": true}
    }"#;

    let request = Request::from_slice(bytes).expect("the existing model accepts the request");
    let encoded = request.to_vec().expect("the existing model encodes");

    assert_eq!(
        encoded,
        br#"{"model":"gpt-test","temperature":1.0,"metadata":{"trace":"original"},"vendor_field":{"kept":true}}"#
    );
}

#[test]
fn response_observation_is_public_and_keeps_a_partial_snapshot_readable() {
    let bytes = br#"{
        "id":"resp","object":"response","model":"gpt",
        "metadata":["upstream"]
    }"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::response(&captured, Limits::default());

    assert_eq!(
        observed.field("id").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("created_at").expect("field").state(),
        FieldState::MissingRequired
    );
    assert_eq!(
        observed.field("metadata").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert!(wireproto::protocols::responses::Response::from_slice(bytes).is_err());
}

#[test]
fn event_body_observation_is_public_and_can_observe_a_retained_snapshot() {
    let bytes = br#"{
        "type":"response.created",
        "response":{"id":"resp","metadata":["upstream"]}
    }"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::event(&captured, Limits::default());
    let snapshot = observed.field("response").expect("field");

    assert_eq!(
        observed.field("kind").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(snapshot.state(), FieldState::TypeMismatch);
    let range = snapshot.range().expect("range");
    let retained = &bytes[range.start..range.end];
    let captured = Captured::borrowed(retained);
    let observed = observation::response(&captured, Limits::default());

    assert_eq!(
        observed.field("id").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::MissingRequired
    );
}

#[test]
fn images_response_without_created_exposes_independent_fields() {
    let bytes = br#"{"data":[{"b64_json":"AA=="}],"quality":"high"}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::openai_images::observation::response(&captured, Limits::default());

    assert_eq!(
        observed.field("created").expect("field").state(),
        FieldState::MissingRequired
    );
    assert_eq!(
        observed.field("quality").expect("field").state(),
        FieldState::Decoded
    );
    assert!(wireproto::protocols::openai_images::GenerationResponse::from_slice(bytes).is_err());
}

#[test]
fn images_request_observation_keeps_the_strict_validation_separate() {
    let bytes = br#"{"model":"gpt-image","prompt":"","n":4}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::openai_images::observation::request(&captured, Limits::default());
    let request = wireproto::protocols::openai_images::GenerationRequest::from_slice(bytes)
        .expect("structure is valid");

    assert_eq!(
        observed.field("prompt").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.report().constraint_status(),
        ConstraintStatus::CompleteModelRequired
    );
    assert!(wireproto::protocols::openai_images::validate(&request).is_err());
}

#[test]
fn chat_response_observation_reads_fields_before_choice_conversion() {
    let bytes = br#"{
        "id":"chatcmpl","object":"chat.completion","created":1,"model":"gpt",
        "choices":[{"index":"wrong"}]
    }"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::chat_completions::observation::response(&captured, Limits::default());

    assert_eq!(
        observed.field("id").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("choices").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert!(wireproto::protocols::chat_completions::Response::from_slice(bytes).is_err());
}

#[test]
fn chat_request_observation_keeps_message_conversion_failure_local() {
    let bytes = br#"{"model":"gpt","messages":"wrong","temperature":0.5}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::chat_completions::observation::request(&captured, Limits::default());

    assert_eq!(
        observed.field("model").unwrap().state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("messages").unwrap().state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed.field("temperature").unwrap().state(),
        FieldState::Decoded
    );
    assert!(wireproto::protocols::chat_completions::Request::from_slice(bytes).is_err());
}

#[test]
fn chat_chunk_observation_keeps_bad_choices_local() {
    let bytes = br#"{
        "id":"chatcmpl","object":"chat.completion.chunk","created":1,"model":"gpt",
        "choices":[{"index":"wrong"}]
    }"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::chat_completions::observation::chunk(&captured, Limits::default());

    assert_eq!(
        observed.field("model").unwrap().state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.field("choices").unwrap().state(),
        FieldState::TypeMismatch
    );
    assert!(wireproto::protocols::chat_completions::Chunk::from_slice(bytes).is_err());
}

#[test]
fn images_event_observation_keeps_a_bad_time_field_local() {
    let bytes = br#"{"type":"image_generation.completed","created_at":"bad","quality":"high"}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::openai_images::observation::event(&captured, Limits::default());

    assert_eq!(observed.field("kind").unwrap().state(), FieldState::Decoded);
    assert_eq!(
        observed.field("created_at").unwrap().state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed.field("quality").unwrap().state(),
        FieldState::Decoded
    );
}

#[test]
fn unknown_event_kinds_are_preserved_and_reported_as_unmodeled() {
    let bytes = br#"{"type":"response.vendor_note","sequence_number":7}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::responses::observation::event(&captured, Limits::default());

    assert_eq!(
        observed.field("kind").unwrap().value::<String>(),
        Some(&"response.vendor_note".to_owned())
    );
    assert_eq!(
        observed
            .field("sequence_number")
            .unwrap()
            .value::<Option<u64>>(),
        Some(&Some(7))
    );
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Unmodeled
            && finding.expected
                == wireproto::observe::Expected::Extension(Some("recognized event kind".to_owned()))
    }));
}

#[test]
fn renamed_fields_match_wire_names_only() {
    let only_rust_name = Captured::borrowed(br#"{"kind":"response.created"}"#);
    let observed =
        wireproto::protocols::responses::observation::event(&only_rust_name, Limits::default());
    assert_eq!(
        observed.field("kind").unwrap().state(),
        FieldState::MissingRequired
    );
    assert!(
        wireproto::protocols::responses::StreamEvent::from_slice(
            b"{\"kind\":\"response.created\"}"
        )
        .is_err()
    );

    let both_bytes = br#"{"kind":"ignored-extension","type":"response.created"}"#;
    let both = Captured::borrowed(both_bytes);
    let observed = wireproto::protocols::responses::observation::event(&both, Limits::default());
    assert_eq!(observed.field("kind").unwrap().state(), FieldState::Decoded);
    assert_eq!(
        observed.field("kind").unwrap().value::<String>(),
        Some(&"response.created".to_owned())
    );
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Unmodeled
            && finding
                .position
                .as_ref()
                .and_then(|position| position.path.first())
                == Some(&wireproto::observe::Path::Member {
                    name: "kind".to_owned(),
                    occurrence: 0,
                })
    }));
    let strict = wireproto::protocols::responses::StreamEvent::from_slice(both_bytes)
        .expect("kind is retained as an extension");
    assert_eq!(strict.kind, "response.created");
}

#[test]
fn an_extension_field_name_does_not_enter_known_member_matching() {
    let bytes = br#"{"model":"m","extra":"kept"}"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());

    assert_eq!(
        observed.field("extra").unwrap().state(),
        FieldState::Extension
    );
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Unmodeled
            && finding.expected == wireproto::observe::Expected::Extension(Some("extra".to_owned()))
    }));
    assert!(Request::from_slice(bytes).is_ok());
}

#[test]
fn a_byte_limit_does_not_masquerade_as_no_constraints() {
    let bytes = br#"{"model":"m"}"#;
    let direct = observation::request(
        &Captured::borrowed(bytes),
        Limits {
            max_bytes: 4,
            ..Limits::default()
        },
    );
    assert_eq!(
        direct.report().constraint_status(),
        ConstraintStatus::IncompleteObservation
    );

    let chunked = observation::request_chunks(
        [bytes.as_slice()],
        Limits {
            max_bytes: 4,
            ..Limits::default()
        },
    );
    assert_eq!(
        chunked.report().constraint_status(),
        ConstraintStatus::IncompleteObservation
    );
}

#[test]
fn error_body_observation_can_read_a_partial_error_detail() {
    let bytes = br#"{"error":{"code":7,"message":"kept"},"extra_field":true}"#;
    let captured = Captured::borrowed(bytes);
    let observed =
        wireproto::protocols::responses::observation::error(&captured, Limits::default());
    let error = observed.field("error").unwrap();

    assert_eq!(error.state(), FieldState::TypeMismatch);
    let range = error.range().unwrap();
    let captured = Captured::borrowed(&bytes[range.start..range.end]);
    let detail =
        wireproto::protocols::responses::observation::error_detail(&captured, Limits::default());

    assert_eq!(
        detail.field("message").unwrap().state(),
        FieldState::Decoded
    );
    assert_eq!(
        detail.field("code").unwrap().state(),
        FieldState::TypeMismatch
    );
    assert!(wireproto::protocols::responses::ErrorBody::from_slice(bytes).is_err());
}

#[test]
fn strict_acceptance_and_encoding_match_the_frozen_cases() {
    let cases: &[(&[u8], Option<&[u8]>)] = &[
        (b"{}", Some(b"{}")),
        (
            br#"{"unknown":{"nested":true},"model":"m"}"#,
            Some(br#"{"model":"m","unknown":{"nested":true}}"#),
        ),
        (br#"{"metadata":["array"]}"#, None),
        (br#"{"temperature":"hot"}"#, None),
        (
            br#"{"stream":true,"stream_options":{}}"#,
            Some(br#"{"stream":true,"stream_options":{}}"#),
        ),
        (br#"{"model":"one","model":"two"}"#, None),
    ];

    for (source, expected) in cases {
        let decoded = Request::from_slice(source);
        match expected {
            Some(expected) => {
                let request = decoded.expect("strict model accepts");
                assert_eq!(&request.to_vec().expect("strict encode"), expected);
            }
            None => assert!(decoded.is_err(), "strict model rejects {source:?}"),
        }
    }
}

#[test]
fn custom_field_deserializers_are_used_without_a_parent_object() {
    let invalid =
        Captured::borrowed(br#"{"model":"m","tool_choice":{"type":"function","name":""}}"#);
    let observed = observation::request(&invalid, Limits::default());
    assert_eq!(
        observed.field("tool_choice").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Decoded
    );

    let valid = Captured::borrowed(br#"{"tool_choice":"auto"}"#);
    let observed = observation::request(&valid, Limits::default());
    assert_eq!(
        observed.field("tool_choice").expect("field").state(),
        FieldState::Decoded
    );
}

#[test]
fn observation_reads_independent_fields_and_retains_the_source() {
    let bytes =
        br#"{"model":"gpt-test","metadata":["not","an","object"],"temperature":1.00,"unknown":7}"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());

    assert!(Request::from_slice(bytes).is_err());
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed
            .field("model")
            .expect("field")
            .value::<Option<String>>(),
        Some(&Some("gpt-test".to_owned()))
    );
    assert_eq!(
        observed.field("metadata").expect("field").state(),
        FieldState::TypeMismatch
    );
    assert_eq!(
        observed.field("temperature").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed
            .field("temperature")
            .expect("field")
            .value::<Option<f64>>(),
        Some(&Some(1.0))
    );
    assert_eq!(
        observed.excerpt(
            observed
                .field("temperature")
                .expect("field")
                .range()
                .expect("range"),
            4
        ),
        Some(&b"1.00"[..])
    );
    assert_eq!(
        observed.report().constraint_status(),
        ConstraintStatus::CompleteModelRequired
    );
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Shape
            && finding.expected
                == wireproto::observe::Expected::Type("Option<BTreeMap<String, String>>".to_owned())
            && finding.actual == Actual::Array
    }));
}

#[test]
fn duplicate_known_members_are_not_arbitrarily_selected() {
    let bytes = br#"{"model":"first","model":"second"}"#;
    let captured = Captured::owned(bytes.as_slice().to_vec());
    let observed = observation::request(&captured, Limits::default());

    let model = observed.field("model").expect("field");
    assert_eq!(model.state(), FieldState::Ambiguous);
    assert_eq!(model.value::<Option<String>>(), None);
    assert!(
        observed
            .report()
            .findings()
            .iter()
            .any(|finding| finding.actual == Actual::Ambiguous)
    );
}

#[test]
fn decoded_string_fields_keep_the_original_escape_bytes() {
    let bytes = br#"{"model":"\u0067pt"}"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());
    let model = observed.field("model").expect("field");

    assert_eq!(
        model.value::<Option<String>>(),
        Some(&Some("gpt".to_owned()))
    );
    assert_eq!(
        observed.excerpt(model.range().expect("range"), 64),
        Some(&br#""\u0067pt""#[..])
    );
    assert_eq!(model.range().expect("range").start, 9);
}

#[test]
fn malformed_and_complete_payloads_keep_syntax_and_shape_separate() {
    let malformed = Captured::borrowed(br#"{"model": "unfinished"#);
    let observed = observation::request(&malformed, Limits::default());
    assert!(
        observed
            .report()
            .findings()
            .iter()
            .any(|finding| finding.category == Category::Syntax)
    );
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Unavailable
    );

    let wrong_root = Captured::borrowed(b"[]");
    let observed = observation::request(&wrong_root, Limits::default());
    assert!(
        observed.report().findings().iter().any(|finding| {
            finding.category == Category::Shape && finding.actual == Actual::Array
        })
    );
}

#[test]
fn observation_does_not_run_or_replace_strict_constraints() {
    let bytes = br#"{"model":"","temperature":3.0}"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());
    let request = Request::from_slice(bytes).expect("constraints are separate from decoding");

    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Decoded
    );
    assert_eq!(
        observed.report().constraint_status(),
        ConstraintStatus::CompleteModelRequired
    );
    assert!(validate(&request).is_err());
}

#[test]
fn available_field_constraints_use_the_strict_validation_implementation() {
    let bytes = br#"{"model":"m","temperature":3.0}"#;
    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());

    assert_eq!(
        observed.field("temperature").expect("field").state(),
        FieldState::Decoded
    );
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Constraint
            && finding.expected
                == wireproto::observe::Expected::Constraint(
                    "temperature: must be between 0 and 2".to_owned(),
                )
            && finding.actual == Actual::ViolatesConstraint
    }));
    let request = Request::from_slice(bytes).expect("constraints follow structure");
    assert!(validate(&request).is_err());
}

#[test]
fn chat_and_images_local_constraints_follow_their_strict_validators() {
    let chat = br#"{"model":"m","messages":[{"role":"user","content":"hi"}],"n":0}"#;
    let captured = Captured::borrowed(chat);
    let observed =
        wireproto::protocols::chat_completions::observation::request(&captured, Limits::default());
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Constraint
            && finding.expected
                == wireproto::observe::Expected::Constraint(
                    "n: must be between 1 and 128".to_owned(),
                )
            && finding.actual == Actual::ViolatesConstraint
    }));
    let chat = wireproto::protocols::chat_completions::Request::from_slice(chat).unwrap();
    assert!(wireproto::protocols::chat_completions::validate(&chat).is_err());

    let images = br#"{"model":"m","prompt":"draw","n":11}"#;
    let captured = Captured::borrowed(images);
    let observed =
        wireproto::protocols::openai_images::observation::request(&captured, Limits::default());
    assert!(observed.report().findings().iter().any(|finding| {
        finding.category == Category::Constraint
            && finding.expected
                == wireproto::observe::Expected::Constraint(
                    "n: must be between 1 and 10".to_owned(),
                )
            && finding.actual == Actual::ViolatesConstraint
    }));
    let images =
        wireproto::protocols::openai_images::GenerationRequest::from_slice(images).unwrap();
    assert!(wireproto::protocols::openai_images::validate(&images).is_err());
}

#[test]
fn missing_or_ambiguous_inputs_do_not_report_a_constraint_result() {
    for bytes in [&b"{}"[..], br#"{"temperature":3.0,"temperature":3.0}"#] {
        let captured = Captured::borrowed(bytes);
        let observed = observation::request(&captured, Limits::default());
        assert!(
            !observed
                .report()
                .findings()
                .iter()
                .any(|finding| finding.category == Category::Constraint)
        );
    }
}

#[test]
fn absent_explicit_and_application_filled_values_have_distinct_evidence() {
    let absent_bytes = br#"{"model":"m"}"#;
    let captured = Captured::borrowed(absent_bytes);
    let absent = observation::request(&captured, Limits::default());
    assert_eq!(
        absent.field("stream").expect("field").state(),
        FieldState::MissingOptional
    );

    let explicit_bytes = br#"{"stream":false}"#;
    let captured = Captured::borrowed(explicit_bytes);
    let explicit = observation::request(&captured, Limits::default());
    let stream = explicit.field("stream").expect("field");
    assert_eq!(stream.state(), FieldState::Decoded);
    assert_eq!(stream.value::<Option<bool>>(), Some(&Some(false)));
    assert_eq!(
        explicit.excerpt(stream.range().expect("range"), 5),
        Some(&b"false"[..])
    );

    let mut filled = Request::from_slice(absent_bytes).expect("strict default");
    assert_eq!(filled.stream, None);
    filled.stream = Some(false);
    let filled_bytes = filled.to_vec().expect("strict encoding");
    let captured = Captured::owned(filled_bytes);
    let filled = observation::request(&captured, Limits::default());
    assert_eq!(
        filled.field("stream").expect("field").state(),
        FieldState::Decoded
    );
}

#[test]
fn limits_are_reported_without_changing_bytes_or_the_next_observation() {
    let bytes = br#"{"a":1,"b":2,"c":3}"#;
    let captured = Captured::borrowed(bytes);
    let limited = observation::request(
        &captured,
        Limits {
            max_findings: 1,
            ..Limits::default()
        },
    );

    assert_eq!(limited.report().findings().len(), 1);
    assert!(limited.report().omitted_findings() >= 2);
    assert_eq!(
        limited.report().completeness(),
        Completeness::Limited(LimitKind::Diagnostics)
    );
    assert_eq!(captured.as_bytes(), bytes);

    let too_large = observation::request(
        &captured,
        Limits {
            max_bytes: 4,
            ..Limits::default()
        },
    );
    assert_eq!(
        too_large.report().completeness(),
        Completeness::Limited(LimitKind::Bytes)
    );

    let too_complex = observation::request(
        &captured,
        Limits {
            max_nodes: 2,
            ..Limits::default()
        },
    );
    assert_eq!(
        too_complex.report().completeness(),
        Completeness::Limited(LimitKind::Structures)
    );

    let complete = observation::request(&captured, Limits::default());
    assert_eq!(complete.report().completeness(), Completeness::Complete);
}

#[test]
fn every_chunk_split_produces_the_same_observation() {
    let bytes = br#"{"model":"chunked","metadata":["kept for diagnostics"]}"#;
    let whole = observation::request(&Captured::borrowed(bytes), Limits::default());
    let whole_model = whole
        .field("model")
        .expect("field")
        .value::<Option<String>>()
        .cloned();

    for split in 0..=bytes.len() {
        let observed = observation::request_chunks(
            [bytes[..split].to_vec(), bytes[split..].to_vec()],
            Limits::default(),
        );
        assert_eq!(
            observed
                .field("model")
                .expect("field")
                .value::<Option<String>>()
                .cloned(),
            whole_model
        );
        assert_eq!(
            observed.field("metadata").expect("field").state(),
            FieldState::TypeMismatch
        );
        assert_eq!(observed.report().omitted_findings(), 0);
    }
}

#[test]
fn chunk_observation_stops_copying_at_its_byte_limit() {
    let observed = observation::request_chunks(
        [b"{\"model\":\"long\"}".as_slice(), b"ignored".as_slice()],
        Limits {
            max_bytes: 10,
            ..Limits::default()
        },
    );

    assert_eq!(
        observed.report().completeness(),
        Completeness::Limited(LimitKind::Bytes)
    );
    assert_eq!(
        observed.excerpt(wireproto::observe::Range { start: 0, end: 10 }, 100),
        Some(&b"{\"model\":\""[..])
    );
}

#[test]
fn deeply_nested_input_hits_depth_before_recursion_is_unbounded() {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(br#"{"model":"#);
    bytes.extend(std::iter::repeat_n(b'[', 1_000));
    bytes.extend(std::iter::repeat_n(b']', 1_000));
    bytes.push(b'}');
    let captured = Captured::owned(bytes);
    let observed = observation::request(
        &captured,
        Limits {
            max_depth: 16,
            ..Limits::default()
        },
    );

    assert_eq!(
        observed.report().completeness(),
        Completeness::Limited(LimitKind::Depth)
    );
}
