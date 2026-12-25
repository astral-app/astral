use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use astral_core::app::file_offer::Offer;

const PATIENCE: Duration = Duration::from_secs(20);

fn app_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("astral-offer-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("folder");
    let file = folder.join(name);
    std::fs::write(&file, "the app").expect("file");
    file
}

fn fetch(address: &str, method: &str, path: &str) -> String {
    let mut stream = TcpStream::connect(address).expect("connect");
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\n\r\n"
    )
    .expect("request");
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).expect("reply");

    String::from_utf8(reply).expect("text")
}

#[test]
fn a_file_is_handed_over_once_under_a_private_address() {
    let file = app_file("astral-0.61.0.ipa");
    let offer = Offer::new(&file).expect("offer");
    let address = offer.address().expect("address");
    let (host, path) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .expect("address");
    let path = format!("/{path}");
    assert!(host.starts_with("127.0.0.1:"));
    assert!(path.ends_with("/astral-0.61.0.ipa"));

    let waiting = std::thread::spawn(move || offer.wait_for_pickup(PATIENCE));
    assert!(fetch(host, "GET", "/astral-0.61.0.ipa").starts_with("HTTP/1.1 404"));
    let described = fetch(host, "HEAD", &path);
    assert!(described.contains("Content-Length: 7\r\n") && described.ends_with("\r\n\r\n"));
    let fetched = fetch(host, "GET", &path);
    assert!(fetched.starts_with("HTTP/1.1 200") && fetched.ends_with("\r\n\r\nthe app"));
    assert!(fetched.contains("Content-Type: application/octet-stream\r\n"));
    assert!(waiting.join().expect("thread"));
    assert!(TcpStream::connect(host).is_err());
}

#[test]
fn an_offer_nobody_takes_ends() {
    let file = app_file("astral.ipa");
    let offer = Offer::new(&file).expect("offer");
    assert!(!offer.wait_for_pickup(Duration::from_millis(120)));
}

#[test]
fn a_profile_is_offered_as_one_iphones_can_install() {
    let file = app_file("discord-icon.mobileconfig");
    let offer = Offer::new(&file).expect("offer");
    let address = offer.address().expect("address");
    let (host, path) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .expect("address");
    let waiting = std::thread::spawn(move || offer.wait_for_pickup(PATIENCE));
    let fetched = fetch(host, "GET", &format!("/{path}"));
    assert!(fetched.contains("Content-Type: application/x-apple-aspen-config\r\n"));
    assert!(waiting.join().expect("thread"));
}
