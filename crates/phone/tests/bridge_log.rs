use astral_core::app::host::Reply;
use astral_phone::bridge_log::{BridgeLog, bounded_debug, method_of, reply_text};

#[test]
fn each_call_keeps_its_method_detail_and_reply() {
    let mut log = BridgeLog::default();
    log.record("SendGateway { frame: \"{}\" }".into(), &Reply::Flag(true));
    log.record("Haptic".into(), &Reply::Unsupported);

    let calls = log.after(0);
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["method"], "SendGateway");
    assert_eq!(calls[0]["reply"], "true");
    assert_eq!(calls[1]["reply"], "unsupported");
    assert_eq!(log.after(1).len(), 1);
}

#[test]
fn long_requests_are_cut_short() {
    let detail = bounded_debug(&vec![7u8; 10_000]);
    assert!(detail.chars().count() <= 241);
    assert!(detail.ends_with('…'));
    assert_eq!(method_of("ShowAlert { title: \"x\" }"), "ShowAlert");
    assert_eq!(reply_text(&Reply::Bytes(Some(vec![1, 2]))), "2 bytes");
    assert_eq!(reply_text(&Reply::Text(None)), "nothing");
}
