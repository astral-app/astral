use astral_sounds::{Phrase, PhraseNote, Voice};

const HEADER: usize = 44;
const ENDING: usize = 24;
const SECOND: usize = 32_000;
const PITCHES: [f64; 4] = [60.0, 64.0, 67.0, 72.0];

fn note(time: f64, pitch: f64, strength: f64, voice: Voice) -> PhraseNote {
    PhraseNote {
        time,
        pitch,
        strength,
        voice,
    }
}

fn phrase(notes: Vec<PhraseNote>) -> Phrase {
    Phrase {
        notes,
        length: 600.0,
        brightness: 0.4,
        echo: 0.0,
    }
}

fn samples(phrase: &Phrase) -> Vec<i16> {
    let file = phrase.wav().expect("a sound file");

    file[HEADER..file.len() - ENDING]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|bytes| i16::from_le_bytes(*bytes))
        .collect()
}

fn peak(samples: &[i16]) -> u16 {
    samples
        .iter()
        .map(|sample| sample.unsigned_abs())
        .max()
        .unwrap_or_default()
}

fn crossings(samples: &[i16]) -> usize {
    samples
        .windows(2)
        .filter(|pair| pair[0] < 0 && pair[1] >= 0)
        .count()
}

#[test]
fn a_phrase_starts_each_note_at_its_time() {
    let single = samples(&phrase(vec![note(0.0, 69.0, 1.0, Voice::Soft)]));
    let later = samples(&phrase(vec![note(1_000.0, 69.0, 1.0, Voice::Soft)]));

    assert_eq!(later.len(), single.len() + SECOND);
    assert_eq!(peak(&later[..SECOND]), 0);
    assert_eq!(later[SECOND..], single);
}

#[test]
fn pitch_and_strength_are_heard() {
    let tone =
        |pitch: f64, strength: f64| samples(&phrase(vec![note(0.0, pitch, strength, Voice::Soft)]));

    let heard = crossings(&tone(69.0, 1.0)[..SECOND / 10]);

    assert!(
        (43..=45).contains(&heard),
        "440 Hz crosses zero {heard} times in 0.1 s"
    );
    assert!(crossings(&tone(81.0, 1.0)[..SECOND / 10]) > heard + 40);

    let (loud, quiet) = (peak(&tone(69.0, 1.0)), peak(&tone(69.0, 0.5)));

    assert!(
        quiet.abs_diff(loud / 2) < 5,
        "{quiet} is not half of {loud}"
    );
}

#[test]
fn every_voice_sounds_different_and_repeats_exactly() {
    let voices = ["soft", "bell", "wood", "glass", "retro"].map(|name| {
        let voice = Voice::named(name).expect("a voice");
        let chord = phrase(PITCHES.map(|pitch| note(0.0, pitch, 0.8, voice)).to_vec());

        assert_eq!(chord.wav(), chord.wav());

        samples(&chord)
    });

    for (index, voice) in voices.iter().enumerate() {
        assert!(peak(voice) > 15_000);
        assert!(voices[index + 1..].iter().all(|other| other != voice));
    }

    assert_eq!(Voice::named("tuba"), None);
}

#[test]
fn a_phrase_that_cannot_be_played_says_why() {
    let problem = |phrase: Phrase| phrase.wav().expect_err("a problem");
    let fine = note(0.0, 60.0, 1.0, Voice::Bell);

    assert_eq!(problem(phrase(Vec::new())), "give between 1 and 32 notes");
    assert_eq!(
        problem(phrase(vec![fine; 33])),
        "give between 1 and 32 notes"
    );
    assert_eq!(
        problem(phrase(vec![
            fine,
            PhraseNote {
                pitch: 128.0,
                ..fine
            }
        ])),
        "note 2: pitch is 0 to 127"
    );
    assert_eq!(
        problem(phrase(vec![PhraseNote {
            time: f64::NAN,
            ..fine
        }])),
        "note 1: time is 0 to 10000"
    );
    assert_eq!(
        problem(Phrase {
            length: 3_000.0,
            ..phrase(vec![fine])
        }),
        "length is 40 to 2000 milliseconds"
    );
}
