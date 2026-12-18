use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const SETTLE_GAP_SECONDS: f64 = 0.05;
const SMALLEST_MOVE: f64 = 0.5;
const SMALLEST_FADE: f64 = 0.02;
const FADE_AS_POINTS: f64 = 100.0;
const MINIMUM_SAMPLES: usize = 4;
const STIFFNESS_LOW: f64 = 30.0;
const STIFFNESS_HIGH: f64 = 3000.0;
const STIFFNESS_STEPS: usize = 160;
const RATIO_LOW: f64 = 0.15;
const RATIO_HIGH: f64 = 1.6;
const RATIO_STEP: f64 = 0.01;
const COARSE_STEP: f64 = 0.1;
const COARSE_STEPS: i32 = 10;
const FINE_STEP: f64 = 0.02;
const FINE_REACH: i32 = 5;
const BISECTION_ROUNDS: usize = 20;
const OFFSET_STEPS: usize = 4;
const MS_PER_SECOND: f64 = 1000.0;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Line {
    Frame(Frame),
    Animation(Animation),
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct Frame {
    pub time: f64,
    pub layer: u64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub opacity: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Animation {
    pub time: f64,
    pub layer: u64,
    pub key: String,
    pub class: String,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub timing: Option<[f64; 4]>,
    #[serde(default)]
    pub stiffness: Option<f64>,
    #[serde(default)]
    pub damping: Option<f64>,
    #[serde(default)]
    pub mass: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Property {
    Horizontal,
    Vertical,
    Width,
    Height,
    Opacity,
}

#[derive(Clone, Debug, Serialize)]
pub struct Track {
    pub layer: u64,
    pub property: Property,
    pub from: f64,
    pub to: f64,
    pub start: f64,
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fit {
    Spring {
        stiffness: f64,
        damping: f64,
        error: f64,
    },
    Timing {
        duration_ms: f64,
        easing: [f64; 4],
        error: f64,
    },
}

impl Fit {
    pub fn error(&self) -> f64 {
        match self {
            Self::Spring { error, .. } | Self::Timing { error, .. } => *error,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Motion {
    pub track: Track,
    pub spring: Fit,
    pub timing: Fit,
}

impl Motion {
    pub fn best(&self) -> Fit {
        if self.spring.error() <= self.timing.error() {
            self.spring
        } else {
            self.timing
        }
    }
}

pub fn parse(text: &str) -> (Vec<Frame>, Vec<Animation>) {
    let mut frames = Vec::new();
    let mut animations = Vec::new();

    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        match serde_json::from_str::<Line>(line) {
            Ok(Line::Frame(frame)) => frames.push(frame),
            Ok(Line::Animation(animation)) => {
                if !animations.contains(&animation) {
                    animations.push(animation);
                }
            }
            Err(_) => {}
        }
    }

    (frames, animations)
}

fn value(frame: &Frame, property: Property) -> f64 {
    match property {
        Property::Horizontal => frame.x,
        Property::Vertical => frame.y,
        Property::Width => frame.width,
        Property::Height => frame.height,
        Property::Opacity => frame.opacity,
    }
}

fn reach(property: Property, change: f64) -> f64 {
    match property {
        Property::Opacity => change.abs() * FADE_AS_POINTS,
        _ => change.abs(),
    }
}

fn smallest(property: Property) -> f64 {
    match property {
        Property::Opacity => SMALLEST_FADE,
        _ => SMALLEST_MOVE,
    }
}

const PROPERTIES: [Property; 5] = [
    Property::Horizontal,
    Property::Vertical,
    Property::Width,
    Property::Height,
    Property::Opacity,
];

fn runs(frames: &[Frame]) -> Vec<&[Frame]> {
    let mut runs = Vec::new();
    let mut begin = 0;

    for index in 1..=frames.len() {
        let split = index == frames.len()
            || frames[index].time - frames[index - 1].time > SETTLE_GAP_SECONDS;

        if split {
            runs.push(&frames[begin..index]);
            begin = index;
        }
    }

    runs
}

fn track_of(layer: u64, run: &[Frame]) -> Option<Track> {
    let first = run.first()?;
    let last = run.last()?;
    let property = PROPERTIES
        .into_iter()
        .filter(|property| {
            (value(last, *property) - value(first, *property)).abs() >= smallest(*property)
        })
        .max_by(|left, right| {
            let change = |property: Property| {
                reach(property, value(last, property) - value(first, property))
            };

            change(*left).total_cmp(&change(*right))
        })?;
    let from = value(first, property);
    let to = value(last, property);

    (run.len() >= MINIMUM_SAMPLES).then(|| Track {
        layer,
        property,
        from,
        to,
        start: first.time,
        points: run
            .iter()
            .map(|frame| {
                (
                    frame.time - first.time,
                    (value(frame, property) - from) / (to - from),
                )
            })
            .collect(),
    })
}

pub fn tracks(frames: &[Frame]) -> Vec<Track> {
    let mut layers: BTreeMap<u64, Vec<Frame>> = BTreeMap::new();

    for frame in frames {
        layers.entry(frame.layer).or_default().push(*frame);
    }

    let mut found: Vec<Track> = layers
        .into_iter()
        .flat_map(|(layer, mut frames)| {
            frames.sort_by(|left, right| left.time.total_cmp(&right.time));

            runs(&frames)
                .into_iter()
                .filter_map(|run| track_of(layer, run))
                .collect::<Vec<_>>()
        })
        .collect();
    found.sort_by(|left, right| left.start.total_cmp(&right.start));

    found
}

pub fn spring_progress(stiffness: f64, damping: f64, seconds: f64) -> f64 {
    let natural = stiffness.sqrt();
    let ratio = damping / (2.0 * natural);

    if seconds <= 0.0 {
        return 0.0;
    }

    if (ratio - 1.0).abs() < f64::EPSILON {
        return 1.0 - (-natural * seconds).exp() * (1.0 + natural * seconds);
    }

    if ratio < 1.0 {
        let damped = natural * (1.0 - ratio * ratio).sqrt();
        let decay = ratio * natural;

        return 1.0
            - (-decay * seconds).exp()
                * ((damped * seconds).cos() + decay / damped * (damped * seconds).sin());
    }

    let spread = (ratio * ratio - 1.0).sqrt();
    let fast = -natural * (ratio + spread);
    let slow = -natural * (ratio - spread);

    1.0 - (fast * (slow * seconds).exp() - slow * (fast * seconds).exp()) / (fast - slow)
}

fn bezier_axis(at: f64, first: f64, second: f64) -> f64 {
    let left = 1.0 - at;

    3.0 * left * left * at * first + 3.0 * left * at * at * second + at * at * at
}

pub fn bezier_progress(easing: [f64; 4], share: f64) -> f64 {
    let [first_x, first_y, second_x, second_y] = easing;
    let share = share.clamp(0.0, 1.0);
    let (mut low, mut high) = (0.0, 1.0);

    for _ in 0..BISECTION_ROUNDS {
        let middle = f64::midpoint(low, high);

        if bezier_axis(middle, first_x, second_x) < share {
            low = middle;
        } else {
            high = middle;
        }
    }

    bezier_axis(f64::midpoint(low, high), first_y, second_y)
}

fn error(points: &[(f64, f64)], curve: impl Fn(f64) -> f64) -> f64 {
    let total: f64 = points
        .iter()
        .map(|(seconds, progress)| (curve(*seconds) - progress).powi(2))
        .sum();

    (total / points.len() as f64).sqrt()
}

fn frame_seconds(points: &[(f64, f64)]) -> f64 {
    points
        .windows(2)
        .map(|pair| pair[1].0 - pair[0].0)
        .filter(|gap| *gap > 0.0)
        .fold(f64::INFINITY, f64::min)
        .min(1.0)
}

fn offsets(points: &[(f64, f64)]) -> impl Iterator<Item = f64> {
    let frame = frame_seconds(points);

    (0..OFFSET_STEPS).map(move |step| frame * step as f64 / OFFSET_STEPS as f64)
}

pub fn fit_spring(points: &[(f64, f64)]) -> Fit {
    let mut best = (f64::INFINITY, 0.0, 0.0);
    let growth = (STIFFNESS_HIGH / STIFFNESS_LOW).powf(1.0 / STIFFNESS_STEPS as f64);
    let ratios = ((RATIO_HIGH - RATIO_LOW) / RATIO_STEP).round() as usize;

    for offset in offsets(points) {
        for step in 0..=STIFFNESS_STEPS {
            let stiffness = STIFFNESS_LOW * growth.powi(step as i32);

            for ratio_step in 0..=ratios {
                let damping = 2.0 * stiffness.sqrt() * (RATIO_LOW + ratio_step as f64 * RATIO_STEP);
                let found = error(points, |seconds| {
                    spring_progress(stiffness, damping, seconds + offset)
                });

                if found < best.0 {
                    best = (found, stiffness, damping);
                }
            }
        }
    }

    Fit::Spring {
        stiffness: best.1.round(),
        damping: (best.2 * 100.0).round() / 100.0,
        error: best.0,
    }
}

fn grid(center: [f64; 4], step: f64, reach: i32) -> Vec<[f64; 4]> {
    let axis = |middle: f64| {
        (-reach..=reach)
            .map(move |offset| (middle + f64::from(offset) * step).clamp(0.0, 1.0))
            .collect::<Vec<_>>()
    };
    let mut found = Vec::new();

    for first_x in axis(center[0]) {
        for first_y in axis(center[1]) {
            for second_x in axis(center[2]) {
                for second_y in axis(center[3]) {
                    found.push([first_x, first_y, second_x, second_y]);
                }
            }
        }
    }

    found.sort_by(|left, right| {
        left.iter()
            .zip(right)
            .fold(std::cmp::Ordering::Equal, |order, (first, second)| {
                order.then(first.total_cmp(second))
            })
    });
    found.dedup();

    found
}

fn best_easing(
    points: &[(f64, f64)],
    candidates: &[[f64; 4]],
    timings: &[(f64, f64)],
) -> (f64, f64, [f64; 4]) {
    let mut best = (f64::INFINITY, 0.0, [0.0; 4]);

    for (offset, duration) in timings {
        for easing in candidates {
            let found = error(points, |seconds| {
                bezier_progress(*easing, (seconds + offset) / duration)
            });

            if found < best.0 {
                best = (found, *duration, *easing);
            }
        }
    }

    best
}

pub fn fit_timing(points: &[(f64, f64)]) -> Fit {
    let settled = points
        .iter()
        .rev()
        .find(|(_, progress)| (progress - 1.0).abs() > f64::EPSILON)
        .map_or(0.0, |(seconds, _)| *seconds);
    let frame = frame_seconds(points);
    let timings: Vec<(f64, f64)> = offsets(points)
        .flat_map(|offset| {
            [settled, settled + frame * 0.5, settled + frame]
                .into_iter()
                .filter(|duration| *duration > 0.0)
                .map(move |duration| (offset, duration))
        })
        .collect();
    let half = COARSE_STEP * f64::from(COARSE_STEPS) / 2.0;
    let coarse = grid([half; 4], COARSE_STEP, COARSE_STEPS / 2);
    let (_, duration, easing) = best_easing(points, &coarse, &timings);
    let fine = grid(easing, FINE_STEP, FINE_REACH);
    let near: Vec<(f64, f64)> = timings
        .iter()
        .copied()
        .filter(|(_, candidate)| (candidate - duration).abs() < f64::EPSILON)
        .collect();
    let best = best_easing(points, &fine, &near);

    Fit::Timing {
        duration_ms: (best.1 * MS_PER_SECOND).round(),
        easing: best.2.map(|control| (control * 100.0).round() / 100.0),
        error: best.0,
    }
}

pub fn fit(track: Track) -> Motion {
    let spring = fit_spring(&track.points);
    let timing = fit_timing(&track.points);

    Motion {
        track,
        spring,
        timing,
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub frames: usize,
    pub motions: Vec<Motion>,
    pub animations: Vec<Animation>,
}

fn distance(track: &Track) -> f64 {
    reach(track.property, track.to - track.from)
}

pub fn report(text: &str, most: usize) -> Report {
    let (frames, animations) = parse(text);
    let mut found = tracks(&frames);
    found.sort_by(|left, right| distance(right).total_cmp(&distance(left)));
    found.truncate(most);
    let mut motions: Vec<Motion> = std::thread::scope(|scope| {
        let fitting: Vec<_> = found
            .into_iter()
            .map(|track| scope.spawn(move || fit(track)))
            .collect();

        fitting
            .into_iter()
            .filter_map(|handle| handle.join().ok())
            .collect()
    });
    motions.sort_by(|left, right| left.track.start.total_cmp(&right.track.start));

    Report {
        frames: frames.len(),
        motions,
        animations,
    }
}

fn describe_fit(fit: Fit) -> String {
    match fit {
        Fit::Spring {
            stiffness,
            damping,
            error,
        } => format!("spring stiffness {stiffness} damping {damping} (rms {error:.3})"),
        Fit::Timing {
            duration_ms,
            easing: [first_x, first_y, second_x, second_y],
            error,
        } => format!(
            "{duration_ms}ms cubic-bezier({first_x}, {first_y}, {second_x}, {second_y}) (rms {error:.3})"
        ),
    }
}

fn describe_animation(animation: &Animation) -> String {
    let shape = match (animation.stiffness, animation.damping, animation.timing) {
        (Some(stiffness), Some(damping), _) => format!(
            "stiffness {stiffness} damping {damping} mass {}",
            animation.mass.unwrap_or(1.0)
        ),
        (_, _, Some([first_x, first_y, second_x, second_y])) => {
            format!("cubic-bezier({first_x}, {first_y}, {second_x}, {second_y})")
        }
        _ => "no timing function".to_owned(),
    };

    format!(
        "{} {}: {shape}, {}ms",
        animation.class,
        animation.key,
        (animation.duration * MS_PER_SECOND).round()
    )
}

pub fn summary(report: &Report) -> String {
    let mut lines = vec![format!(
        "{} frames, {} motions fitted, {} Core Animation animations",
        report.frames,
        report.motions.len(),
        report.animations.len()
    )];

    for motion in &report.motions {
        let track = &motion.track;
        lines.push(format!(
            "layer {:#x} {:?} {:.1} -> {:.1} at {:.2}s: {}",
            track.layer,
            track.property,
            track.from,
            track.to,
            track.start,
            describe_fit(motion.best())
        ));
    }

    let mut shapes: Vec<String> = report.animations.iter().map(describe_animation).collect();
    shapes.sort();
    shapes.dedup();
    lines.extend(shapes.into_iter().map(|shape| format!("animation {shape}")));

    lines.join("\n")
}
