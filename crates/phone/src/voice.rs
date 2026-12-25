use serde_json::{Value, json};

use crate::simulator::Simulator;

const SSRC_BASE: u64 = 4000;
const SELECT_PROTOCOL: i64 = 1;
const SESSION_DESCRIPTION: i64 = 4;
const SPEAKING: i64 = 5;

fn ssrc_of(user: &str) -> u64 {
    SSRC_BASE + user.bytes().map(u64::from).sum::<u64>()
}

fn codecs() -> Value {
    json!([
        { "name": "opus", "type": "audio", "priority": 1000, "payload_type": 120 },
        { "name": "AV1", "type": "video", "priority": 1000, "payload_type": 101, "rtx_payload_type": 102, "encode": false, "decode": true },
        { "name": "H265", "type": "video", "priority": 2000, "payload_type": 103, "rtx_payload_type": 104, "encode": true, "decode": true },
        { "name": "H264", "type": "video", "priority": 3000, "payload_type": 105, "rtx_payload_type": 106, "encode": true, "decode": true },
        { "name": "VP8", "type": "video", "priority": 4000, "payload_type": 107, "rtx_payload_type": 108, "encode": true, "decode": true },
        { "name": "VP9", "type": "video", "priority": 5000, "payload_type": 109, "rtx_payload_type": 110, "encode": true, "decode": true }
    ])
}

fn chosen_video(select: &Value) -> String {
    select["d"]["codecs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|codec| codec["type"] == "video" && codec["encode"] != false)
        .min_by_key(|codec| codec["priority"].as_i64().unwrap_or(i64::MAX))
        .and_then(|codec| codec["name"].as_str())
        .unwrap_or("H264")
        .to_owned()
}

fn sent(original: Value) -> Option<Value> {
    match astral_core::app::process_outgoing_voice_gateway(&original.to_string()) {
        None => Some(original),
        Some(replaced) if replaced.is_empty() => None,
        Some(replaced) => serde_json::from_str(&replaced).ok(),
    }
}

impl Simulator {
    fn tell_voice(&mut self, line: String) {
        self.effects
            .push(json!({ "kind": "simulated", "line": line }));
    }

    fn receive_voice(&mut self, frame: &Value) {
        let replaced = astral_core::app::process_voice_gateway_message(&frame.to_string());
        let op = frame["op"].as_i64().unwrap_or_default();

        if replaced.is_some() {
            self.tell_voice(format!("voice gateway: an addon changed received op {op}"));
        }
    }

    fn connect_voice(&mut self, connection: &str) {
        let select = json!({
            "op": SELECT_PROTOCOL,
            "d": {
                "protocol": "udp",
                "data": { "address": "203.0.113.7", "port": 50000, "mode": "aead_aes256_gcm_rtpsize" },
                "codecs": codecs(),
            },
        });

        let Some(select) = sent(select) else {
            self.tell_voice(format!(
                "voice gateway ({connection}): an addon dropped select protocol"
            ));
            return;
        };

        let video = chosen_video(&select);
        let order: Vec<&str> = select["d"]["codecs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|codec| codec["name"].as_str())
            .collect();

        self.tell_voice(format!(
            "voice gateway ({connection}): sent select protocol with {}; the server picked {video}",
            order.join(", ")
        ));
        self.receive_voice(&json!({
            "op": SESSION_DESCRIPTION,
            "d": {
                "mode": "aead_aes256_gcm_rtpsize",
                "audio_codec": "opus",
                "video_codec": video,
                "secret_key": vec![0; 32],
            },
        }));
    }

    pub(crate) fn receive_speaking(&mut self, user: &str, is_speaking: bool) {
        self.receive_voice(&json!({
            "op": SPEAKING,
            "d": { "user_id": user, "ssrc": ssrc_of(user), "speaking": i32::from(is_speaking) },
        }));
    }

    pub(crate) fn voice_frames(&mut self, command: &Value, user: &str) {
        match command["kind"].as_str() {
            Some("speak") => {
                let speaking = command["speaking"].as_bool().unwrap_or_default();
                self.speak(user, speaking);
                self.receive_speaking(user, speaking);
            }
            Some("voice")
                if user == self.server.me
                    && command["voice"]
                        .as_str()
                        .is_some_and(|voice| !voice.is_empty()) =>
            {
                self.connect_voice("call");

                if command["stream"] == true {
                    self.connect_voice("Go Live");
                }
            }
            _ => {}
        }
    }
}
