use json_event_parser::{JsonEvent, SliceJsonParser};
use spanned_json_parser::{Number, Value};
use wireproto::observe::{Captured, Category, FieldState, Limits};
use wireproto::protocols::responses::observation;

fn event_parser(bytes: &[u8]) -> (Vec<String>, Vec<String>) {
    let mut keys = Vec::new();
    let mut numbers = Vec::new();
    for event in SliceJsonParser::new(bytes) {
        match event.expect("comparison corpus is valid JSON") {
            JsonEvent::ObjectKey(key) => keys.push(key.into_owned()),
            JsonEvent::Number(number) => numbers.push(number.into_owned()),
            _ => {}
        }
    }
    (keys, numbers)
}

#[test]
fn duplicate_member_results_are_recorded_for_all_candidates() {
    let bytes = br#"{"model":"first","model":"second"}"#;

    let value: serde_json::Value = serde_json::from_slice(bytes).expect("value parses");
    assert_eq!(value.as_object().expect("object").len(), 1);

    let spanned = spanned_json_parser::parse(std::str::from_utf8(bytes).unwrap())
        .expect("spanned value parses");
    let Value::Object(spanned) = spanned.value else {
        panic!("root is an object");
    };
    assert_eq!(spanned.len(), 1);

    let (keys, _) = event_parser(bytes);
    assert_eq!(keys, ["model", "model"]);

    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());
    assert_eq!(
        observed.field("model").expect("field").state(),
        FieldState::Ambiguous
    );
}

#[test]
fn number_text_results_are_recorded_without_numeric_conversion() {
    let mut bytes = br#"{"unknown":1.00,"sequence":1e0,"huge":1"#.to_vec();
    bytes.extend(std::iter::repeat_n(b'0', 400));
    bytes.extend_from_slice(br#"."#);
    bytes.extend(std::iter::repeat_n(b'0', 10));
    bytes.extend_from_slice(br#"}"#);

    let value = serde_json::from_slice::<serde_json::Value>(&bytes);
    assert!(value.is_err());
    let spanned =
        spanned_json_parser::parse(std::str::from_utf8(&bytes).unwrap()).expect("spanned parses");
    let Value::Object(mut object) = spanned.value else {
        panic!("root is an object");
    };
    let Value::Number(Number::Float(huge)) = object.remove("huge").expect("number").value else {
        panic!("huge number became a float");
    };
    assert!(huge.is_infinite());

    let (_, numbers) = event_parser(&bytes);
    assert_eq!(numbers[0], "1.00");
    assert_eq!(numbers[1], "1e0");
    assert!(numbers[2].starts_with("100000"));

    let captured = Captured::owned(bytes);
    let observed = observation::request(&captured, Limits::default());
    assert!(
        !observed
            .report()
            .findings()
            .iter()
            .any(|finding| finding.category == Category::Syntax)
    );
}

#[test]
fn invalid_input_keeps_only_the_retained_bytes_for_recovery() {
    let bytes = br#"{"model":"unfinished"#;
    assert!(serde_json::from_slice::<serde_json::Value>(bytes).is_err());
    assert!(spanned_json_parser::parse(std::str::from_utf8(bytes).unwrap()).is_err());
    assert!(SliceJsonParser::new(bytes).any(|event| event.is_err()));

    let captured = Captured::borrowed(bytes);
    let observed = observation::request(&captured, Limits::default());
    assert!(
        observed
            .report()
            .findings()
            .iter()
            .any(|finding| finding.category == Category::Syntax)
    );
    assert_eq!(captured.as_bytes(), bytes);
}
