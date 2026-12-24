use wireproto::sse::observation::{RecordState, Splitter};

fn feed(splitter: &mut Splitter, chunk: &[u8]) -> Vec<wireproto::sse::observation::Record> {
    let mut records = Vec::new();
    splitter.feed(chunk, |record| records.push(record));
    records
}

fn finish(splitter: &mut Splitter) -> Vec<wireproto::sse::observation::Record> {
    let mut records = Vec::new();
    splitter.finish(|record| records.push(record));
    records
}

#[test]
fn records_keep_wire_bytes_and_expose_only_interpreted_data() {
    let transcript = b":keep-alive\r\nevent: delta\r\ndata: {\"a\":1}\r\ndata: tail\r\n\r\n";
    let mut splitter = Splitter::new(1024);
    let records = feed(&mut splitter, transcript);

    assert_eq!(records.len(), 1);
    assert_eq!(records[0].state(), RecordState::Complete);
    assert_eq!(records[0].wire(), Some(transcript.as_slice()));
    assert_eq!(
        records[0].data().unwrap().as_deref(),
        Some("{\"a\":1}\ntail")
    );
}

#[test]
fn arbitrary_chunk_boundaries_keep_the_same_record() {
    let transcript = b"event: created\ndata: {\"id\":\"one\"}\n\n";
    for split in 0..=transcript.len() {
        let mut splitter = Splitter::new(1024);
        let mut records = feed(&mut splitter, &transcript[..split]);
        records.extend(feed(&mut splitter, &transcript[split..]));
        records.extend(finish(&mut splitter));
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].wire(), Some(transcript.as_slice()));
    }
}

#[test]
fn bad_data_in_one_record_does_not_prevent_the_next_record() {
    let transcript = b"data: \xff\n\ndata: {\"id\":\"next\"}\n\n";
    let mut splitter = Splitter::new(1024);
    let records = feed(&mut splitter, transcript);

    assert_eq!(records.len(), 2);
    assert!(records[0].data().is_err());
    assert_eq!(
        records[1].data().unwrap().as_deref(),
        Some("{\"id\":\"next\"}")
    );
}

#[test]
fn overlong_records_are_not_retained_and_the_next_record_resumes() {
    let transcript = b"data: this record is too long\n\ndata: next\n\n";
    let mut splitter = Splitter::new(16);
    let records = feed(&mut splitter, transcript);

    assert_eq!(records.len(), 2);
    assert_eq!(records[0].state(), RecordState::NotRetained);
    assert_eq!(records[0].wire(), None);
    assert_eq!(records[1].state(), RecordState::Complete);
    assert_eq!(records[1].wire(), Some(&b"data: next\n\n"[..]));
}

#[test]
fn unterminated_tail_is_retained_but_not_complete() {
    let transcript = b"data: tail\n";
    let mut splitter = Splitter::new(1024);

    assert!(feed(&mut splitter, transcript).is_empty());
    let records = finish(&mut splitter);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].state(), RecordState::Incomplete);
    assert_eq!(records[0].wire(), Some(transcript.as_slice()));
    assert_eq!(records[0].data().unwrap(), None);
}

#[test]
fn a_bad_protocol_event_does_not_prevent_observing_the_next_body() {
    let transcript = b"data: {\"type\":\"response.created\",\"response\":{\"id\":\"partial\"}}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"next\"}\n\n";
    let mut splitter = Splitter::new(1024);
    let records = feed(&mut splitter, transcript);
    assert_eq!(records.len(), 2);

    let first = records[0].data().unwrap().unwrap();
    let captured = wireproto::observe::Captured::owned(first.into_bytes());
    let observed = wireproto::protocols::responses::observation::event(
        &captured,
        wireproto::observe::Limits::default(),
    );
    assert_eq!(
        observed.field("kind").unwrap().state(),
        wireproto::observe::FieldState::Decoded
    );
    assert_eq!(
        observed.field("response").unwrap().state(),
        wireproto::observe::FieldState::TypeMismatch
    );
    assert!(wireproto::protocols::responses::StreamEvent::from_slice(captured.as_bytes()).is_err());

    let second = records[1].data().unwrap().unwrap();
    assert_eq!(
        serde_json::from_slice::<wireproto::protocols::responses::StreamEvent>(second.as_bytes())
            .unwrap()
            .kind,
        "response.output_text.delta"
    );
}

#[test]
fn only_the_stream_leading_bom_is_removed_for_data_interpretation() {
    let transcript = b"\xEF\xBB\xBFdata: first\n\n\xEF\xBB\xBFdata: not-a-data-field\n\n";
    let mut splitter = Splitter::new(1024);
    let records = feed(&mut splitter, transcript);

    assert_eq!(records[0].data().unwrap().as_deref(), Some("first"));
    assert_eq!(records[1].data().unwrap(), None);
}

#[test]
fn an_overlong_record_stays_unretained_across_every_chunk_split() {
    let transcript = b"data: this record is too long\n\ndata: next\n\n";
    for split in 0..=transcript.len() {
        let mut splitter = Splitter::new(16);
        let mut records = feed(&mut splitter, &transcript[..split]);
        records.extend(feed(&mut splitter, &transcript[split..]));
        records.extend(finish(&mut splitter));

        assert_eq!(records.len(), 2, "split at {split}");
        assert_eq!(records[0].state(), RecordState::NotRetained);
        assert_eq!(records[1].state(), RecordState::Complete);
        assert_eq!(records[1].wire(), Some(&b"data: next\n\n"[..]));
    }
}

#[test]
fn overlong_unfinished_records_report_both_attributes_at_end() {
    let transcript = b"data: overlong tail";
    for split in 0..=transcript.len() {
        let mut splitter = Splitter::new(8);
        let mut records = feed(&mut splitter, &transcript[..split]);
        records.extend(feed(&mut splitter, &transcript[split..]));
        records.extend(finish(&mut splitter));

        assert_eq!(records.len(), 1, "split at {split}");
        assert_eq!(records[0].state(), RecordState::IncompleteNotRetained);
        assert_eq!(records[0].wire(), None);
    }
}

#[test]
fn overlong_complete_records_ending_with_cr_are_reported_as_not_retained() {
    let transcript = b"data: overlong tail\n\r";
    for split in 0..=transcript.len() {
        let mut splitter = Splitter::new(8);
        let mut records = feed(&mut splitter, &transcript[..split]);
        records.extend(feed(&mut splitter, &transcript[split..]));
        records.extend(finish(&mut splitter));

        assert_eq!(records.len(), 1, "split at {split}");
        assert_eq!(records[0].state(), RecordState::NotRetained);
        assert_eq!(records[0].wire(), None);
    }
}
