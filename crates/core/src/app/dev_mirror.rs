use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub const LABEL: &str = "astral-mirror";
pub const FRAMES_PER_SECOND: u32 = 15;
pub const BITS_PER_SECOND: u32 = 2_000_000;
pub const LONGEST_SIDE: u32 = 960;

const KIND_CONFIG: u8 = 0;
const KIND_FRAME: u8 = 1;
const MAX_QUEUED: usize = 30;
const NAL_TYPE_MASK: u8 = 0x1f;
const NAL_IDR: u8 = 5;
const NAL_SPS: u8 = 7;
const NAL_PPS: u8 = 8;
const AVCC_VERSION: u8 = 1;
const AVCC_LENGTH_SIZE: u8 = 0xff;
const AVCC_ONE_SPS: u8 = 0xe1;

static RUNNING: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<State> = Mutex::new(State::new());

struct State {
    queue: VecDeque<Vec<u8>>,
    config: Option<Vec<u8>>,
    sps: Vec<u8>,
    pps: Vec<u8>,
    size: (u16, u16),
    skipping_until_key: bool,
}

impl State {
    const fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            config: None,
            sps: Vec::new(),
            pps: Vec::new(),
            size: (0, 0),
            skipping_until_key: false,
        }
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn scaled_size_within(width: u32, height: u32, longest_side: u32) -> (u32, u32) {
    let longest = width.max(height).max(1);
    let scale = f64::from(longest_side.min(longest)) / f64::from(longest);
    let even = |side: u32| ((f64::from(side) * scale) as u32 / 2 * 2).max(2);

    (even(width), even(height))
}

pub fn avc_config(sps: &[u8], pps: &[u8]) -> Option<Vec<u8>> {
    if sps.len() < 4 || pps.is_empty() {
        return None;
    }

    let mut config = vec![
        AVCC_VERSION,
        sps[1],
        sps[2],
        sps[3],
        AVCC_LENGTH_SIZE,
        AVCC_ONE_SPS,
    ];
    config.extend_from_slice(&u16::try_from(sps.len()).ok()?.to_be_bytes());
    config.extend_from_slice(sps);
    config.push(1);
    config.extend_from_slice(&u16::try_from(pps.len()).ok()?.to_be_bytes());
    config.extend_from_slice(pps);

    Some(config)
}

pub fn codec_of(sps: &[u8]) -> Option<String> {
    let profile = sps.get(1..4)?;

    Some(format!(
        "avc1.{:02x}{:02x}{:02x}",
        profile[0], profile[1], profile[2]
    ))
}

pub fn nal_units(annex_b: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut index = 0;

    while index + 3 <= annex_b.len() {
        if annex_b[index] == 0 && annex_b[index + 1] == 0 && annex_b[index + 2] == 1 {
            starts.push(index + 3);
            index += 3;
        } else {
            index += 1;
        }
    }

    starts
        .iter()
        .enumerate()
        .map(|(position, &start)| {
            let Some(next) = starts.get(position + 1) else {
                return &annex_b[start..];
            };

            let mut end = next - 3;

            while end > start && annex_b[end - 1] == 0 {
                end -= 1;
            }

            &annex_b[start..end]
        })
        .filter(|unit| !unit.is_empty())
        .collect()
}

pub fn length_prefixed(units: &[&[u8]]) -> Vec<u8> {
    let mut sample = Vec::new();

    for unit in units {
        sample.extend_from_slice(&u32::try_from(unit.len()).unwrap_or(u32::MAX).to_be_bytes());
        sample.extend_from_slice(unit);
    }

    sample
}

pub fn config_message(config: &[u8], width: u16, height: u16, codec: &str) -> Vec<u8> {
    let mut message = vec![KIND_CONFIG];
    message.extend_from_slice(&width.to_be_bytes());
    message.extend_from_slice(&height.to_be_bytes());
    message.push(u8::try_from(codec.len()).unwrap_or(u8::MAX));
    message.extend_from_slice(codec.as_bytes());
    message.extend_from_slice(config);
    message
}

pub fn frame_message(sample: &[u8], key: bool, timestamp_us: u64) -> Vec<u8> {
    let mut message = vec![KIND_FRAME, u8::from(key)];
    message.extend_from_slice(&timestamp_us.to_be_bytes());
    message.extend_from_slice(sample);
    message
}

fn enqueue(message: Vec<u8>, key: bool) {
    let mut state = state();

    if key {
        state.queue.retain(|queued| queued[0] == KIND_CONFIG);
        state.skipping_until_key = false;
    } else if state.skipping_until_key || state.queue.len() >= MAX_QUEUED {
        state.skipping_until_key = true;
        return;
    }

    state.queue.push_back(message);
}

pub fn set_parameters(sps: &[u8], pps: &[u8], width: u16, height: u16) {
    let Some(config) = avc_config(sps, pps) else {
        return;
    };

    let codec = codec_of(sps).unwrap_or_default();
    let message = config_message(&config, width, height, &codec);
    let mut state = state();

    if state.config.as_deref() == Some(message.as_slice()) {
        return;
    }

    state.config = Some(message.clone());
    state.sps = sps.to_vec();
    state.pps = pps.to_vec();
    state.size = (width, height);
    state.queue.push_back(message);
}

pub fn push_sample(sample: &[u8], key: bool, timestamp_us: u64) {
    if RUNNING.load(Ordering::SeqCst) {
        enqueue(frame_message(sample, key, timestamp_us), key);
    }
}

pub fn push_annex_b(annex_b: &[u8], timestamp_us: u64, width: u16, height: u16) {
    let units = nal_units(annex_b);
    let kind = |unit: &&[u8]| unit[0] & NAL_TYPE_MASK;
    let sps = units.iter().find(|unit| kind(unit) == NAL_SPS);
    let pps = units.iter().find(|unit| kind(unit) == NAL_PPS);

    if let (Some(sps), Some(pps)) = (sps, pps) {
        set_parameters(sps, pps, width, height);
    }

    let pictures: Vec<&[u8]> = units
        .iter()
        .copied()
        .filter(|unit| !matches!(unit[0] & NAL_TYPE_MASK, NAL_SPS | NAL_PPS))
        .collect();

    if pictures.is_empty() {
        return;
    }

    let key = pictures
        .iter()
        .any(|unit| unit[0] & NAL_TYPE_MASK == NAL_IDR);
    push_sample(&length_prefixed(&pictures), key, timestamp_us);
}

pub fn take() -> Vec<Vec<u8>> {
    state().queue.drain(..).collect()
}

pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

pub fn start() -> bool {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return true;
    }

    {
        let mut state = state();
        state.queue.clear();
        state.skipping_until_key = true;
        let config = state.config.clone();
        state.queue.extend(config);
    }

    let started = super::host::request(super::host::Request::MirrorStart {
        frames_per_second: FRAMES_PER_SECOND,
        bits_per_second: BITS_PER_SECOND,
        longest_side: LONGEST_SIDE,
    })
    .flag();

    if !started {
        RUNNING.store(false, Ordering::SeqCst);
    }

    started
}

pub fn stop() {
    if RUNNING.swap(false, Ordering::SeqCst) {
        super::host::request(super::host::Request::MirrorStop);
        let mut state = state();
        state.queue.clear();
        state.config = None;
    }
}
