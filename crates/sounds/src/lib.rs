mod event;
mod phrase;
mod styles;
mod synth;
mod voice;
mod wav;

use serde::{Deserialize, Serialize};

pub use phrase::{MAX_NOTES, Phrase, PhraseNote};
pub use styles::{Style, styles, surprise};
pub use voice::Voice;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub enum Tune {
    Single,
    Rise,
    Fall,
    Bounce,
    Chord,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Sound {
    pub voice: Voice,
    pub tune: Tune,
    pub pitch: f32,
    pub length: f32,
    pub brightness: f32,
    pub echo: f32,
    pub slide: f32,
}

#[derive(Deserialize)]
pub struct SoundRequest {
    pub sound: Sound,
    pub event: String,
}

impl Sound {
    fn tidied(&self) -> Self {
        Self {
            pitch: self.pitch.clamp(0.0, 1.0),
            length: self.length.clamp(0.0, 1.0),
            brightness: self.brightness.clamp(0.0, 1.0),
            echo: self.echo.clamp(0.0, 1.0),
            slide: self.slide.clamp(-1.0, 1.0),
            ..self.clone()
        }
    }
}

pub fn wav(request: &SoundRequest) -> Result<Vec<u8>, String> {
    let score = event::score(&request.sound.tidied(), &request.event)
        .ok_or_else(|| format!("Discord has no sound called {}", request.event))?;

    Ok(wav::file(&synth::samples(&score)))
}
