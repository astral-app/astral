use serde::Serialize;

use crate::synth::{self, Note, Score};
use crate::{Voice, wav};

pub const MAX_NOTES: usize = 32;

const SECOND: f64 = 1_000.0;
const LAST_START: f64 = 10_000.0;
const HIGHEST_PITCH: f64 = 127.0;
const LENGTHS: core::ops::RangeInclusive<f64> = 40.0..=2_000.0;
const RINGS_PER_LENGTH: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PhraseNote {
    pub time: f64,
    pub pitch: f64,
    pub strength: f64,
    pub voice: Voice,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Phrase {
    pub notes: Vec<PhraseNote>,
    pub length: f64,
    pub brightness: f64,
    pub echo: f64,
}

fn within(value: f64, highest: f64, name: &str) -> Result<(), String> {
    if (0.0..=highest).contains(&value) {
        Ok(())
    } else {
        Err(format!("{name} is 0 to {highest}"))
    }
}

impl PhraseNote {
    fn check(&self) -> Result<(), String> {
        within(self.time, LAST_START, "time")?;
        within(self.pitch, HIGHEST_PITCH, "pitch")?;
        within(self.strength, 1.0, "strength")
    }

    fn note(&self) -> Note {
        Note {
            start: (self.time / SECOND) as f32,
            pitch: self.pitch as f32,
            level: self.strength as f32,
            voice: self.voice,
        }
    }
}

impl Phrase {
    /// Tells what about the phrase cannot be played.
    pub fn check(&self) -> Result<(), String> {
        if self.notes.is_empty() || self.notes.len() > MAX_NOTES {
            return Err(format!("give between 1 and {MAX_NOTES} notes"));
        }

        if !LENGTHS.contains(&self.length) {
            return Err(format!(
                "length is {} to {} milliseconds",
                LENGTHS.start(),
                LENGTHS.end()
            ));
        }

        within(self.brightness, 1.0, "brightness")?;
        within(self.echo, 1.0, "echo")?;

        for (index, note) in self.notes.iter().enumerate() {
            note.check()
                .map_err(|problem| format!("note {}: {problem}", index + 1))?;
        }

        Ok(())
    }

    /// Writes the phrase as a sound file, which is the same on every phone and in the studio.
    pub fn wav(&self) -> Result<Vec<u8>, String> {
        self.check()?;

        let loudest = self
            .notes
            .iter()
            .fold(0.0_f64, |loudest, note| loudest.max(note.strength));

        Ok(wav::file(&synth::samples(&Score {
            notes: self.notes.iter().map(PhraseNote::note).collect(),
            ring: (self.length / SECOND / RINGS_PER_LENGTH) as f32,
            brightness: self.brightness as f32,
            echo: self.echo as f32,
            slide: 0.0,
            loudest: loudest as f32,
        })))
    }
}
