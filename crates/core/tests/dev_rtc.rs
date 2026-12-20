use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use astral_core::app::dev_rtc::{
    Assembler, Outbox, accept, frames, mapped_address, run, stun_request, valid_code,
};

use serde_json::{Value, json};
use str0m::change::SdpAnswer;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};

const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(20);
const LARGE_MESSAGE: usize = 50_000;
const LARGER_THAN_THE_SEND_BUFFER: usize = 1_000_000;

struct Studio {
    rtc: Rtc,
    socket: UdpSocket,
    local: SocketAddr,
}

impl Studio {
    fn poll(&mut self) -> Option<Event> {
        loop {
            let wait = match self.rtc.poll_output().expect("the studio side polls") {
                Output::Timeout(at) => at.saturating_duration_since(Instant::now()),
                Output::Transmit(transmit) => {
                    self.socket
                        .send_to(&transmit.contents, transmit.destination)
                        .expect("the studio side sends");
                    continue;
                }
                Output::Event(event) => return Some(event),
            };

            self.socket
                .set_read_timeout(Some(wait.max(Duration::from_millis(1))))
                .expect("a read timeout");
            let mut buffer = vec![0u8; 2048];

            match self.socket.recv_from(&mut buffer) {
                Ok((length, source)) => {
                    let input = Input::Receive(
                        Instant::now(),
                        Receive {
                            proto: Protocol::Udp,
                            source,
                            destination: self.local,
                            contents: buffer[..length].try_into().expect("a datagram"),
                        },
                    );
                    self.rtc.handle_input(input).expect("the studio side reads");
                }
                Err(_) => self
                    .rtc
                    .handle_input(Input::Timeout(Instant::now()))
                    .expect("the studio side ticks"),
            }

            return None;
        }
    }
}

#[test]
fn frames_split_large_messages_and_reassemble_them() {
    let payload: Vec<u8> = (0..LARGE_MESSAGE)
        .map(|index| (index % 251) as u8)
        .collect();
    let mut parts = frames(7, &payload);
    parts.reverse();
    let mut assembler = Assembler::default();
    let mut assembled = None;

    for part in &parts {
        assembled = assembler.push(part).or(assembled);
    }

    assert!(parts.len() > 1);
    assert_eq!(assembled, Some((7, payload)));
    assert_eq!(
        Assembler::default().push(&frames(3, &[])[0]),
        Some((3, Vec::new()))
    );
}

#[test]
fn stun_replies_give_the_mapped_address() {
    let transaction = [9u8; 12];
    let request = stun_request(transaction);
    let mut reply = vec![0x01, 0x01, 0x00, 0x0c];
    reply.extend_from_slice(&request[4..20]);
    reply.extend_from_slice(&[0x00, 0x20, 0x00, 0x08, 0x00, 0x01]);
    reply.extend_from_slice(&(5000u16 ^ 0x2112).to_be_bytes());
    reply.extend_from_slice(&[203 ^ 0x21, 0 ^ 0x12, 113 ^ 0xA4, 7 ^ 0x42]);

    assert_eq!(&request[..2], &[0x00, 0x01]);
    assert_eq!(
        mapped_address(&reply, transaction),
        Some("203.0.113.7:5000".parse().expect("an address"))
    );
    assert_eq!(mapped_address(&reply, [1u8; 12]), None);
}

#[test]
fn pairing_codes_use_the_studio_alphabet() {
    assert!(valid_code("ABCD2345"));
    assert!(!valid_code("ABCD0345"));
    assert!(!valid_code("abcd2345"));
}

fn request_over_a_data_channel(job: Value) -> (u32, Value) {
    let socket = UdpSocket::bind((LOOPBACK, 0)).expect("a studio socket");
    let local = socket.local_addr().expect("a studio address");
    let mut rtc = Rtc::builder()
        .set_crypto_provider(Arc::new(str0m::crypto::from_feature_flags()))
        .build(Instant::now());
    rtc.add_local_candidate(Candidate::host(local, "udp").expect("a candidate"));
    let mut change = rtc.sdp_api();
    let channel = change.add_channel("astral-dev".to_owned());
    let (offer, pending) = change.apply().expect("an offer");

    let (phone, answer) = accept(offer, LOOPBACK, false).expect("an answer");
    let answer: SdpAnswer = serde_json::from_str(&answer).expect("an answer description");
    rtc.sdp_api()
        .accept_answer(pending, answer)
        .expect("the answer applies");
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&done);
    let phone = std::thread::spawn(move || run(phone, move || !stop.load(Ordering::SeqCst)));

    let mut studio = Studio { rtc, socket, local };
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let mut sent = false;
    let mut assembler = Assembler::default();
    let mut reply = None;
    let mut outbox = Outbox::default();

    while Instant::now() < deadline && reply.is_none() {
        outbox.flush(&mut studio.rtc);

        match studio.poll() {
            Some(Event::ChannelOpen(id, _)) if id == channel && !sent => {
                outbox.push(channel, 1, job.to_string().as_bytes());
                sent = true;
            }
            Some(Event::ChannelData(data)) => {
                reply = assembler.push(&data.data);
            }
            _ => {}
        }
    }

    done.store(true, Ordering::SeqCst);
    let (id, body) = reply.expect("the phone answered over the data channel");
    assert!(phone.join().expect("the phone thread ends").is_ok());

    (id, serde_json::from_slice(&body).expect("a JSON reply"))
}

#[test]
fn the_studio_runs_requests_on_the_phone_over_a_data_channel() {
    let (id, body) =
        request_over_a_data_channel(json!({ "id": 1, "method": "GET", "route": "/status" }));

    assert_eq!(id, 1);
    assert!(body["status"].as_u64().is_some(), "{body}");
}

#[test]
fn messages_larger_than_the_send_buffer_arrive_whole() {
    let padding = "x".repeat(LARGER_THAN_THE_SEND_BUFFER);
    let (id, body) = request_over_a_data_channel(
        json!({ "id": 1, "method": "GET", "route": "/status", "padding": padding }),
    );

    assert_eq!(id, 1);
    assert!(body["status"].as_u64().is_some(), "{body}");
}

#[test]
fn the_phone_starts_its_own_checks_before_the_page_reaches_it() {
    let page = UdpSocket::bind((LOOPBACK, 0)).expect("a page socket");
    let mut rtc = Rtc::builder()
        .set_crypto_provider(Arc::new(str0m::crypto::from_feature_flags()))
        .build(Instant::now());
    rtc.add_local_candidate(
        Candidate::host(page.local_addr().expect("an address"), "udp").expect("a candidate"),
    );
    let mut change = rtc.sdp_api();
    change.add_channel("astral-dev".to_owned());
    let (offer, _) = change.apply().expect("an offer");
    let (phone, _) = accept(offer, LOOPBACK, false).expect("an answer");
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::clone(&done);
    let phone = std::thread::spawn(move || run(phone, move || !stop.load(Ordering::SeqCst)));

    page.set_read_timeout(Some(Duration::from_secs(3)))
        .expect("a read timeout");
    let mut check = [0u8; 2048];
    let heard = page.recv_from(&mut check);
    done.store(true, Ordering::SeqCst);

    assert!(heard.is_ok(), "the phone sent no connectivity check");
    assert_eq!(&check[..2], &[0x00, 0x01]);
    assert!(phone.join().expect("the phone thread ends").is_ok());
}
