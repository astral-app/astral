use crate::ink;
use crate::message::{MEDIA_WIDTH, picture};
use crate::node::{Node, node};
use crate::snapshot::{Message, Voice};
use crate::text::{Writing, label};

/// Discord names every voice message's buttons alike, so the message they belong to stands in their key.
pub const PLAY: &str = "voice-message-play";
pub const SPEED: &str = "voice-speed";
pub const VOICE_KEY: &str = "voice:";
const USUAL_SPEED: f64 = 1.0;
const BUTTON: f64 = 32.0;
const PLAY_ICON: f64 = 18.0;
const BAR: f64 = 2.0;
const PITCH: f64 = 6.0;
const TALLEST: f64 = 24.0;
const SHORTEST: f64 = 2.0;
const FEWEST_BARS: usize = 5;
const MOST_BARS: usize = 32;
const FULL_LENGTH_SECONDS: f64 = 30.0;
const ROUND: f64 = 9999.0;

pub fn bar_count(seconds: f64) -> usize {
    let share = (seconds / FULL_LENGTH_SECONDS).clamp(0.0, 1.0);

    ((share * MOST_BARS as f64).round() as usize).max(FEWEST_BARS)
}

fn loudness(levels: &[u8], bar: usize, bars: usize) -> f64 {
    let start = bar * levels.len() / bars;
    let end = ((bar + 1) * levels.len() / bars).max(start + 1);
    let loudest = levels
        .get(start..end.min(levels.len()))
        .into_iter()
        .flatten()
        .max();

    f64::from(loudest.copied().unwrap_or_default()) / f64::from(u8::MAX)
}

fn wave(voice: &Voice, played: f64) -> Node {
    let bars = bar_count(voice.seconds);
    let filled = (played * bars as f64).round() as usize;

    let bar = |place: usize| {
        node("view")
            .set("width", BAR)
            .set(
                "height",
                (loudness(&voice.levels, place, bars) * TALLEST)
                    .max(SHORTEST)
                    .round(),
            )
            .set("radius", BAR / 2.0)
            .set(
                "background",
                if place < filled {
                    ink::PRIMARY
                } else {
                    ink::MUTED
                },
            )
    };

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", PITCH - BAR)
        .set("height", TALLEST)
        .set("accessibilityHidden", true)
        .all((0..bars).map(bar))
}

fn clock(seconds: f64) -> String {
    let whole = seconds.round() as u64;

    format!("{}:{:02}", whole / 60, whole % 60)
}

fn speed(times: f64) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("padding", [8.0, 0.0, 8.0, 0.0])
        .set("height", 24.0)
        .set("radius", ROUND)
        .set("background", ink::SELECTED)
        .set("role", "button")
        .set(
            "accessibilityLabel",
            format!("Change playback speed. Current speed is {times}x"),
        )
        .set("accessibilityId", SPEED)
        .on(&["press"])
        .with(label(format!("{times}X"), 12.0, 600, 16.0, ink::NORMAL))
}

fn play_button(message: &str, is_on: bool) -> Node {
    let (icon, name) = if is_on {
        ("res://ic_mana_pause", "Pause")
    } else {
        ("res://ic_mana_play", "Voice Message")
    };

    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("width", BUTTON)
        .set("height", BUTTON)
        .set("radius", ROUND)
        .set("background", ink::BLURPLE)
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", PLAY)
        .set("key", format!("{VOICE_KEY}{message}"))
        .on(&["press"])
        .with(picture(icon, PLAY_ICON, PLAY_ICON, 0.0).set("tint", ink::WHITE))
}

pub fn bubble(message: &Message, writing: &Writing) -> Option<Node> {
    let voice = message.voice.as_ref()?;
    let playing = writing
        .playing
        .filter(|playing| playing.message == message.id);
    let played = playing.map_or(0.0, |playing| playing.seconds);

    let shown = if playing.is_some() {
        played
    } else {
        voice.seconds
    };

    let share = if voice.seconds > 0.0 {
        played / voice.seconds
    } else {
        0.0
    };

    Some(
        node("view")
            .set("direction", "row")
            .set("align", "center")
            .set("gap", 8.0)
            .set("padding", [4.0, 4.0, 10.0, 4.0])
            .set("maxWidth", MEDIA_WIDTH)
            .set("radius", ROUND)
            .set("background", ink::TILE)
            .set("borderColor", ink::LINE)
            .set("borderWidth", 1.0)
            .set("accessibilityLabel", "Voice message")
            .set("rowActionsTarget", true)
            .with(play_button(
                &message.id,
                playing.is_some_and(|playing| playing.is_on),
            ))
            .with(wave(voice, share).set("margin", [4.0, 0.0, 0.0, 0.0]))
            .with(label(clock(shown), 14.0, 500, 18.0, ink::NORMAL))
            .with(speed(playing.map_or(USUAL_SPEED, |playing| playing.speed))),
    )
}
