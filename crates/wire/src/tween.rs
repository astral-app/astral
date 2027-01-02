use core::ffi::c_int;
use std::sync::Mutex;

use super::insert::InsertMotion;
use super::loops::{self, Swing};
use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::properties;
use super::springs::{self, Channel};

const EMPTY_BATCH: usize = 1;
const MAX_TWEENS: usize = 64;
const TWEEN_MS: f64 = 220.0;
const PULSE_FLOOR: f64 = 0.3;
const MIN_PULSE_MS: f64 = 200.0;
const MAX_PULSE_MS: f64 = 10_000.0;
const SWEEP_MS: f64 = 3200.0;
const MIN_SWING_MS: f64 = 100.0;
const TOAST_MS: f64 = 320.0;
const OVERSHOOT: f64 = 1.4;
const SPRING_DAMPING: f64 = 0.55;
const SPRING_SETTLE: f64 = 4.0;

#[derive(Clone, Copy)]
struct Slide {
    track: i32,
    from: f64,
    to: f64,
    from_color: u32,
    to_color: u32,
}

/// A segmented control's pill gliding between segments: the spacers before and after it trade flex, so it moves by
/// whole segment widths without knowing the track's width.
#[derive(Clone, Copy)]
struct Glide {
    after: i32,
    from: f64,
    to: f64,
    last: f64,
}

#[derive(Clone, Copy)]
struct Tween {
    node: i32,
    width: f64,
    inset: f64,
    started: Option<f64>,
    fade_only: bool,
    pulse: Option<(f64, f64)>,
    slide: Option<Slide>,
    sweep: Option<(f64, f64)>,
    toast: Option<(f64, bool)>,
    glide: Option<Glide>,
    motion: Option<InsertMotion>,
    swing: Swing,
}

static TWEENS: Mutex<Vec<Tween>> = Mutex::new(Vec::new());

impl Tween {
    fn endless(&self) -> bool {
        self.pulse.is_some()
            || self.sweep.is_some()
            || self.motion.is_some_and(|motion| motion.looping)
    }

    fn half_swing_ms(&self) -> f64 {
        if let Some((period, _)) = self.pulse {
            return period / 2.0;
        }

        self.motion.map_or(SWEEP_MS / 2.0, |motion| {
            motion.duration_ms.max(MIN_SWING_MS)
        })
    }

    fn swing_delay_ms(&self) -> f64 {
        self.pulse
            .map(|(_, delay)| delay)
            .or_else(|| self.motion.map(|motion| motion.delay_ms))
            .unwrap_or_default()
    }

    /// Where a loop starts and where it swings to.
    fn swing_ends(&self) -> [Vec<(Channel, f32)>; 2] {
        if let Some((distance, band)) = self.sweep {
            return [-band, distance].map(|at| vec![(Channel::TranslateX, at as f32)]);
        }

        if let Some(motion) = self.motion {
            return [0.0, 1.0].map(|amount| motion_levels(&motion, amount));
        }

        [1.0, PULSE_FLOOR].map(|opacity| vec![(Channel::Opacity, opacity as f32)])
    }

    fn rests_far(&self) -> bool {
        self.motion.is_some()
    }

    fn put_loop_frame(&self, out: &mut Out, elapsed: f64) {
        if let Some((distance, band)) = self.sweep {
            out.update(self.node, 1);
            out.prop_number(
                properties::current().translate_x,
                sweep_offset(elapsed, distance, band),
            );
        } else if let Some(motion) = self.motion {
            put_motion_frame(out, self.node, &motion, motion_amount(&motion, elapsed).0);
        } else if let Some((period, delay)) = self.pulse {
            put_frame(out, self, pulse_opacity(elapsed, period, delay));
        }
    }

    fn put_loop_rest(&self, out: &mut Out) {
        if let Some((_, band)) = self.sweep {
            out.update(self.node, 1);
            out.prop_number(properties::current().translate_x, -band);
        } else if let Some(motion) = self.motion {
            put_motion_frame(out, self.node, &motion, 1.0);
        } else {
            put_frame(out, self, 1.0);
        }
    }

    fn step_loop(&mut self, out: &mut Out, now: f64, started: f64) {
        let [near, far] = self.swing_ends();

        if self.swing.rests() {
            if self.swing.settle() {
                if self.swing.by_engine {
                    let rest = if self.rests_far() { far } else { near };
                    let _ = springs::animate(self.node, &rest, loops::spring(MIN_SWING_MS));
                } else {
                    self.put_loop_rest(out);
                }
            }

            return;
        }

        if self.swing.pauses(now) {
            return;
        }

        let half = self.half_swing_ms();
        let first = started + self.swing_delay_ms();

        if let Some(outward) = self.swing.turn(now, first, half) {
            let (from, to) = if outward { (near, far) } else { (far, near) };
            self.swing.by_engine = loops::engine_ready()
                && springs::animate_from(self.node, &from, &to, loops::spring(half)).is_ok();
        }

        if !self.swing.by_engine && !self.swing.waits(now) {
            self.put_loop_frame(out, now - started);
        }
    }

    /// The milliseconds until this tween has something to send, or `None` while its loop is paused.
    fn wait_ms(&self, now: f64) -> Option<f64> {
        if !self.endless() {
            return Some(0.0);
        }

        if loops::hidden() || (self.swing.rests() && self.swing.settled()) || self.swing.pauses(now)
        {
            return None;
        }

        Some(self.swing.wait_ms(now))
    }
}

fn let_go(tween: &Tween) {
    if tween.swing.by_engine {
        springs::forget(tween.node);
    }
}

fn start(tween: Tween) -> bool {
    let Ok(mut tweens) = TWEENS.lock() else {
        return false;
    };

    if tweens.len() >= MAX_TWEENS
        && !tween.endless()
        && let Some(oldest) = tweens.iter().position(Tween::endless)
    {
        let_go(&tweens.remove(oldest));
    }

    if tweens.len() >= MAX_TWEENS {
        return false;
    }

    tweens.push(tween);
    true
}

fn forget(node: i32) {
    if let Ok(mut tweens) = TWEENS.lock() {
        tweens
            .extract_if(.., |tween| tween.node == node)
            .for_each(|tween| let_go(&tween));
    }
}

fn eased(progress: f64) -> f64 {
    let remaining = 1.0 - progress;

    1.0 - remaining * remaining * remaining
}

fn overshot(progress: f64) -> f64 {
    let remaining = progress - 1.0;

    1.0 + (OVERSHOOT + 1.0) * remaining * remaining * remaining + OVERSHOOT * remaining * remaining
}

fn toast_amount(progress: f64, entering: bool) -> f64 {
    if entering {
        overshot(progress)
    } else {
        1.0 - eased(progress)
    }
}

fn spring_amount(progress: f64) -> f64 {
    let omega = SPRING_SETTLE / SPRING_DAMPING;
    let damped = omega * (1.0 - SPRING_DAMPING * SPRING_DAMPING).sqrt();
    let ratio = SPRING_DAMPING / (1.0 - SPRING_DAMPING * SPRING_DAMPING).sqrt();
    let decay = (-SPRING_DAMPING * omega * progress).exp();

    1.0 - decay * ((damped * progress).cos() + ratio * (damped * progress).sin())
}

fn eased_both_ways(progress: f64) -> f64 {
    0.5 - 0.5 * (progress * core::f64::consts::PI).cos()
}

fn motion_amount(motion: &InsertMotion, elapsed: f64) -> (f64, bool) {
    let progress = (elapsed - motion.delay_ms) / motion.duration_ms.max(1.0);

    if progress <= 0.0 {
        return (0.0, false);
    }

    if motion.looping {
        let phase = progress.rem_euclid(2.0);
        let swing = if phase <= 1.0 { phase } else { 2.0 - phase };
        return (eased_both_ways(swing), false);
    }

    if progress >= 1.0 {
        return (1.0, true);
    }

    let amount = if motion.spring {
        spring_amount(progress)
    } else {
        eased(progress)
    };

    (amount, false)
}

fn motion_props(motion: &InsertMotion, amount: f64) -> Vec<(u16, f64)> {
    let properties = properties::current();
    let toward = |from: f64, rest: f64| from + (rest - from) * amount;
    let scale = toward(motion.scale, 1.0).max(0.0);
    let mut props = Vec::new();

    if motion.opacity != 1.0 {
        props.push((
            properties.opacity,
            toward(motion.opacity, 1.0).clamp(0.0, 1.0),
        ));
    }

    if motion.x != 0.0 {
        props.push((properties.translate_x, toward(motion.x, 0.0)));
    }

    let named = [
        ("translateY", motion.y != 0.0, toward(motion.y, 0.0)),
        ("scaleX", motion.scale != 1.0, scale),
        ("scaleY", motion.scale != 1.0, scale),
    ];

    for (name, moves, value) in named {
        if let Some(id) = properties::property_named(name).filter(|_| moves) {
            props.push((id, value));
        }
    }

    props
}

fn motion_levels(motion: &InsertMotion, amount: f64) -> Vec<(Channel, f32)> {
    let toward = |from: f64, rest: f64| (from + (rest - from) * amount) as f32;

    [
        (Channel::Opacity, motion.opacity, 1.0),
        (Channel::TranslateX, motion.x, 0.0),
        (Channel::TranslateY, motion.y, 0.0),
        (Channel::Scale, motion.scale, 1.0),
    ]
    .into_iter()
    .filter(|(_, from, rest)| from != rest)
    .map(|(channel, from, rest)| (channel, toward(from, rest)))
    .collect()
}

fn put_motion_frame(out: &mut Out, node: i32, motion: &InsertMotion, amount: f64) {
    let props = motion_props(motion, amount);

    if props.is_empty() {
        return;
    }

    out.update(node, props.len() as u16);

    for (id, value) in props {
        out.prop_number(id, value);
    }
}

pub fn wire_tween_motion(out: &mut Out, node: i32, motion: InsertMotion) {
    start_motion(out, node, motion, Swing::default());
}

/// A looping motion that also rests while the phone saves power.
pub fn wire_tween_calm(out: &mut Out, node: i32, motion: InsertMotion) {
    start_motion(out, node, motion, Swing::calm());
}

fn start_motion(out: &mut Out, node: i32, motion: InsertMotion, swing: Swing) {
    forget(node);
    put_motion_frame(out, node, &motion, 0.0);
    start(Tween {
        node,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: false,
        pulse: None,
        slide: None,
        sweep: None,
        toast: None,
        glide: None,
        motion: Some(motion),
        swing,
    });
}

fn pulse_opacity(elapsed: f64, period: f64, delay: f64) -> f64 {
    let phase = ((elapsed - delay) / period).rem_euclid(1.0);
    let wave = 0.5 - 0.5 * (phase * core::f64::consts::TAU).cos();

    PULSE_FLOOR + (1.0 - PULSE_FLOOR) * wave
}

fn mixed_channel(from: u32, to: u32, shift: u32, amount: f64) -> u32 {
    let (from, to) = (
        f64::from((from >> shift) & 0xFF),
        f64::from((to >> shift) & 0xFF),
    );

    ((from + (to - from) * amount).round().clamp(0.0, 255.0) as u32) << shift
}

fn mixed_color(from: u32, to: u32, amount: f64) -> u32 {
    [24, 16, 8, 0].iter().fold(0, |color, shift| {
        color | mixed_channel(from, to, *shift, amount)
    })
}

fn put_toast_frame(out: &mut Out, node: i32, offset: f64, shown: f64) {
    let properties = properties::current();

    match properties::property_named("translateY") {
        Some(translate_y) => {
            out.update(node, 2);
            out.prop_number(properties.opacity, shown.clamp(0.0, 1.0));
            out.prop_number(translate_y, offset * (1.0 - shown));
        }
        None => {
            out.update(node, 1);
            out.prop_number(properties.opacity, shown.clamp(0.0, 1.0));
        }
    }
}

fn put_frame(out: &mut Out, tween: &Tween, amount: f64) {
    if let Some((offset, _)) = tween.toast {
        put_toast_frame(out, tween.node, offset, amount);
        return;
    }

    let properties = properties::current();

    if let Some(glide) = tween.glide {
        let at = glide.from + (glide.to - glide.from) * amount;
        out.update(tween.node, 1);
        out.prop_number(properties.flex, at);
        out.update(glide.after, 1);
        out.prop_number(properties.flex, glide.last - at);
        return;
    }

    if let Some(slide) = tween.slide {
        out.update(tween.node, 1);
        out.prop_number(
            properties.translate_x,
            slide.from + (slide.to - slide.from) * amount,
        );
        out.update(slide.track, 1);
        out.prop_long(
            properties.background,
            i64::from(mixed_color(slide.from_color, slide.to_color, amount)),
        );
        return;
    }

    if tween.fade_only {
        out.update(tween.node, 1);
        out.prop_number(properties.opacity, amount);
        return;
    }

    out.update(tween.node, 3);
    out.prop_number(properties.opacity, amount);
    out.prop_number(properties.max_width, tween.width * amount);
    out.prop_quad(
        properties.margin,
        [0.0, 0.0, (tween.inset * amount) as f32, 0.0],
    );
}

pub fn wire_tween_in(node: i32, width: f64, inset: f64) {
    start(Tween {
        node,
        width,
        inset,
        started: None,
        fade_only: false,
        pulse: None,
        slide: None,
        sweep: None,
        toast: None,
        glide: None,
        motion: None,
        swing: Swing::default(),
    });
}

pub fn wire_tween_fade(node: i32) -> bool {
    forget(node);
    start(Tween {
        node,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: true,
        pulse: None,
        slide: None,
        sweep: None,
        toast: None,
        glide: None,
        motion: None,
        swing: Swing::default(),
    })
}

pub fn wire_tween_slide(thumb: i32, track: i32, from: (f64, u32), to: (f64, u32)) {
    forget(thumb);
    start(Tween {
        node: thumb,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: false,
        pulse: None,
        slide: Some(Slide {
            track,
            from: from.0,
            to: to.0,
            from_color: from.1,
            to_color: to.1,
        }),
        sweep: None,
        toast: None,
        glide: None,
        motion: None,
        swing: Swing::default(),
    });
}

pub fn wire_tween_pulse(node: i32, period: f64, delay: f64) {
    forget(node);
    start(Tween {
        node,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: true,
        pulse: Some((
            period.clamp(MIN_PULSE_MS, MAX_PULSE_MS),
            delay.clamp(0.0, MAX_PULSE_MS),
        )),
        slide: None,
        sweep: None,
        toast: None,
        glide: None,
        motion: None,
        swing: Swing::default(),
    });
}

pub fn wire_tween_sweep(node: i32, distance: f64, band: f64) {
    forget(node);
    start(Tween {
        node,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: false,
        pulse: None,
        slide: None,
        sweep: Some((distance, band)),
        toast: None,
        glide: None,
        motion: None,
        swing: Swing::default(),
    });
}

pub const TOAST_TWEEN_MS: f64 = TOAST_MS;

pub fn wire_tween_toast(node: i32, offset: f64, entering: bool) {
    forget(node);
    start(Tween {
        node,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: false,
        pulse: None,
        slide: None,
        sweep: None,
        toast: Some((offset, entering)),
        glide: None,
        motion: None,
        swing: Swing::default(),
    });
}

/// Glides a segmented control's pill from segment `from` to segment `to`: `before` and `after` are the flexible
/// spacers around the pill, and `last` is the index of the last segment.
pub fn wire_tween_glide(before: i32, after: i32, from: usize, to: usize, last: usize) {
    forget(before);
    start(Tween {
        node: before,
        width: 0.0,
        inset: 0.0,
        started: None,
        fade_only: false,
        pulse: None,
        slide: None,
        sweep: None,
        toast: None,
        glide: Some(Glide {
            after,
            from: from as f64,
            to: to as f64,
            last: last as f64,
        }),
        motion: None,
        swing: Swing::default(),
    });
}

fn sweep_offset(elapsed: f64, distance: f64, band: f64) -> f64 {
    let phase = (elapsed / SWEEP_MS).rem_euclid(1.0);
    let wave = 0.5 - 0.5 * (phase * core::f64::consts::TAU).cos();

    -band + (distance + band) * wave
}

pub fn forget_pulse(node: i32) {
    if let Ok(mut tweens) = TWEENS.lock() {
        tweens
            .extract_if(.., |tween| tween.node == node && tween.pulse.is_some())
            .for_each(|tween| let_go(&tween));
    }
}

pub fn wire_tween_forget(node: i32) {
    forget(node);
}

pub fn astral_wire_tweens_active() -> c_int {
    TWEENS.lock().map_or(0, |tweens| tweens.len() as c_int)
}

/// The milliseconds until a tween has something to send, 0 for the next frame, or `None` while nothing moves.
/// Regions and springs an addon changed go out with the next frame as well.
pub fn wait_ms(now: f64) -> Option<f64> {
    if super::regions::dirty() || super::springs::pending() {
        return Some(0.0);
    }

    let tweens = TWEENS.lock().ok()?;

    tweens
        .iter()
        .filter_map(|tween| tween.wait_ms(now))
        .chain(super::shader::wait_ms(now))
        .reduce(f64::min)
}

pub unsafe fn astral_wire_tween_frame(buffer: *mut AstralWireBuffer, now: f64) -> c_int {
    let Some(buffer) = (unsafe { buffer.as_mut() }) else {
        return 0;
    };

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let Ok(mut tweens) = TWEENS.lock() else {
        return 0;
    };

    let mut out = Out::batch();
    super::shader::put_frames(&mut out, now);

    tweens.retain_mut(|tween| {
        let started = *tween.started.get_or_insert(now);

        if tween.endless() {
            if !loops::hidden() {
                tween.step_loop(&mut out, now, started);
            }

            return true;
        }

        if let Some(motion) = tween.motion {
            let (amount, done) = motion_amount(&motion, now - started);
            put_motion_frame(&mut out, tween.node, &motion, amount);
            return !done;
        }

        if let Some((_, entering)) = tween.toast {
            let progress = ((now - started) / TOAST_MS).min(1.0);
            put_frame(&mut out, tween, toast_amount(progress, entering));
            return progress < 1.0;
        }

        let progress = ((now - started) / TWEEN_MS).min(1.0);
        put_frame(&mut out, tween, eased(progress));
        progress < 1.0
    });

    if out.length <= EMPTY_BATCH {
        out.discard();
        return 0;
    }

    c_int::from(out.finish(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reused_nodes_lose_their_pulse_but_keep_other_tweens() {
        wire_tween_pulse(901, 1200.0, 0.0);
        wire_tween_fade(902);
        forget_pulse(901);
        forget_pulse(902);
        let tweens = TWEENS.lock().unwrap();
        assert!(!tweens.iter().any(|tween| tween.node == 901));
        assert!(
            tweens
                .iter()
                .any(|tween| tween.node == 902 && tween.pulse.is_none())
        );
    }

    #[test]
    fn sweeps_run_from_before_the_band_to_past_the_pill_and_back() {
        assert!((sweep_offset(0.0, 60.0, 18.0) + 18.0).abs() < 1e-9);
        assert!((sweep_offset(SWEEP_MS / 2.0, 60.0, 18.0) - 60.0).abs() < 1e-9);
        assert!((sweep_offset(SWEEP_MS, 60.0, 18.0) + 18.0).abs() < 1e-9);
        wire_tween_sweep(903, 60.0, 18.0);
        wire_tween_forget(903);
        assert!(!TWEENS.lock().unwrap().iter().any(|tween| tween.node == 903));
    }

    #[test]
    fn fades_push_out_endless_tweens_when_the_table_is_full() {
        let sweeps: Vec<i32> = (0..MAX_TWEENS as i32).map(|index| 5000 + index).collect();
        sweeps
            .iter()
            .for_each(|node| wire_tween_sweep(*node, 60.0, 18.0));
        assert!(wire_tween_fade(4999));
        assert!(
            TWEENS
                .lock()
                .unwrap()
                .iter()
                .any(|tween| tween.node == 4999)
        );
        sweeps.iter().for_each(|node| wire_tween_forget(*node));
        wire_tween_forget(4999);
    }

    #[test]
    fn toasts_overshoot_on_entry_and_settle_at_both_ends() {
        assert!(toast_amount(0.0, true).abs() < 1e-9);
        assert!((toast_amount(1.0, true) - 1.0).abs() < 1e-9);
        assert!((0..=20).any(|step| toast_amount(f64::from(step) / 20.0, true) > 1.0));
        assert!((toast_amount(0.0, false) - 1.0).abs() < 1e-9);
        assert!(toast_amount(1.0, false).abs() < 1e-9);
    }

    #[test]
    fn motions_wait_out_their_delay_then_settle_at_rest() {
        let timed = InsertMotion {
            opacity: 0.0,
            delay_ms: 100.0,
            ..InsertMotion::REST
        };

        assert_eq!(motion_amount(&timed, 50.0), (0.0, false));
        assert_eq!(motion_amount(&timed, 400.0), (1.0, true));
        let (halfway, done) = motion_amount(&timed, 250.0);
        assert!(halfway > 0.5 && halfway < 1.0 && !done);
    }

    #[test]
    fn springs_overshoot_before_settling() {
        assert!(spring_amount(0.0).abs() < 1e-9);
        assert!((0..=50).any(|step| spring_amount(f64::from(step) / 50.0) > 1.0));
        assert!((spring_amount(1.0) - 1.0).abs() < 0.05);
    }

    #[test]
    fn looping_motions_swing_back_and_never_finish() {
        let looping = InsertMotion {
            scale: 0.8,
            looping: true,
            ..InsertMotion::REST
        };

        assert_eq!(motion_amount(&looping, 300.0), (1.0, false));
        assert!(motion_amount(&looping, 600.0).0.abs() < 1e-9);
        assert!(!motion_amount(&looping, 1e6).1);
    }

    #[test]
    fn switch_colors_blend_per_channel() {
        assert_eq!(mixed_color(0x1F00_0000, 0xFF58_65F2, 0.0), 0x1F00_0000);
        assert_eq!(mixed_color(0x1F00_0000, 0xFF58_65F2, 1.0), 0xFF58_65F2);
        assert_eq!(mixed_color(0x0000_0000, 0xFEFE_FEFE, 0.5), 0x7F7F_7F7F);
    }
}
