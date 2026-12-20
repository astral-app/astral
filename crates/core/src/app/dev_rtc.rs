use std::collections::{HashMap, VecDeque};
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use str0m::change::SdpOffer;
use str0m::channel::ChannelId;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc};

use super::{dev_mirror, dev_server};

const SIGNAL_ROUTE: &str = "/v1/studio/signal/";
const ROUTE_PROBE: &str = "192.0.2.1:80";
const STUN_SERVER: &str = "stun.cloudflare.com:3478";
const STUN_WAIT: Duration = Duration::from_millis(800);
const DATAGRAM: usize = 2048;
pub const FRAME_PAYLOAD: usize = 16 * 1024;
const FRAME_HEADER: usize = 8;
const HTTP_NO_CONTENT: u64 = 204;
const STUN_HEADER: usize = 20;
const STUN_BINDING_REQUEST: u16 = 0x0001;
const STUN_BINDING_SUCCESS: u16 = 0x0101;
const STUN_MAGIC: u32 = 0x2112_A442;
const XOR_MAPPED_ADDRESS: u16 = 0x0020;
const FAMILY_V4: u8 = 0x01;
const CODE_LENGTH: usize = 8;
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LONGEST_WAIT: Duration = Duration::from_millis(50);
const MIRROR_WAIT: Duration = Duration::from_millis(5);
const IDLE_LIMIT: Duration = Duration::from_secs(30 * 60);

static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn frames(id: u32, payload: &[u8]) -> Vec<Vec<u8>> {
    let chunks: Vec<&[u8]> = if payload.is_empty() {
        vec![&[]]
    } else {
        payload.chunks(FRAME_PAYLOAD).collect()
    };

    let count = u16::try_from(chunks.len()).unwrap_or(u16::MAX);

    chunks
        .iter()
        .enumerate()
        .map(|(index, chunk)| {
            let mut frame = Vec::with_capacity(FRAME_HEADER + chunk.len());
            frame.extend_from_slice(&id.to_be_bytes());
            frame.extend_from_slice(&u16::try_from(index).unwrap_or(u16::MAX).to_be_bytes());
            frame.extend_from_slice(&count.to_be_bytes());
            frame.extend_from_slice(chunk);
            frame
        })
        .collect()
}

#[derive(Default)]
pub struct Assembler {
    pending: HashMap<u32, Vec<Option<Vec<u8>>>>,
}

impl Assembler {
    pub fn push(&mut self, frame: &[u8]) -> Option<(u32, Vec<u8>)> {
        let header = frame.get(..FRAME_HEADER)?;
        let id = u32::from_be_bytes(header[..4].try_into().ok()?);
        let index = usize::from(u16::from_be_bytes(header[4..6].try_into().ok()?));
        let count = usize::from(u16::from_be_bytes(header[6..8].try_into().ok()?));

        if index >= count {
            return None;
        }

        let parts = self.pending.entry(id).or_insert_with(|| vec![None; count]);

        if parts.len() != count {
            self.pending.remove(&id);
            return None;
        }

        parts[index] = Some(frame[FRAME_HEADER..].to_vec());

        if parts.iter().any(Option::is_none) {
            return None;
        }

        let parts = self.pending.remove(&id)?;
        Some((id, parts.into_iter().flatten().flatten().collect()))
    }
}

pub fn stun_request(transaction: [u8; 12]) -> [u8; STUN_HEADER] {
    let mut request = [0u8; STUN_HEADER];
    request[..2].copy_from_slice(&STUN_BINDING_REQUEST.to_be_bytes());
    request[4..8].copy_from_slice(&STUN_MAGIC.to_be_bytes());
    request[8..].copy_from_slice(&transaction);
    request
}

pub fn mapped_address(reply: &[u8], transaction: [u8; 12]) -> Option<SocketAddr> {
    let kind = u16::from_be_bytes(reply.get(..2)?.try_into().ok()?);

    if kind != STUN_BINDING_SUCCESS || reply.get(8..STUN_HEADER)? != transaction {
        return None;
    }

    let mut cursor = STUN_HEADER;

    while let Some(head) = reply.get(cursor..cursor + 4) {
        let attribute = u16::from_be_bytes([head[0], head[1]]);
        let length = usize::from(u16::from_be_bytes([head[2], head[3]]));
        let value = reply.get(cursor + 4..cursor + 4 + length)?;

        if attribute == XOR_MAPPED_ADDRESS && value.len() >= 8 && value[1] == FAMILY_V4 {
            let magic = STUN_MAGIC.to_be_bytes();
            let port = u16::from_be_bytes([value[2] ^ magic[0], value[3] ^ magic[1]]);
            let ip = Ipv4Addr::new(
                value[4] ^ magic[0],
                value[5] ^ magic[1],
                value[6] ^ magic[2],
                value[7] ^ magic[3],
            );
            return Some(SocketAddr::new(IpAddr::V4(ip), port));
        }

        cursor += 4 + length.div_ceil(4) * 4;
    }

    None
}

fn local_address() -> Option<IpAddr> {
    let probe = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    probe.connect(ROUTE_PROBE).ok()?;

    Some(probe.local_addr().ok()?.ip())
}

fn reflexive_address(socket: &UdpSocket) -> Option<SocketAddr> {
    let server = STUN_SERVER
        .to_socket_addrs()
        .ok()?
        .find(SocketAddr::is_ipv4)?;
    let mut transaction = [0u8; 12];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut transaction).ok()?;
    socket.send_to(&stun_request(transaction), server).ok()?;
    socket.set_read_timeout(Some(STUN_WAIT)).ok()?;
    let mut reply = [0u8; DATAGRAM];
    let deadline = Instant::now() + STUN_WAIT;

    while Instant::now() < deadline {
        let Ok((length, source)) = socket.recv_from(&mut reply) else {
            break;
        };

        if source == server {
            return mapped_address(&reply[..length], transaction);
        }
    }

    None
}

fn signal_url(code: &str, tail: &str) -> String {
    format!("{}{SIGNAL_ROUTE}{code}{tail}", super::cloud::api::ORIGIN)
}

fn fetch_offer(code: &str) -> Result<SdpOffer, String> {
    let reply =
        crate::network::http::perform(&json!({ "url": signal_url(code, ""), "method": "GET" }));
    let body: Value = reply["body"]
        .as_str()
        .and_then(|body| serde_json::from_str(body).ok())
        .ok_or("astral-api did not answer")?;
    let offer = body["offer"].as_str().ok_or_else(|| {
        body["message"]
            .as_str()
            .unwrap_or("No studio is waiting with that code")
            .to_owned()
    })?;

    serde_json::from_str(offer)
        .map_err(|error| format!("The studio sent an unreadable offer: {error}"))
}

fn send_answer(code: &str, answer: &str) -> Result<(), String> {
    let reply = crate::network::http::perform(&json!({
        "url": signal_url(code, ""),
        "method": "PUT",
        "headers": { "content-type": "application/json" },
        "body": json!({ "answer": answer }).to_string(),
    }));

    match reply["status"].as_u64() {
        Some(HTTP_NO_CONTENT) => Ok(()),
        status => Err(format!("astral-api refused the answer ({status:?})")),
    }
}

pub struct Peer {
    pub rtc: Rtc,
    pub socket: UdpSocket,
    pub local: SocketAddr,
}

pub fn accept(offer: SdpOffer, host: IpAddr, stun: bool) -> Result<(Peer, String), String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|error| error.to_string())?;
    let port = socket
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    let mut rtc = Rtc::builder()
        .set_crypto_provider(Arc::new(str0m::crypto::from_feature_flags()))
        .build(Instant::now());
    let host = SocketAddr::new(host, port);
    let candidate = Candidate::host(host, "udp").map_err(|error| error.to_string())?;
    rtc.add_local_candidate(candidate);

    if stun
        && let Some(mapped) = reflexive_address(&socket)
        && let Ok(candidate) = Candidate::server_reflexive(mapped, host, "udp")
    {
        rtc.add_local_candidate(candidate);
    }

    let answer = rtc
        .sdp_api()
        .accept_offer(offer)
        .map_err(|error| format!("Failed to accept the studio's offer: {error}"))?;
    let answer = serde_json::to_string(&answer).map_err(|error| error.to_string())?;

    Ok((
        Peer {
            rtc,
            socket,
            local: host,
        },
        answer,
    ))
}

fn connect(code: &str) -> Result<Peer, String> {
    let offer = fetch_offer(code)?;
    let host = local_address().ok_or("The phone has no network address")?;
    let (peer, answer) = accept(offer, host, true)?;
    send_answer(code, &answer)?;

    Ok(peer)
}

fn serve(payload: &[u8]) -> Vec<u8> {
    let job: Value = serde_json::from_slice(payload).unwrap_or(Value::Null);
    let mut request = super::dev_relay::relayed_request(&job);
    let response = dev_server::handle(&mut request, &dev_server::pairing_code());

    json!({ "status": response.status, "body": response.body })
        .to_string()
        .into_bytes()
}

#[derive(Default)]
pub struct Outbox {
    queue: VecDeque<(ChannelId, Vec<u8>)>,
}

impl Outbox {
    pub fn push(&mut self, channel: ChannelId, id: u32, payload: &[u8]) {
        self.queue.extend(
            frames(id, payload)
                .into_iter()
                .map(|frame| (channel, frame)),
        );
    }

    pub fn flush(&mut self, rtc: &mut Rtc) {
        while let Some((channel, frame)) = self.queue.front() {
            let Some(mut open) = rtc.channel(*channel) else {
                self.queue.pop_front();
                continue;
            };

            match open.write(true, frame) {
                Ok(true) => {
                    self.queue.pop_front();
                }
                Ok(false) => return,
                Err(error) => {
                    dev_server::append_log(&format!(
                        "Failed to answer studio request on channel {channel:?}: {error}"
                    ));
                    self.queue.pop_front();
                }
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[derive(Default)]
struct Mirror {
    channel: Option<ChannelId>,
    outbox: Outbox,
    next_id: u32,
}

impl Mirror {
    fn open(&mut self, channel: ChannelId) {
        self.channel = Some(channel);

        if !dev_mirror::start() {
            dev_server::append_log("Failed to start the screen mirror: the phone has no encoder");
        }
    }

    fn close(&mut self, channel: ChannelId) {
        if self.channel == Some(channel) {
            self.channel = None;
            dev_mirror::stop();
        }
    }

    fn pump(&mut self, rtc: &mut Rtc) {
        let Some(channel) = self.channel else {
            return;
        };

        self.outbox.flush(rtc);

        if !self.outbox.is_empty() {
            return;
        }

        for message in dev_mirror::take() {
            self.next_id = self.next_id.wrapping_add(1);
            self.outbox.push(channel, self.next_id, &message);
        }

        self.outbox.flush(rtc);
    }

    fn longest_wait(&self) -> Duration {
        if self.channel.is_some() {
            MIRROR_WAIT
        } else {
            LONGEST_WAIT
        }
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        if self.channel.take().is_some() {
            dev_mirror::stop();
        }
    }
}

pub fn run(peer: Peer, keep_going: impl Fn() -> bool) -> Result<(), String> {
    let Peer {
        mut rtc,
        socket,
        local,
    } = peer;
    let mut buffer = vec![0u8; DATAGRAM];
    let mut assembler = Assembler::default();
    let mut outbox = Outbox::default();
    let mut mirror = Mirror::default();
    let mut last_heard = Instant::now();

    while keep_going() && last_heard.elapsed() < IDLE_LIMIT {
        outbox.flush(&mut rtc);
        mirror.pump(&mut rtc);

        let timeout = match rtc.poll_output().map_err(|error| error.to_string())? {
            Output::Timeout(at) => at,
            Output::Transmit(transmit) => {
                let _ = socket.send_to(&transmit.contents, transmit.destination);
                continue;
            }
            Output::Event(Event::IceConnectionStateChange(IceConnectionState::Disconnected)) => {
                return Ok(());
            }
            Output::Event(Event::ChannelOpen(channel, label)) if label == dev_mirror::LABEL => {
                mirror.open(channel);
                continue;
            }
            Output::Event(Event::ChannelOpen(_, _)) => {
                dev_server::append_log("The studio connected over WebRTC");
                continue;
            }
            Output::Event(Event::ChannelClose(channel)) => {
                mirror.close(channel);
                continue;
            }
            Output::Event(Event::ChannelData(data)) if Some(data.id) == mirror.channel => continue,
            Output::Event(Event::ChannelData(data)) => {
                last_heard = Instant::now();

                if let Some((id, payload)) = assembler.push(&data.data) {
                    outbox.push(data.id, id, &serve(&payload));
                }

                continue;
            }
            Output::Event(_) => continue,
        };

        let wait = timeout
            .saturating_duration_since(Instant::now())
            .min(mirror.longest_wait());

        if wait.is_zero() {
            rtc.handle_input(Input::Timeout(Instant::now()))
                .map_err(|error| error.to_string())?;
            continue;
        }

        socket
            .set_read_timeout(Some(wait))
            .map_err(|error| error.to_string())?;

        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => {
                let Ok(contents) = buffer[..length].try_into() else {
                    continue;
                };

                rtc.handle_input(Input::Receive(
                    Instant::now(),
                    Receive {
                        proto: Protocol::Udp,
                        source,
                        destination: local,
                        contents,
                    },
                ))
                .map_err(|error| error.to_string())?;
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                rtc.handle_input(Input::Timeout(Instant::now()))
                    .map_err(|error| error.to_string())?;
            }
            Err(error) => return Err(error.to_string()),
        }
    }

    Ok(())
}

pub fn valid_code(code: &str) -> bool {
    code.len() == CODE_LENGTH && code.bytes().all(|byte| CODE_ALPHABET.contains(&byte))
}

pub fn pair(code: String) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new()
        .name("astral-studio-rtc".to_owned())
        .spawn(move || {
            let outcome = connect(&code)
                .and_then(|peer| run(peer, || GENERATION.load(Ordering::SeqCst) == generation));

            if let Err(error) = outcome {
                dev_server::append_log(&format!("Failed to pair with the studio {code}: {error}"));
            }
        });
}
