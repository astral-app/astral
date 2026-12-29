const HELLO: i64 = 10;
const HEARTBEAT_ACK: i64 = 11;
const DISPATCH: i64 = 0;
const IDENTIFY: i64 = 2;
const RESUME: i64 = 6;
const SCAN_PREFIX: usize = 160;
const IDENTIFY_GRACE_MS: u64 = 10_000;
const READY_GRACE_MS: u64 = 30_000;
const MIN_SILENCE_MS: u64 = 45_000;
const SUSPENDED_AFTER_MS: u64 = 15_000;
const SILENT_HEARTBEATS_TENTHS: u64 = 25;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Closed,
    Hello,
    Identifying,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    NeverIdentified,
    NoReady,
    Silent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handshake {
    Identify,
    Resume,
}

#[derive(Clone, Debug, Default)]
pub struct Watchdog {
    pub stage: Stage,
    handshake: Option<Handshake>,
    wants_new_session: bool,
    /// Whether a frame of this connection could be read. A compressed gateway answers in frames astral never sees.
    is_heard: bool,
    heartbeat_ms: u64,
    stage_since: u64,
    last_inbound: u64,
    last_poll: u64,
}

fn prefix(frame: &[u8]) -> &[u8] {
    &frame[..frame.len().min(SCAN_PREFIX)]
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn number_after(haystack: &[u8], key: &[u8]) -> Option<i64> {
    let start = find(haystack, key)? + key.len();
    let digits: String = haystack[start..]
        .iter()
        .skip_while(|byte| byte.is_ascii_whitespace())
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'-')
        .map(|byte| char::from(*byte))
        .collect();

    digits.parse().ok()
}

pub fn opcode(frame: &[u8]) -> Option<i64> {
    number_after(prefix(frame), b"\"op\":").or_else(|| {
        number_after(
            &frame[frame.len().saturating_sub(SCAN_PREFIX)..],
            b"\"op\":",
        )
    })
}

fn dispatch_named(frame: &[u8], name: &[u8]) -> bool {
    let mut quoted = b"\"t\":\"".to_vec();
    quoted.extend_from_slice(name);
    quoted.push(b'"');
    find(prefix(frame), &quoted).is_some()
}

impl Watchdog {
    pub const fn new() -> Watchdog {
        Watchdog {
            stage: Stage::Closed,
            handshake: None,
            wants_new_session: false,
            is_heard: false,
            heartbeat_ms: 0,
            stage_since: 0,
            last_inbound: 0,
            last_poll: 0,
        }
    }

    fn enter(&mut self, stage: Stage, now_ms: u64) {
        self.stage = stage;
        self.stage_since = now_ms;
    }

    pub fn inbound(&mut self, frame: &[u8], now_ms: u64) {
        self.last_inbound = now_ms;
        self.is_heard = true;

        match opcode(frame) {
            Some(HELLO) => {
                self.heartbeat_ms = number_after(frame, b"\"heartbeat_interval\":")
                    .and_then(|interval| u64::try_from(interval).ok())
                    .unwrap_or_default();
                if self.stage == Stage::Identifying {
                    self.stage_since = now_ms;
                } else {
                    self.enter(Stage::Hello, now_ms);
                }
            }
            Some(DISPATCH)
                if matches!(self.stage, Stage::Hello | Stage::Identifying)
                    && (dispatch_named(frame, b"READY") || dispatch_named(frame, b"RESUMED")) =>
            {
                self.enter(Stage::Live, now_ms);
            }
            Some(DISPATCH | HEARTBEAT_ACK) if self.stage == Stage::Closed => {
                self.enter(Stage::Live, now_ms);
            }
            _ => {}
        }
    }

    pub fn outbound(&mut self, frame: &[u8], now_ms: u64) {
        let handshake = match opcode(frame) {
            Some(IDENTIFY) => Handshake::Identify,
            Some(RESUME) => Handshake::Resume,
            _ => return,
        };

        self.is_heard = self.stage == Stage::Hello;
        self.handshake = Some(handshake);
        self.enter(Stage::Identifying, now_ms);
    }

    pub fn request_new_session(&mut self) {
        self.wants_new_session = true;
        self.handshake = None;
    }

    pub fn take_invalid_session(&mut self) -> bool {
        let Some(handshake) = self.handshake.filter(|_| self.wants_new_session) else {
            return false;
        };

        self.wants_new_session = false;
        handshake == Handshake::Resume
    }

    pub fn foregrounded(&mut self, now_ms: u64) {
        self.last_inbound = now_ms;

        if matches!(self.stage, Stage::Hello | Stage::Identifying) {
            self.stage_since = now_ms;
        }
    }

    pub fn poll(&mut self, now_ms: u64) -> Option<Stall> {
        let suspended = now_ms.saturating_sub(self.last_poll) > SUSPENDED_AFTER_MS;
        self.last_poll = now_ms;

        if suspended {
            self.foregrounded(now_ms);
        }

        self.check(now_ms)
    }

    pub fn restarted(&mut self) {
        self.stage = Stage::Closed;
    }

    fn silence_allowed(&self) -> u64 {
        (self.heartbeat_ms * SILENT_HEARTBEATS_TENTHS / 10).max(MIN_SILENCE_MS)
    }

    pub fn check(&self, now_ms: u64) -> Option<Stall> {
        let in_stage = now_ms.saturating_sub(self.stage_since);

        match self.stage {
            Stage::Closed => None,
            Stage::Identifying if !self.is_heard => None,
            Stage::Hello => (in_stage > IDENTIFY_GRACE_MS).then_some(Stall::NeverIdentified),
            Stage::Identifying => (in_stage > READY_GRACE_MS).then_some(Stall::NoReady),
            Stage::Live => (now_ms.saturating_sub(self.last_inbound) > self.silence_allowed())
                .then_some(Stall::Silent),
        }
    }
}
