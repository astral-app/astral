use std::net::IpAddr;

use astral_core::network::resolver::{blocked, parse_answers, resolve_over_https};

fn ip(text: &str) -> IpAddr {
    text.parse().expect("address")
}

#[test]
fn placeholder_answers_from_blockers_count_as_blocked() {
    for address in [
        "0.0.0.0",
        "127.0.0.1",
        "10.0.0.8",
        "192.168.1.1",
        "::",
        "::1",
        "fd00::1",
    ] {
        assert!(blocked(&ip(address)), "{address}");
    }

    for address in ["104.21.48.1", "2606:4700::6810:1"] {
        assert!(!blocked(&ip(address)), "{address}");
    }
}

#[test]
fn reads_address_records_and_clamps_their_ttl() {
    let body = serde_json::json!({
        "Answer": [
            { "type": 5, "data": "astral.llc.cdn.cloudflare.net.", "TTL": 300 },
            { "type": 1, "data": "104.21.48.1", "TTL": 5 },
            { "type": 28, "data": "2606:4700::6810:1", "TTL": 86400 },
        ]
    });

    assert_eq!(
        parse_answers(&body),
        [(ip("104.21.48.1"), 60), (ip("2606:4700::6810:1"), 3600)]
    );
}

#[test]
#[ignore = "reaches the public DNS-over-HTTPS servers"]
fn resolves_the_marketplace_host_over_https() {
    let addresses = resolve_over_https("astral.llc");

    assert!(!addresses.is_empty());
    assert!(addresses.iter().all(|address| !blocked(address)));
}
