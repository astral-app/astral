use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::runtime::java::GlobalRef;
use jni::Env;
use jni::errors::Result;
use jni::objects::{JObject, JValue};

use crate::runtime::bridge::log;
use crate::{host::content, runtime::java};

const SPEECH_SUCCESS: i32 = 0;
const QUEUE_ADD: i32 = 1;
const PERMILLE: f32 = 1000.0;
const SLOWEST_RATE: f32 = 0.5;
const RATE_SPAN: f32 = 1.5;
const RETRY_AFTER: Duration = Duration::from_secs(30);
const FADE_STEPS: u8 = 5;
const FADE_STEP_MS: i64 = 40;

struct Utterance {
    rate_permille: i64,
    text: String,
    language: String,
}

#[derive(Clone)]
struct Playing {
    number: i64,
    player: GlobalRef,
    path: String,
    volume: f32,
}

#[derive(Default)]
struct Speech {
    engine: Option<GlobalRef>,
    ready: bool,
    queue: Vec<Utterance>,
    failed: Option<Instant>,
}

impl Speech {
    fn resting(&self) -> bool {
        self.failed.is_some_and(|at| at.elapsed() < RETRY_AFTER)
    }
}

static SPEECH: Mutex<Option<Speech>> = Mutex::new(None);
static PLAYER: Mutex<Option<Playing>> = Mutex::new(None);
static PLAYERS: AtomicI64 = AtomicI64::new(0);
static UTTERANCES: AtomicI64 = AtomicI64::new(0);

fn with_speech<T>(work: impl FnOnce(&mut Speech) -> T) -> T {
    let mut guard = SPEECH
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);

    work(guard.get_or_insert_with(Speech::default))
}

fn say(env: &mut Env, engine: &JObject, utterance: &Utterance) -> Result<()> {
    if !utterance.language.is_empty() {
        let tag = env.new_string(&utterance.language)?;
        let locale = env
            .call_static_method(
                jni::jni_str!("java/util/Locale"),
                jni::jni_str!("forLanguageTag"),
                jni::jni_sig!("(Ljava/lang/String;)Ljava/util/Locale;"),
                &[JValue::Object(&tag)],
            )?
            .l()?;
        env.call_method(
            engine,
            jni::jni_str!("setLanguage"),
            jni::jni_sig!("(Ljava/util/Locale;)I"),
            &[JValue::Object(&locale)],
        )?;
    }

    let rate = SLOWEST_RATE + utterance.rate_permille as f32 / PERMILLE * RATE_SPAN;
    env.call_method(
        engine,
        jni::jni_str!("setSpeechRate"),
        jni::jni_sig!("(F)I"),
        &[JValue::Float(rate)],
    )?;
    let text = env.new_string(&utterance.text)?;
    let identifier = env.new_string(format!(
        "astral.{}",
        UTTERANCES.fetch_add(1, Ordering::Relaxed) + 1
    ))?;
    env.call_method(
        engine,
        jni::jni_str!("speak"),
        jni::jni_sig!("(Ljava/lang/CharSequence;ILandroid/os/Bundle;Ljava/lang/String;)I"),
        &[
            JValue::Object(&text),
            JValue::Int(QUEUE_ADD),
            JValue::Object(&JObject::null()),
            JValue::Object(&identifier),
        ],
    )?;

    Ok(())
}

fn give_up_engine(env: &mut Env) -> Result<()> {
    let engine = with_speech(|speech| {
        let engine = speech.engine.take();

        *speech = Speech {
            failed: Some(Instant::now()),
            ..Speech::default()
        };

        engine
    });

    if let Some(engine) = engine {
        env.call_method(
            engine.as_obj(),
            jni::jni_str!("shutdown"),
            jni::jni_sig!("()V"),
            &[],
        )?;
    }

    Ok(())
}

fn speech_started(env: &mut Env, status: i32) -> Result<()> {
    if status != SPEECH_SUCCESS {
        log(&format!("Failed to start text to speech: status {status}"));
        return give_up_engine(env);
    }

    let (engine, pending) = with_speech(|speech| {
        speech.ready = true;
        (speech.engine.clone(), std::mem::take(&mut speech.queue))
    });

    let Some(engine) = engine else {
        return Ok(());
    };

    for utterance in &pending {
        say(env, engine.as_obj(), utterance)?;
    }

    Ok(())
}

fn start_engine(env: &mut Env) -> Result<()> {
    let context = content::application(env)?;
    let interface = java::framework_class(env, "android/speech/tts/TextToSpeech$OnInitListener")?;
    let listener = java::proxy(
        env,
        &interface,
        Arc::new(|env, invocation| {
            let boxed = java::element(env, &invocation.arguments, 0)?;
            let status = env
                .call_method(&boxed, jni::jni_str!("intValue"), jni::jni_sig!("()I"), &[])?
                .i()?;
            java::on_main(env, move |env| speech_started(env, status))?;
            Ok(JObject::null())
        }),
    )?;
    let engine = env.new_object(
        jni::jni_str!("android/speech/tts/TextToSpeech"),
        jni::jni_sig!(
            "(Landroid/content/Context;Landroid/speech/tts/TextToSpeech$OnInitListener;)V"
        ),
        &[JValue::Object(&context), JValue::Object(&listener)],
    )?;
    let engine = java::keep(env, &engine)?;
    with_speech(|speech| speech.engine = Some(engine));

    Ok(())
}

pub fn speak(env: &mut Env, rate_permille: i64, text: String, language: String) -> Result<()> {
    java::on_main(env, move |env| {
        let utterance = Utterance {
            rate_permille,
            text,
            language,
        };

        let (ready, needs_engine) = with_speech(|speech| {
            let ready = speech.engine.clone().filter(|_| speech.ready);
            let needs_engine = speech.engine.is_none();
            (ready, needs_engine)
        });

        if let Some(engine) = ready {
            return say(env, engine.as_obj(), &utterance);
        }

        if with_speech(|speech| speech.resting()) {
            return Ok(());
        }

        with_speech(|speech| speech.queue.push(utterance));

        if !needs_engine {
            return Ok(());
        }

        if let Err(error) = start_engine(env) {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to start text to speech: {described}"));
            return give_up_engine(env);
        }

        Ok(())
    })
}

fn release_player(env: &mut Env) {
    let previous = PLAYER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();

    if let Some(previous) = previous {
        let _ = java::attempt(env, |env| {
            env.call_method(
                previous.player.as_obj(),
                jni::jni_str!("release"),
                jni::jni_sig!("()V"),
                &[],
            )
        });
    }
}

fn start_player(env: &mut Env, volume: f32, path: &str) -> Result<GlobalRef> {
    let player = env.new_object(
        jni::jni_str!("android/media/MediaPlayer"),
        jni::jni_sig!("()V"),
        &[],
    )?;
    let path = env.new_string(path)?;
    env.call_method(
        &player,
        jni::jni_str!("setDataSource"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::Object(&path)],
    )?;
    env.call_method(
        &player,
        jni::jni_str!("setVolume"),
        jni::jni_sig!("(FF)V"),
        &[JValue::Float(volume), JValue::Float(volume)],
    )?;
    let interface = java::framework_class(env, "android/media/MediaPlayer$OnCompletionListener")?;
    let listener = java::proxy(
        env,
        &interface,
        Arc::new(|env, invocation| {
            let finished = java::element(env, &invocation.arguments, 0)?;
            env.call_method(
                &finished,
                jni::jni_str!("release"),
                jni::jni_sig!("()V"),
                &[],
            )?;
            let mut current = PLAYER
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let same = current
                .as_ref()
                .map(|held| env.is_same_object(held.player.as_obj(), &finished))
                .transpose()?
                .unwrap_or(false);

            if same {
                *current = None;
            }

            Ok(JObject::null())
        }),
    )?;
    env.call_method(
        &player,
        jni::jni_str!("setOnCompletionListener"),
        jni::jni_sig!("(Landroid/media/MediaPlayer$OnCompletionListener;)V"),
        &[JValue::Object(&listener)],
    )?;
    env.call_method(&player, jni::jni_str!("prepare"), jni::jni_sig!("()V"), &[])?;
    env.call_method(&player, jni::jni_str!("start"), jni::jni_sig!("()V"), &[])?;

    java::keep(env, &player)
}

pub fn play_sound(env: &mut Env, volume_permille: i64, path: String) -> Result<()> {
    java::on_main(env, move |env| {
        release_player(env);
        let volume = volume_permille as f32 / PERMILLE;

        match start_player(env, volume, &path) {
            Ok(player) => {
                *PLAYER
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Playing {
                    number: PLAYERS.fetch_add(1, Ordering::Relaxed),
                    player,
                    path,
                    volume,
                });
            }
            Err(error) => {
                let described = java::describe_failure(env, &error);
                log(&format!("Failed to play {path}: {described}"));
            }
        }

        Ok(())
    })
}

fn playing(is_wanted: impl Fn(&Playing) -> bool) -> Option<Playing> {
    PLAYER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .filter(is_wanted)
}

fn fade_step(env: &mut Env, number: i64, step: u8) -> Result<()> {
    let Some(fading) = playing(|playing| playing.number == number) else {
        return Ok(());
    };

    if step == FADE_STEPS {
        release_player(env);
        return Ok(());
    }

    let volume = fading.volume * (1.0 - f32::from(step) / f32::from(FADE_STEPS));
    env.call_method(
        fading.player.as_obj(),
        jni::jni_str!("setVolume"),
        jni::jni_sig!("(FF)V"),
        &[JValue::Float(volume), JValue::Float(volume)],
    )?;

    Ok(())
}

/// Fades out the file at `path` if it is the one playing.
pub fn stop_sound(env: &mut Env, path: String) -> Result<()> {
    java::on_main(env, move |env| {
        let Some(fading) = playing(|playing| playing.path == path) else {
            return Ok(());
        };

        for step in 1..=FADE_STEPS {
            java::on_main_after(env, i64::from(step) * FADE_STEP_MS, move |env| {
                fade_step(env, fading.number, step)
            })?;
        }

        Ok(())
    })
}

pub fn stop(env: &mut Env) -> Result<()> {
    java::on_main(env, |env| {
        let engine = with_speech(|speech| {
            speech.queue.clear();
            speech.engine.clone().filter(|_| speech.ready)
        });

        if let Some(engine) = engine {
            env.call_method(
                engine.as_obj(),
                jni::jni_str!("stop"),
                jni::jni_sig!("()I"),
                &[],
            )?;
        }

        release_player(env);
        Ok(())
    })
}
