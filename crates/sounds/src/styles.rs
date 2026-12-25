use serde::Serialize;

use crate::{Sound, Tune, Voice};

#[derive(Serialize)]
pub struct Style {
    pub name: &'static str,
    pub sound: Sound,
}

const VOICES: [Voice; 5] = [
    Voice::Soft,
    Voice::Bell,
    Voice::Wood,
    Voice::Glass,
    Voice::Retro,
];

const TUNES: [Tune; 5] = [
    Tune::Single,
    Tune::Rise,
    Tune::Fall,
    Tune::Bounce,
    Tune::Chord,
];

fn style(name: &'static str, voice: Voice, tune: Tune, sliders: [f32; 5]) -> Style {
    let [pitch, length, brightness, echo, slide] = sliders;

    Style {
        name,
        sound: Sound {
            voice,
            tune,
            pitch,
            length,
            brightness,
            echo,
            slide,
        },
    }
}

pub fn styles() -> Vec<Style> {
    vec![
        style(
            "Raindrop",
            Voice::Soft,
            Tune::Single,
            [0.6, 0.2, 0.35, 0.35, 0.35],
        ),
        style(
            "Doorbell",
            Voice::Bell,
            Tune::Fall,
            [0.45, 0.6, 0.35, 0.2, 0.0],
        ),
        style(
            "Marimba",
            Voice::Wood,
            Tune::Rise,
            [0.4, 0.55, 0.5, 0.15, 0.0],
        ),
        style(
            "Crystal",
            Voice::Glass,
            Tune::Bounce,
            [0.8, 0.45, 0.4, 0.45, 0.0],
        ),
        style("Cloud", Voice::Soft, Tune::Chord, [0.3, 0.7, 0.3, 0.5, 0.0]),
        style(
            "Pop",
            Voice::Soft,
            Tune::Single,
            [0.35, 0.05, 0.5, 0.0, 0.8],
        ),
        style(
            "Arcade",
            Voice::Retro,
            Tune::Rise,
            [0.55, 0.25, 0.45, 0.1, 0.0],
        ),
    ]
}

struct Dice(u32);

impl Dice {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;

        self.0
    }

    fn within(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * (self.next() >> 8) as f32 / (u32::MAX >> 8) as f32
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.next() as usize % choices.len()]
    }
}

fn hundredths(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

pub fn surprise(seed: u32) -> Sound {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9) | 1);
    let slides = dice.next().is_multiple_of(3);

    Sound {
        voice: dice.pick(&VOICES),
        tune: dice.pick(&TUNES),
        pitch: hundredths(dice.within(0.15, 0.85)),
        length: hundredths(dice.within(0.1, 0.8)),
        brightness: hundredths(dice.within(0.15, 0.65)),
        echo: hundredths(dice.within(0.0, 0.6)),
        slide: if slides {
            hundredths(dice.within(-0.4, 0.8))
        } else {
            0.0
        },
    }
}
