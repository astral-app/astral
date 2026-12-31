use crate::synth::{Note, Score};
use crate::{Sound, Tune};

const LOWEST_NOTE: f32 = 60.0;
const PITCH_RANGE: f32 = 30.0;
const SHORTEST_RING: f32 = 0.06;
const RING_RANGE: f32 = 0.34;
const STEP: f32 = 0.09;
const RINGS: usize = 2;
const RING_PAUSE: f32 = 1.4;

struct Phrase {
    steps: &'static [f32],
    length: f32,
}

const fn phrase(steps: &'static [f32], length: f32) -> Phrase {
    Phrase { steps, length }
}

fn steps(tune: Tune) -> &'static [f32] {
    match tune {
        Tune::Single | Tune::Chord => &[0.0],
        Tune::Rise => &[0.0, 7.0],
        Tune::Fall => &[7.0, 0.0],
        Tune::Bounce => &[0.0, 7.0, 4.0],
    }
}

fn phrase_of(tune: Tune, event: &str) -> Option<Phrase> {
    Some(match event {
        "message1" => phrase(steps(tune), 1.0),
        "mute" => phrase(&[0.0, -5.0], 0.6),
        "unmute" => phrase(&[-5.0, 0.0], 0.6),
        "deafen" => phrase(&[0.0, -5.0, -8.0], 0.6),
        "undeafen" => phrase(&[-8.0, -5.0, 0.0], 0.6),
        "ptt_start" => phrase(&[4.0], 0.3),
        "ptt_stop" => phrase(&[-3.0], 0.3),
        "user_join" => phrase(&[0.0, 7.0], 0.9),
        "user_leave" => phrase(&[7.0, 0.0], 0.9),
        "user_moved" => phrase(&[0.0, 4.0, 0.0], 0.8),
        "disconnect" => phrase(&[4.0, 0.0, -8.0], 1.1),
        "stream_started" => phrase(&[0.0, 4.0, 7.0], 1.0),
        "stream_ended" => phrase(&[7.0, 4.0, 0.0], 1.0),
        "call_ringing" => phrase(&[0.0, 4.0, 7.0, 12.0, 7.0, 12.0], 1.3),
        _ => return None,
    })
}

fn chord(tune: Tune) -> &'static [(f32, f32)] {
    if tune == Tune::Chord {
        &[(0.0, 1.0), (4.0, 0.7), (7.0, 0.7)]
    } else {
        &[(0.0, 1.0)]
    }
}

pub fn score(sound: &Sound, event: &str) -> Option<Score> {
    let phrase = phrase_of(sound.tune, event)?;
    let base = LOWEST_NOTE + sound.pitch * PITCH_RANGE;
    let ring = (SHORTEST_RING + sound.length * RING_RANGE) * phrase.length;
    let repeats = if event == "call_ringing" { RINGS } else { 1 };
    let mut notes = Vec::new();

    for repeat in 0..repeats {
        for (index, step) in phrase.steps.iter().enumerate() {
            let start = repeat as f32 * RING_PAUSE + index as f32 * STEP;

            notes.extend(chord(sound.tune).iter().map(|(above, level)| Note {
                start,
                pitch: base + step + above,
                level: *level,
                voice: sound.voice,
            }));
        }
    }

    Some(Score {
        notes,
        ring,
        brightness: sound.brightness,
        echo: sound.echo,
        slide: sound.slide,
        loudest: 1.0,
    })
}
