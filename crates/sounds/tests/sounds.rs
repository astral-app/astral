use astral_sounds::{Sound, SoundRequest, styles, surprise, wav};

const EVENTS: [&str; 14] = [
    "message1",
    "mute",
    "unmute",
    "deafen",
    "undeafen",
    "ptt_start",
    "ptt_stop",
    "user_join",
    "user_leave",
    "user_moved",
    "disconnect",
    "stream_started",
    "stream_ended",
    "call_ringing",
];

fn length_at(file: &[u8], at: usize) -> usize {
    u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize
}

fn samples(sound: &Sound, event: &str) -> Vec<i16> {
    let file = wav(&SoundRequest {
        sound: sound.clone(),
        event: event.to_owned(),
    })
    .unwrap();

    assert_eq!(&file[..4], b"RIFF");
    assert_eq!(&file[8..16], b"WAVEfmt ");
    assert_eq!(length_at(&file, 4), file.len() - 8);

    let end = 44 + length_at(&file, 40);

    assert!(file[end..].starts_with(b"LIST"));
    assert!(file.ends_with(b"astral\0\0"));

    file[44..end]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| i16::from_le_bytes(*bytes))
        .collect()
}

fn check(sound: &Sound) {
    for event in EVENTS {
        let samples = samples(sound, event);
        let peak = samples
            .iter()
            .map(|sample| sample.unsigned_abs())
            .max()
            .unwrap();
        let seconds = samples.len() as f32 / 32_000.0;

        assert!((20_000..=27_000).contains(&peak), "{event} peaks at {peak}");
        assert!((0.03..6.0).contains(&seconds), "{event} lasts {seconds}");
        assert!(
            samples[0].unsigned_abs() < 500,
            "{event} starts with a click"
        );
        assert!(
            samples.last().unwrap().unsigned_abs() < 500,
            "{event} ends with a click"
        );
    }
}

#[test]
fn every_style_makes_every_sound_of_a_pack() {
    for style in styles() {
        check(&style.sound);
    }
}

#[test]
fn surprises_differ_and_stay_playable() {
    for seed in 0..12 {
        check(&surprise(seed));
    }

    assert_ne!(surprise(1), surprise(2));
    assert_eq!(surprise(7), surprise(7));
}

#[test]
fn a_pack_s_sounds_differ_but_repeat_exactly() {
    let sound = &styles()[0].sound;

    assert_eq!(samples(sound, "mute"), samples(sound, "mute"));
    assert_ne!(samples(sound, "mute"), samples(sound, "unmute"));
    assert!(samples(sound, "call_ringing").len() > 3 * samples(sound, "message1").len());
}

#[test]
fn sliders_past_their_ends_still_make_a_sound() {
    let sound: Sound = serde_json::from_str(
        r#"{"voice":"Retro","tune":"Chord","pitch":9e9,"length":-4,"brightness":50,"echo":7,"slide":-90}"#,
    )
    .unwrap();

    check(&sound);
}

#[test]
fn an_unknown_event_is_an_error() {
    let request = SoundRequest {
        sound: styles().remove(0).sound,
        event: "nope".to_owned(),
    };

    assert_eq!(
        wav(&request).unwrap_err(),
        "Discord has no sound called nope"
    );
}
