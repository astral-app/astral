use core::f32::consts::{PI, TAU};

use crate::voice::{Partial, Voice};

pub const RATE: usize = 32_000;

const SECOND: f32 = RATE as f32;
const ATTACK: f32 = 0.004;
const SLIDE_TIME: f32 = 0.05;
const SETTLED: f32 = 0.0005;
const HIGHEST: f32 = SECOND * 0.45;
const SILENT_AFTER: f32 = 6.0;
const ECHO_DELAYS: [f32; 2] = [0.091, 0.137];
const ECHO_REPEATS: f32 = 5.0;
const LOUDEST_ECHO: f32 = 0.5;
const PEAK: f32 = 0.8;
const FADE: f32 = 0.02;
const CUBIC: f32 = -1.0 / 6.0;
const QUINTIC: f32 = 1.0 / 120.0;
const SEPTIC: f32 = -1.0 / 5_040.0;
const NONIC: f32 = 1.0 / 362_880.0;
const CONCERT_NOTE: f32 = 69.0;
const CONCERT_HERTZ: f32 = 440.0;

pub struct Note {
    pub start: f32,
    pub pitch: f32,
    pub level: f32,
    pub voice: Voice,
}

pub struct Score {
    pub notes: Vec<Note>,
    pub ring: f32,
    pub brightness: f32,
    pub echo: f32,
    pub slide: f32,
    pub loudest: f32,
}

fn hertz(note: f32) -> f32 {
    CONCERT_HERTZ * ((note - CONCERT_NOTE) / 12.0).exp2()
}

fn wave(phase: f32) -> f32 {
    let half = phase - PI;
    let angle = half.abs().min(PI - half.abs());
    let square = angle * angle;
    let height =
        angle * (1.0 + square * (CUBIC + square * (QUINTIC + square * (SEPTIC + square * NONIC))));

    -height.copysign(half)
}

fn index(seconds: f32) -> usize {
    (seconds * SECOND) as usize
}

fn loudness(partial: Partial, order: usize, brightness: f32) -> f32 {
    partial.level * (0.15 + 1.1 * brightness).powi(order as i32)
}

fn falloff(time: f32) -> f32 {
    (-1.0 / (time * SECOND)).exp()
}

fn add_partial(out: &mut [f32], score: &Score, note: &Note, partial: Partial, level: f32) {
    let ring = score.ring * partial.ring;
    let settled = hertz(note.pitch) * partial.ratio * TAU / SECOND;

    if settled > HIGHEST * TAU / SECOND {
        return;
    }

    let fades = falloff(ring);
    let settles = falloff(SLIDE_TIME);
    let rise = 1.0 / (ATTACK * SECOND);
    let mut bend = -score.slide;
    let mut loudness = level;
    let mut attack = 0.0_f32;
    let mut phase = 0.0_f32;

    for sample in out.iter_mut().take(index(ring * SILENT_AFTER)) {
        *sample += wave(phase) * loudness * attack;

        phase += if bend.abs() > SETTLED {
            settled * bend.exp2()
        } else {
            settled
        };

        if phase > TAU {
            phase -= TAU;
        }

        attack = (attack + rise).min(1.0);
        loudness *= fades;
        bend *= settles;
    }
}

fn add_echo(out: &mut [f32], echo: f32) {
    for delay in ECHO_DELAYS.map(index) {
        for at in delay..out.len() {
            out[at] += out[at - delay] * echo * LOUDEST_ECHO;
        }
    }
}

fn level(out: &mut [f32], loudest: f32) {
    let peak = out
        .iter()
        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    let fade = index(FADE);
    let length = out.len();

    for (at, sample) in out.iter_mut().enumerate() {
        let ending = ((length - at) as f32 / fade as f32).min(1.0);

        *sample *= PEAK * loudest / peak.max(f32::MIN_POSITIVE) * ending;
    }
}

pub fn samples(score: &Score) -> Vec<f32> {
    let last = score
        .notes
        .iter()
        .fold(0.0_f32, |last, note| last.max(note.start));
    let tail = score.echo * ECHO_DELAYS[1] * ECHO_REPEATS;
    let mut out = vec![0.0; index(last + score.ring * SILENT_AFTER + tail)];

    for note in &score.notes {
        for (order, partial) in note.voice.partials().iter().enumerate() {
            let level = note.level * loudness(*partial, order, score.brightness);

            add_partial(&mut out[index(note.start)..], score, note, *partial, level);
        }
    }

    add_echo(&mut out, score.echo);
    level(&mut out, score.loudest);

    out
}
