use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use astral_core::app;
use astral_core::lua::host::haptics::length_ms;

use astral_core::lua::host::score::{
    self, CuedSound, MOST_SCORES, OutputDelay, Part, Score, heard_delay,
};

use astral_core::support::playing::{Players, Stop};
use astral_core::wire::loops::FRAME_MS;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::host::{audio, content, intents, system_actions};
use crate::runtime::bridge::log;
use crate::runtime::java::{self, GlobalRef};

const STREAM_MUSIC: i32 = 3;
const MS_PER_SECOND: f64 = 1000.0;
const MICROS_PER_MS: f64 = 1000.0;

/// How long scheduling everything may take before the first cue is due.
const READY_MS: f64 = 30.0;

/// A change waits for the next frame, and Phoenix shows it in the one after.
const PICTURE_FRAMES: f64 = 2.0;

/// How long a sound plays before its position tells how late it began.
const SETTLED_MS: f64 = 250.0;

const END_MARGIN_MS: f64 = 300.0;
const UNKNOWN_LENGTH_MS: f64 = 60_000.0;

/// Each running score, held by the end of a channel: dropping it wakes and ends the score's thread.
static RUNNING: Mutex<Players<Sender<()>>> = Mutex::new(Players::at_most(MOST_SCORES));

/// How late the last sound was heard, and what Android reported then: another output has another delay.
#[derive(Clone, Copy)]
struct Heard {
    reported: f64,
    delay: f64,
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);

fn heard() -> MutexGuard<'static, Option<Heard>> {
    HEARD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn running() -> MutexGuard<'static, Players<Sender<()>>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What Android itself says about its output; the call is hidden, so a phone may refuse it.
fn reported_delay(env: &mut Env) -> f64 {
    java::attempt(env, |env| {
        let context = content::application(env)?;
        let manager = intents::system_service(env, &context, "audio")?;

        env.call_method(
            &manager,
            jni::jni_str!("getOutputLatency"),
            jni::jni_sig!("(I)I"),
            &[JValue::Int(STREAM_MUSIC)],
        )?
        .i()
    })
    .map(f64::from)
    .unwrap_or_default()
}

fn output_delay(reported: f64) -> OutputDelay {
    let heard = heard().filter(|heard| heard.reported == reported);

    OutputDelay {
        sound_ms: heard.map_or(reported, |heard| heard.delay),
        vibration_ms: 0.0,
        picture_ms: PICTURE_FRAMES * FRAME_MS,
    }
}

fn open(env: &mut Env, sound: &CuedSound) -> Option<GlobalRef> {
    match audio::open_player(env, sound.volume as f32, &sound.path) {
        Ok(player) => Some(player),
        Err(error) => {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to play {}: {described}", sound.path));
            None
        }
    }
}

fn length_of(env: &mut Env, player: &JObject) -> f64 {
    java::attempt(env, |env| {
        env.call_method(
            player,
            jni::jni_str!("getDuration"),
            jni::jni_sig!("()I"),
            &[],
        )?
        .i()
    })
    .filter(|length| *length > 0)
    .map_or(UNKNOWN_LENGTH_MS, f64::from)
}

fn position_ms(env: &mut Env, player: &JObject) -> Option<f64> {
    java::attempt(env, |env| {
        let timestamp = env
            .call_method(
                player,
                jni::jni_str!("getTimestamp"),
                jni::jni_sig!("()Landroid/media/MediaTimestamp;"),
                &[],
            )?
            .l()?;

        if timestamp.is_null() {
            return Ok(0);
        }

        env.call_method(
            &timestamp,
            jni::jni_str!("getAnchorMediaTimeUs"),
            jni::jni_sig!("()J"),
            &[],
        )?
        .j()
    })
    .map(|micros| micros as f64 / MICROS_PER_MS)
}

fn show_at_next_frame(env: &mut Env, id: u64, position: usize) -> Result<()> {
    java::on_main(env, move |env| {
        let interface = java::framework_class(env, "android/view/Choreographer$FrameCallback")?;
        let callback = java::proxy(
            env,
            &interface,
            Arc::new(move |_, _| {
                app::show_score_picture(id, position);
                Ok(JObject::null())
            }),
        )?;
        let choreographer = env
            .call_static_method(
                jni::jni_str!("android/view/Choreographer"),
                jni::jni_str!("getInstance"),
                jni::jni_sig!("()Landroid/view/Choreographer;"),
                &[],
            )?
            .l()?;
        env.call_method(
            &choreographer,
            jni::jni_str!("postFrameCallback"),
            jni::jni_sig!("(Landroid/view/Choreographer$FrameCallback;)V"),
            &[JValue::Object(&callback)],
        )?;

        Ok(())
    })
}

/// A score while it plays, on a thread of its own so that a busy main thread cannot pull it apart.
struct Performance<'a> {
    score: &'a Score,
    players: Vec<Option<GlobalRef>>,
    begun: Instant,
    ends_ms: f64,
    reported_delay: f64,
    /// The first sound that started, and when.
    first: Option<(usize, f64)>,
    is_vibrating: bool,
}

impl Performance<'_> {
    fn now_ms(&self) -> f64 {
        self.begun.elapsed().as_secs_f64() * MS_PER_SECOND
    }

    /// Waits until a moment of the score, and tells whether the score still goes on.
    fn waits_until(&self, at_ms: f64, stopped: &Receiver<()>) -> bool {
        let left = Duration::from_secs_f64((at_ms - self.now_ms()).max(0.0) / MS_PER_SECOND);

        matches!(stopped.recv_timeout(left), Err(RecvTimeoutError::Timeout))
    }

    fn start(&mut self, env: &mut Env, part: Part) -> Result<()> {
        match part {
            Part::Sound(position) => {
                let Some(player) = self.players[position].clone() else {
                    return Ok(());
                };

                let started_ms = self.now_ms();
                env.call_method(
                    player.as_obj(),
                    jni::jni_str!("start"),
                    jni::jni_sig!("()V"),
                    &[],
                )?;
                self.first.get_or_insert((position, started_ms));
                self.ends_ms = self
                    .ends_ms
                    .max(started_ms + length_of(env, player.as_obj()));
            }
            Part::Vibration => {
                self.is_vibrating = system_actions::vibrate(env, &self.score.vibration)?;
                self.ends_ms = self
                    .ends_ms
                    .max(self.now_ms() + length_ms(&self.score.vibration));
            }
            Part::Picture(position) => show_at_next_frame(env, self.score.id, position)?,
        }

        Ok(())
    }

    /// Remembers how late the first sound was, so that the next score starts its sounds that much sooner.
    fn listen(&self, env: &mut Env) {
        let Some((position, started_ms)) = self.first else {
            return;
        };

        let delay = self.players[position]
            .as_ref()
            .and_then(|player| position_ms(env, player.as_obj()))
            .and_then(|position| heard_delay(self.now_ms() - started_ms, position));

        if let Some(delay) = delay {
            *heard() = Some(Heard {
                reported: self.reported_delay,
                delay,
            });
        }
    }

    /// Plays every part, and tells whether the score came to its end.
    fn play(&mut self, env: &mut Env, stopped: &Receiver<()>) -> bool {
        let plan = self
            .score
            .plan(&output_delay(self.reported_delay), READY_MS);
        self.begun = Instant::now();

        for step in plan {
            if !self.waits_until(step.at_ms, stopped) {
                return false;
            }

            let started = self.start(env, step.part);
            java::log_failure(env, "play a part of a score", started);
        }

        let settled_ms = self
            .first
            .map(|(_, started_ms)| started_ms + SETTLED_MS)
            .filter(|settled_ms| *settled_ms < self.ends_ms && *settled_ms > self.now_ms());

        if let Some(settled_ms) = settled_ms {
            if !self.waits_until(settled_ms, stopped) {
                return false;
            }

            self.listen(env);
        }

        self.waits_until(self.ends_ms + END_MARGIN_MS, stopped)
    }

    fn end(self, env: &mut Env, is_over: bool) {
        score::ended(self.score.id);
        audio::release_players(env, self.players.into_iter().flatten());

        if self.is_vibrating && !is_over {
            let quiet = system_actions::stop_vibrating(env);
            java::log_failure(env, "stop a score's vibration", quiet);
        }
    }
}

fn perform(env: &mut Env, score: &Score, stopped: &Receiver<()>) {
    let mut performance = Performance {
        score,
        players: score.sounds.iter().map(|sound| open(env, sound)).collect(),
        begun: Instant::now(),
        ends_ms: 0.0,
        reported_delay: reported_delay(env),
        first: None,
        is_vibrating: false,
    };

    let is_over = performance.play(env, stopped);
    performance.end(env, is_over);
    running().finished(score.id);
}

pub fn play(env: &mut Env, score: &Score) -> Result<()> {
    let vm = env.get_java_vm()?;
    let score = score.clone();
    let (goes_on, stopped) = mpsc::channel();
    drop(running().add(score.sound(), goes_on));

    std::thread::spawn(move || {
        if java::attached(&vm, |env| perform(env, &score, &stopped)).is_err() {
            log("Failed to attach a thread to play a score");
            score::ended(score.id);
            running().finished(score.id);
        }
    });

    Ok(())
}

pub fn stop(stop: &Stop) {
    drop(running().stop(stop));
}
