use astral_core::app::dev_relay::{parse_bridge, parse_reply, relayed_request, request_text};
use serde_json::json;

const TOKEN: &str = "a1b2c3d4e5f6a7b8";

#[test]
fn pairs_only_with_a_bridge_on_the_local_network() {
    let paired = parse_bridge("http://192.168.1.20:9325", TOKEN).expect("a LAN bridge");

    assert_eq!(paired.host, "192.168.1.20");
    assert_eq!(paired.port, 9325);
    assert!(parse_bridge("http://10.0.0.4:9325/", TOKEN).is_some());
    assert!(parse_bridge("http://8.8.8.8:9325", TOKEN).is_none());
    assert!(parse_bridge("https://192.168.1.20:9325", TOKEN).is_none());
    assert!(parse_bridge("http://evil.example:9325", TOKEN).is_none());
    assert!(parse_bridge("http://192.168.1.20:9325", "short").is_none());
    assert!(parse_bridge("http://192.168.1.20:9325", "a1b2c3d4e5f6a7b8&x=1").is_none());
}

#[test]
fn writes_and_reads_plain_http() {
    let request = request_text("POST", "/relay/reply?id=1", "192.168.1.20:9325", "{}");

    assert!(request.starts_with("POST /relay/reply?id=1 HTTP/1.1\r\nHost: 192.168.1.20:9325\r\n"));
    assert!(request.ends_with("Content-Length: 2\r\nConnection: close\r\n\r\n{}"));
    assert_eq!(
        parse_reply(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n"),
        Some((204, String::new()))
    );
    assert_eq!(parse_reply(b"garbage"), None);
}

#[test]
fn turns_a_relayed_job_into_a_dev_server_request() {
    let request = relayed_request(&json!({
        "id": 3,
        "method": "PUT",
        "route": "/plugin",
        "body": "{\"main\":\"print(1)\"}",
    }));

    assert_eq!(request.method, "PUT");
    assert_eq!(request.route, "/plugin");
    assert_eq!(request.json["main"], "print(1)");
}
