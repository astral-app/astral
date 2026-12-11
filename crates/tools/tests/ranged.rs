use astral_devices::ranged::{is_trusted, total_length};

#[test]
fn google_play_hosts_are_trusted() {
    assert!(is_trusted(
        "https://play.googleapis.com/download/by-token/download?token=x"
    ));
    assert!(is_trusted(
        "https://rr4---sn-u14g55-c3.gvt1.com/play-apps-download-default/x"
    ));
}

#[test]
fn other_hosts_and_plain_http_are_not_trusted() {
    assert!(!is_trusted(
        "https://tracker.vendetta.rocks/tracker/download/1/base"
    ));
    assert!(!is_trusted("https://gvt1.com.example.org/x"));
    assert!(!is_trusted("https://evilgvt1.com/x"));
    assert!(!is_trusted("http://rr4---sn-u14g55-c3.gvt1.com/x"));
}

#[test]
fn content_range_gives_the_whole_length() {
    assert_eq!(total_length("bytes 0-0/70937934"), Some(70_937_934));
    assert_eq!(total_length("bytes 0-0/*"), None);
}
