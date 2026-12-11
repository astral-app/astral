use astral_core::network::event_stream::{Event, LineTooLong, MAX_LINE_BYTES, Parser};

fn event(name: &str, data: &str, id: &str) -> Event {
    Event {
        name: name.to_owned(),
        data: data.to_owned(),
        id: id.to_owned(),
    }
}

#[test]
fn events_end_at_a_blank_line() {
    let mut parser = Parser::default();

    assert_eq!(
        parser.feed(b"data: hello\n\nevent: delta\ndata: a\ndata: b\nid: 7\n\n"),
        Ok(vec![
            event("message", "hello", ""),
            event("delta", "a\nb", "7")
        ])
    );
}

#[test]
fn events_split_across_chunks_arrive_once_whole() {
    let mut parser = Parser::default();

    assert_eq!(parser.feed(b"data: hel"), Ok(vec![]));
    assert_eq!(parser.feed(b"lo\r\n"), Ok(vec![]));
    assert_eq!(
        parser.feed(b"\r\n"),
        Ok(vec![event("message", "hello", "")])
    );
}

#[test]
fn comments_retries_and_empty_events_are_skipped() {
    let mut parser = Parser::default();

    assert_eq!(
        parser.feed(b": keep-alive\nretry: 100\n\nevent: ping\n\n"),
        Ok(vec![])
    );
    assert_eq!(
        parser.feed(b"data:tight\n\n"),
        Ok(vec![event("message", "tight", "")])
    );
}

#[test]
fn the_last_id_carries_over_to_later_events() {
    let mut parser = Parser::default();

    assert_eq!(
        parser.feed(b"id: 1\ndata: a\n\ndata: b\n\n"),
        Ok(vec![event("message", "a", "1"), event("message", "b", "1")])
    );
}

#[test]
fn an_endless_line_is_refused() {
    let mut parser = Parser::default();

    assert_eq!(
        parser.feed(&vec![b'a'; MAX_LINE_BYTES + 1]),
        Err(LineTooLong)
    );
}

#[test]
fn events_become_lua_tables() {
    assert_eq!(
        event("delta", "x", "3").to_json(),
        serde_json::json!({ "event": "delta", "data": "x", "id": "3" })
    );
}
