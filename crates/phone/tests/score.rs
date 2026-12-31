use astral_core::app::host::{Bridge, Request};
use astral_core::lua::host::haptics::HapticEvent;
use astral_core::lua::host::score::{CuedSound, Score};
use astral_core::support::playing::Stop;
use astral_phone::{Device, PhoneBridge};
use serde_json::Value;

use crate::fast_clock;

const OWNER: &str = "studio.score";

fn phone() -> PhoneBridge {
    PhoneBridge::new(Device::default(), fast_clock::answer)
}

fn score(id: u64) -> Score {
    let tap = |time: f64| HapticEvent {
        time,
        intensity: 1.0,
        sharpness: 0.5,
        duration: 0.0,
    };

    let sound = |time: f64| CuedSound {
        time,
        volume: 1.0,
        path: format!("/{time}.mp3"),
    };

    Score {
        owner: OWNER.to_owned(),
        id,
        sounds: vec![sound(0.0), sound(5_000.0)],
        vibration: vec![tap(0.0), tap(2_000.0)],
        pictures: Vec::new(),
    }
}

fn kinds(phone: &PhoneBridge) -> Vec<String> {
    phone.play_scores();

    phone
        .take_effects()
        .iter()
        .map(|effect| effect["kind"].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn stop(phone: &PhoneBridge, id: Option<u64>) {
    let stop = Stop {
        owner: OWNER.to_owned(),
        id,
        fades: false,
    };

    phone.request(Request::StopAudio { stop: &stop });
    phone.take_effects();
}

#[test]
fn cues_come_in_order_at_their_simulated_time() {
    let phone = phone();
    phone.request(Request::PlayScore { score: &score(1) });

    assert_eq!(kinds(&phone), ["sound", "haptics"], "both start at once");
    phone.skip(1_000.0);
    assert!(kinds(&phone).is_empty());
    phone.skip(1_000.0);
    assert_eq!(kinds(&phone), ["haptics"]);
    phone.skip(3_000.0);
    phone.play_scores();
    let last: Vec<Value> = phone.take_effects();
    assert_eq!(last.len(), 1);
    assert_eq!(last[0]["path"], "/5000.mp3");
    assert!(phone.next_beat().is_none(), "nothing wakes a phone at rest");
}

#[test]
fn a_stopped_score_leaves_the_others_playing() {
    let phone = phone();
    phone.request(Request::PlayScore { score: &score(1) });
    phone.request(Request::PlayScore { score: &score(2) });
    assert_eq!(kinds(&phone).len(), 4);

    stop(&phone, Some(1));
    phone.skip(2_000.0);
    assert_eq!(kinds(&phone), ["haptics"]);

    stop(&phone, None);
    phone.skip(3_000.0);
    assert!(kinds(&phone).is_empty());
    assert!(phone.next_beat().is_none());
}
