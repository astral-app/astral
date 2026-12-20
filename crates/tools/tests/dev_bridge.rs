use astral_tools::bonjour::txt_record;
use astral_tools::dev_bridge::{allowed_origin, pairing_code};

#[test]
fn only_the_studio_and_local_pages_may_push() {
    assert!(allowed_origin("https://astral.llc"));
    assert!(allowed_origin("http://localhost:5173"));
    assert!(allowed_origin("http://127.0.0.1:4173"));
    assert!(!allowed_origin("https://astral.llc.example.com"));
    assert!(!allowed_origin("http://localhost:5173.evil.test"));
    assert!(!allowed_origin("http://localhost:"));
    assert!(!allowed_origin("https://example.com"));
    assert!(!allowed_origin(""));
}

mod relay {
    use std::sync::Arc;
    use std::time::Duration;

    use astral_tools::dev_bridge::{
        Relay, Request, Target, handle, local_host_name, log_route, pairing_link, presses_body,
        query_value, terminal_qr,
    };
    use serde_json::{Value, json};

    const TOKEN: &str = "a1b2c3d4e5f6a7b8";

    fn request(method: &str, path: &str, origin: &str, body: &str) -> Request {
        Request {
            method: method.into(),
            path: path.into(),
            origin: origin.into(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn links_and_queries_carry_the_bridge_and_token() {
        let link = pairing_link("192.168.1.20:9325", "", TOKEN);

        assert_eq!(
            link,
            "astral://dev/pair?bridge=http://192.168.1.20:9325&token=a1b2c3d4e5f6a7b8"
        );
        assert_eq!(
            pairing_link("studio-mac.local:9325", "192.168.1.20:9325", TOKEN),
            "astral://dev/pair?bridge=http://studio-mac.local:9325&fallback=http://192.168.1.20:9325&token=a1b2c3d4e5f6a7b8"
        );
        assert_eq!(
            local_host_name("Studio-Mac\n").as_deref(),
            Some("studio-mac.local")
        );
        assert_eq!(local_host_name("bad name"), None);
        assert_eq!(log_route("/logs?since=42"), "/logs?since=42");
        assert_eq!(log_route("/logs?since=4%26x"), "/logs?since=0");
        assert_eq!(presses_body("/presses?after=7"), json!({ "after": 7 }));
        assert_eq!(presses_body("/presses"), json!({ "after": 0 }));
        assert_eq!(query_value(&link, "token").as_deref(), Some(TOKEN));
        assert!(terminal_qr(&link).is_some_and(|code| code.lines().count() > 10));
    }

    #[test]
    fn a_push_waits_for_the_phone_to_take_and_answer_it() {
        let relay = Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN));
        let phone = Arc::clone(&relay);
        let answering = std::thread::spawn(move || {
            let job = phone.next(Duration::from_secs(5)).expect("a queued job");
            assert_eq!(job["route"], "/plugin");
            phone.reply(
                job["id"].as_u64().unwrap_or_default(),
                json!({"status": 200, "body": {"id": "studio.greeter"}}),
            );
        });
        let target = Target::Phone(Arc::clone(&relay));
        let push = request(
            "POST",
            "/push",
            "https://astral.llc",
            r#"{"manifest":"id = \"studio.greeter\"","main":"print(1)"}"#,
        );
        let (status, body) = handle(&target, &push);

        answering.join().expect("the phone thread");
        assert_eq!(status, "200 OK");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap_or_default()["id"],
            "studio.greeter"
        );
        assert!(relay.connected());
    }

    #[test]
    fn a_notebook_cell_reaches_the_phone_asking_for_shapes() {
        let relay = Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN));
        let phone = Arc::clone(&relay);
        let answering = std::thread::spawn(move || {
            let job = phone.next(Duration::from_secs(5)).expect("a queued job");
            assert_eq!(job["route"], "/eval");
            assert_eq!(job["method"], "POST");
            let body: Value =
                serde_json::from_str(job["body"].as_str().unwrap_or_default()).unwrap_or_default();
            assert_eq!(body["plugin"], "studio.greeter");
            assert_eq!(body["shapes"], true);
            phone.reply(
                job["id"].as_u64().unwrap_or_default(),
                json!({"status": 200, "body": {"result": "[]"}}),
            );
        });
        let target = Target::Phone(Arc::clone(&relay));
        let cell = request(
            "POST",
            "/eval",
            "https://astral.llc",
            r#"{"plugin":"studio.greeter","code":"return 1"}"#,
        );
        let (status, body) = handle(&target, &cell);

        answering.join().expect("the phone thread");
        assert_eq!(status, "200 OK");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap_or_default()["result"],
            "[]"
        );

        let (status, _) = handle(
            &target,
            &request("POST", "/eval", "https://astral.llc", r#"{"plugin":"x"}"#),
        );
        assert_ne!(status, "200 OK");
    }

    #[test]
    fn a_mirror_click_asks_the_phone_for_the_view_at_its_point() {
        let relay = Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN));
        let phone = Arc::clone(&relay);
        let answering = std::thread::spawn(move || {
            let job = phone.next(Duration::from_secs(5)).expect("a queued job");
            assert_eq!(job["route"], "/at");
            let body: Value =
                serde_json::from_str(job["body"].as_str().unwrap_or_default()).unwrap_or_default();
            assert_eq!(body, json!({"x": 0.5, "y": 0.25}));
            phone.reply(
                job["id"].as_u64().unwrap_or_default(),
                json!({"status": 200, "body": {"identifier": "send", "path": ["send"], "frame": [0.0, 0.0, 1.0, 1.0]}}),
            );
        });
        let target = Target::Phone(Arc::clone(&relay));
        let (status, body) = handle(
            &target,
            &request("POST", "/at", "https://astral.llc", r#"{"x":0.5,"y":0.25}"#),
        );

        answering.join().expect("the phone thread");
        assert_eq!(status, "200 OK");
        assert_eq!(
            serde_json::from_str::<Value>(&body).unwrap_or_default()["identifier"],
            "send"
        );

        let (status, _) = handle(
            &target,
            &request("POST", "/at", "https://astral.llc", r#"{"x":1.5,"y":0.25}"#),
        );
        assert_ne!(status, "200 OK");
    }

    #[test]
    fn control_taps_and_types_on_the_phone() {
        let relay = Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN));
        let phone = Arc::clone(&relay);
        let answering = std::thread::spawn(move || {
            for (route, body) in [
                ("/tap", json!({"x": 0.1, "y": 0.9})),
                ("/type", json!({"text": "hi"})),
            ] {
                let job = phone.next(Duration::from_secs(5)).expect("a queued job");
                assert_eq!(job["route"], route);
                let sent: Value = serde_json::from_str(job["body"].as_str().unwrap_or_default())
                    .unwrap_or_default();
                assert_eq!(sent, body);
                phone.reply(
                    job["id"].as_u64().unwrap_or_default(),
                    json!({"status": 200, "body": {}}),
                );
            }
        });
        let target = Target::Phone(Arc::clone(&relay));
        let (tapped, _) = handle(
            &target,
            &request("POST", "/tap", "https://astral.llc", r#"{"x":0.1,"y":0.9}"#),
        );
        let (typed, _) = handle(
            &target,
            &request("POST", "/type", "https://astral.llc", r#"{"text":"hi"}"#),
        );

        answering.join().expect("the phone thread");
        assert_eq!((tapped, typed), ("200 OK", "200 OK"));

        let (status, _) = handle(
            &target,
            &request("POST", "/type", "https://astral.llc", r#"{"text":""}"#),
        );
        assert_ne!(status, "200 OK");
    }

    #[test]
    fn a_session_recording_switch_reaches_the_phone_only_as_a_flag() {
        let relay = Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN));
        let phone = Arc::clone(&relay);
        let answering = std::thread::spawn(move || {
            let job = phone.next(Duration::from_secs(5)).expect("a queued job");
            assert_eq!(job["route"], "/gateway/record");
            let sent: Value =
                serde_json::from_str(job["body"].as_str().unwrap_or_default()).unwrap_or_default();
            assert_eq!(sent, json!({"on": true}));
            phone.reply(
                job["id"].as_u64().unwrap_or_default(),
                json!({"status": 200, "body": {}}),
            );
        });
        let target = Target::Phone(Arc::clone(&relay));
        let (started, _) = handle(
            &target,
            &request(
                "POST",
                "/gateway/record",
                "https://astral.llc",
                r#"{"on":true,"extra":1}"#,
            ),
        );

        answering.join().expect("the phone thread");
        assert_eq!(started, "200 OK");

        let (refused, _) = handle(
            &target,
            &request(
                "POST",
                "/gateway/record",
                "https://astral.llc",
                r#"{"on":"yes"}"#,
            ),
        );
        assert_ne!(refused, "200 OK");
    }

    #[test]
    fn the_relay_refuses_a_wrong_token_and_the_studio_needs_its_origin() {
        let target = Target::Phone(Arc::new(Relay::new("192.168.1.20:9325", "", TOKEN)));
        let (status, _) = handle(&target, &request("GET", "/relay/next?token=wrong", "", ""));
        assert_eq!(status, "401 Unauthorized");

        let (status, body) = handle(
            &target,
            &request("GET", "/pairing", "http://localhost:5197", ""),
        );
        assert_eq!(status, "200 OK");
        assert!(body.contains("astral://dev/pair"));

        let (status, _) = handle(
            &target,
            &request("GET", "/pairing", "https://evil.example", ""),
        );
        assert_eq!(status, "403 Forbidden");
    }
}

#[test]
fn pairing_codes_group_the_token_in_fours() {
    assert_eq!(pairing_code("ABCDEFGHJKMNPQRS"), "ABCD-EFGH-JKMN-PQRS");
}

#[test]
fn text_records_are_length_prefixed_pairs() {
    assert_eq!(
        txt_record(&[("bridge", "http://mac.local:9325"), ("empty", "")]),
        b"\x1cbridge=http://mac.local:9325\x06empty=".to_vec()
    );
}
