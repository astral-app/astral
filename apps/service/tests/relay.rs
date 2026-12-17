use std::collections::BTreeMap;

use astral_service::relay::{forwarded_headers, public_target, same_origin};

#[test]
fn only_public_https_names_are_relayed() {
    for allowed in [
        "https://api.example.com/v1?q=1",
        "https://notastral.llc/",
        "https://astral.llc.example.com/",
    ] {
        assert!(public_target(allowed).is_some(), "{allowed}");
    }

    for refused in [
        "http://api.example.com/",
        "https://127.0.0.1/",
        "https://[::1]/",
        "https://localhost/",
        "https://printer.local/",
        "https://metadata.google.internal/",
        "https://api.example.com:8443/",
        "https://user:pass@example.com/",
        "https://api.astral.llc/v1/account/me",
        "https://API.ASTRAL.LLC./v1/account/me",
        "https://astral-api.dylib.dev/",
        "file:///etc/hosts",
        "nonsense",
    ] {
        assert!(public_target(refused).is_none(), "{refused}");
    }
}

#[test]
fn transport_headers_are_dropped_and_the_studio_names_itself() {
    let sent = BTreeMap::from([
        ("Host".to_owned(), "other.example".to_owned()),
        ("CF-Connecting-IP".to_owned(), "10.0.0.1".to_owned()),
        ("X-Forwarded-For".to_owned(), "10.0.0.1".to_owned()),
        ("Authorization".to_owned(), "Bearer key".to_owned()),
    ]);
    assert_eq!(
        forwarded_headers(&sent),
        [
            ("authorization".to_owned(), "Bearer key".to_owned()),
            ("user-agent".to_owned(), "astral-studio".to_owned()),
        ]
    );

    let named = BTreeMap::from([("User-Agent".to_owned(), "my addon".to_owned())]);
    assert_eq!(
        forwarded_headers(&named),
        [("user-agent".to_owned(), "my addon".to_owned())]
    );
}

#[test]
fn another_host_is_another_origin() {
    let here = public_target("https://a.example.com/one").expect("url");
    assert!(same_origin(&here, &here.join("/two").expect("url")));
    assert!(!same_origin(
        &here,
        &public_target("https://b.example.com/").expect("url")
    ));
}
