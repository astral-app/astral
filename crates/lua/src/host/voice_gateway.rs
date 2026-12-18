use serde_json::Value;

use crate::enums::Event;
use crate::host::outgoing::{Outcome, has_subscribers, run_event_subscribers};

const IDENTIFY: i64 = 0;
const RESUME: i64 = 7;

fn frame_of(message: &[u8]) -> Option<(Value, i64)> {
    let frame: Value = serde_json::from_slice(message)
        .ok()
        .filter(Value::is_object)?;
    let op = frame.get("op").and_then(Value::as_i64)?;

    Some((frame, op))
}

fn replaced(mut frame: Value, data: Value) -> String {
    frame["d"] = data;
    frame.to_string()
}

pub fn process_outgoing(message: &[u8]) -> Option<String> {
    let (frame, op) = frame_of(message)?;
    let data = frame.get("d").cloned().unwrap_or(Value::Null);
    crate::host::voice::observe_voice(op, &data, true);

    if !has_subscribers(Event::VoiceGatewaySend) {
        return None;
    }

    if matches!(op, IDENTIFY | RESUME) {
        return None;
    }

    match run_event_subscribers(Event::VoiceGatewaySend, op, data) {
        Outcome::Keep => None,
        Outcome::Drop => Some(String::new()),
        Outcome::Replace(data) => Some(replaced(frame, data)),
    }
}

pub fn process_incoming(message: &[u8]) -> Option<String> {
    let (frame, op) = frame_of(message)?;
    let data = frame.get("d").cloned().unwrap_or(Value::Null);
    crate::host::voice::observe_voice(op, &data, false);

    if !has_subscribers(Event::VoiceGatewayReceive) {
        return None;
    }

    match run_event_subscribers(Event::VoiceGatewayReceive, op, data) {
        Outcome::Keep | Outcome::Drop => None,
        Outcome::Replace(data) => Some(replaced(frame, data)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_pass_through_without_subscribers() {
        let select = br#"{"op":1,"d":{"protocol":"udp","codecs":[]}}"#;
        assert_eq!(process_outgoing(select), None);
        assert_eq!(
            process_incoming(br#"{"op":4,"d":{"video_codec":"H264"}}"#),
            None
        );
        assert_eq!(process_outgoing(b"not json"), None);
    }

    #[test]
    fn a_replaced_frame_keeps_its_envelope() {
        let frame = serde_json::json!({"op": 1, "d": {"codecs": []}, "seq": 3});
        let changed = replaced(frame, serde_json::json!({"codecs": [{"name": "AV1"}]}));
        let parsed: Value = serde_json::from_str(&changed).unwrap();
        assert_eq!(parsed["seq"], 3);
        assert_eq!(parsed["d"]["codecs"][0]["name"], "AV1");
    }
}
