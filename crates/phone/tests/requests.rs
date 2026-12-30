use std::collections::BTreeMap;

use astral_phone::Network;
use astral_phone::requests::{Arrived, Ended, Failed, Leaving, Next, Options, Outgoing, Requests};
use serde_json::{Value, json};

const HELLO: &str = "aGVsbG8=";

fn leaving(url: &str) -> Leaving {
    Leaving {
        options: Options {
            url: url.to_owned(),
            method: None,
            headers: BTreeMap::new(),
            timeout_ms: None,
        },
        network: Network::Online,
        signed_in: true,
        sample: false,
        held: false,
        roll: 0.5,
        now_ms: 1_000.0,
    }
}

fn posting(url: &str) -> Leaving {
    let mut leaving = leaving(url);
    leaving.options.method = Some("post".to_owned());

    leaving
}

fn sent(next: Next) -> Outgoing {
    match next {
        Next::Send { request, .. } => request,
        Next::Answer { answer, .. } => panic!("nothing was sent: {answer}"),
    }
}

fn answered(next: Next) -> Value {
    match next {
        Next::Answer { answer, .. } => answer,
        Next::Send { request, .. } => panic!("sent again: {request:?}"),
    }
}

fn failed(leaving: &Leaving, relayed: bool, why: Ended) -> Failed {
    Failed {
        leaving: leaving.clone(),
        relayed,
        why,
    }
}

fn arrived(leaving: &Leaving, relayed: bool) -> Arrived {
    let answer = json!({ "status": 200, "url": "https://final.example/", "headers": { "x-kind": "relayed" } });

    Arrived {
        leaving: leaving.clone(),
        relayed,
        status: 200,
        headers: BTreeMap::new(),
        body_base64: HELLO.to_owned(),
        relay_answer: relayed.then(|| answer.to_string()),
    }
}

#[test]
fn a_blocked_read_goes_through_the_relay_once_signed_in() {
    let mut requests = Requests::default();
    let mut signed_out = leaving("https://closed.example/data");
    signed_out.signed_in = false;
    let blocked = answered(requests.fail(&failed(&signed_out, false, Ended::Refused)));
    assert!(blocked["error"].as_str().unwrap().contains("CORS"));

    let read = leaving("https://closed.example/data");
    assert!(sent(requests.leave(&read)).relay.is_none());
    assert!(
        sent(requests.fail(&failed(&read, false, Ended::Refused)))
            .relay
            .is_some()
    );

    let Next::Answer {
        answer,
        first_relayed,
        ..
    } = requests.arrive(arrived(&read, true)).unwrap()
    else {
        panic!("no answer");
    };

    assert_eq!(answer["body"], "hello");
    assert_eq!(answer["url"], "https://final.example/");
    assert_eq!(answer["headers"]["x-kind"], "relayed");
    assert_eq!(first_relayed.as_deref(), Some("closed.example"));

    assert!(sent(requests.leave(&read)).relay.is_some());
    assert!(matches!(
        requests.arrive(arrived(&read, true)).unwrap(),
        Next::Answer {
            first_relayed: None,
            ..
        }
    ));
}

#[test]
fn a_write_is_never_sent_twice() {
    let mut requests = Requests::default();
    let write = posting("https://writes.example/");
    let request = sent(requests.leave(&write));

    assert!(request.sends_body);
    assert!(request.relay.unwrap().contains(r#""method":"POST""#));

    let mut signed_out = write;
    signed_out.signed_in = false;
    answered(requests.fail(&failed(&signed_out, false, Ended::Refused)));
}

#[test]
fn a_server_that_allows_pages_is_asked_directly() {
    let mut requests = Requests::default();
    requests
        .arrive(arrived(&leaving("https://open.example/"), false))
        .unwrap();

    let request = sent(requests.leave(&posting("https://open.example/more")));
    assert_eq!(request.url, "https://open.example/more");
    assert!(request.relay.is_none());
}

#[test]
fn headers_only_a_device_can_send_take_the_relay() {
    let mut read = leaving("https://agent.example/");
    read.options
        .headers
        .insert("User-Agent".to_owned(), json!("mine"));
    let request = sent(Requests::default().leave(&read));
    assert!(request.relay.unwrap().contains(r#""User-Agent":"mine""#));

    read.signed_in = false;
    read.options.headers.insert("X-Own".to_owned(), json!("1"));
    let request = sent(Requests::default().leave(&read));
    assert_eq!(request.headers, [("X-Own".to_owned(), "1".to_owned())]);
}

#[test]
fn a_site_that_never_answers_holds_the_phone_up_only_once() {
    let mut requests = Requests::default();
    let mut read = leaving("https://silent.example/catalog");
    read.held = true;

    assert_eq!(sent(requests.leave(&read)).timeout_ms, 2_000.0);
    answered(requests.fail(&failed(&read, false, Ended::Timeout)));
    answered(requests.leave(&read));

    read.now_ms += 60_000.0;
    sent(requests.leave(&read));
}

#[test]
fn a_phone_without_a_connection_sends_nothing() {
    let requests = Requests::default();
    let mut read = leaving("https://author.example/");
    read.network = Network::Offline;
    assert!(
        answered(requests.leave(&read))["error"]
            .as_str()
            .unwrap()
            .contains("offline")
    );

    let mut requests = Requests::default();
    let lost = answered(requests.fail(&failed(&read, true, Ended::Lost)));
    assert!(lost["error"].as_str().unwrap().contains("offline"));
}

#[test]
fn a_refusal_of_the_relay_is_told_in_its_words() {
    let mut requests = Requests::default();
    let mut refusal = arrived(&leaving("https://closed.example/"), true);
    refusal.status = 429;
    refusal.relay_answer = None;
    refusal.body_base64 = "eyJtZXNzYWdlIjoiVG9vIG1hbnkifQ==".to_owned();
    assert_eq!(
        answered(requests.arrive(refusal.clone()).unwrap())["error"],
        "Too many"
    );

    refusal.body_base64 = HELLO.to_owned();
    assert_eq!(
        answered(requests.arrive(refusal).unwrap())["error"],
        "The relay answered 429."
    );
}

#[test]
fn slower_connections_take_longer_and_only_lossy_ones_drop() {
    assert_eq!(Network::Online.transfer_ms(100_000), 0.0);
    assert_eq!(Network::ThreeG.transfer_ms(100_000), 1_067.0);
    assert!(Network::Edge.transfer_ms(100_000) > Network::ThreeG.transfer_ms(100_000));
    assert!(!Network::Online.drops(0.0));
    assert!(Network::Lossy.drops(0.1));
    assert!(!Network::Lossy.drops(0.5));
    assert!(!Network::Lossy.drops_answer(0.15));
    assert!(Network::Unsteady.drops(0.05) && !Network::Unsteady.drops_answer(0.05));
    assert!(Network::Unsteady.drops_answer(0.15) && !Network::Unsteady.drops_answer(0.5));
}
