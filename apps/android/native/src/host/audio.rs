use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::runtime::java::GlobalRef;
use astral_core::support::playing::{Players, Sound, Speech, Stop, Stopped};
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

pub struct Utterance {
    pub rate_permille: i64,
    pub text: String,
    pub language: String,
}

#[derive(Clone)]
struct Player {
    media: GlobalRef,
    volume: f32,
}

#[derive(Default)]
struct Voice {
    engine: Option<GlobalRef>,
    ready: bool,
    turns: Speech<Utterance>,
    pending: Option<(u64, Utterance)>,
    failed: Option<Instant>,
}

impl Voice {
    fn resting(&self) -> bool {
        self.failed.is_some_and(|at| at.elapsed() < RETRY_AFTER)
    }
}

static VOICE: Mutex<Option<Voice>> = Mutex::new(None);
static PLAYERS: Mutex<Players<Player>> = Mutex::new(Players::new());

fn players() -> MutexGuard<'static, Players<Player>> {
    PLAYERS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with_voice<T>(work: impl FnOnce(&mut Voice) -> T) -> T {
    let mut guard = VOICE.lock().unwrap_or_else(PoisonError::into_inner);

    work(guard.get_or_insert_with(Voice::default))
}

/// Reads a text aloud and answers whether the engine took it.
fn say(env: &mut Env, engine: &JObject, id: u64, utterance: &Utterance) -> Result<bool> {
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
    let identifier = env.new_string(id.to_string())?;
    let status = env
        .call_method(
            engine,
            jni::jni_str!("speak"),
            jni::jni_sig!("(Ljava/lang/CharSequence;ILandroid/os/Bundle;Ljava/lang/String;)I"),
            &[
                JValue::Object(&text),
                JValue::Int(QUEUE_ADD),
                JValue::Object(&JObject::null()),
                JValue::Object(&identifier),
            ],
        )?
        .i()?;

    Ok(status == SPEECH_SUCCESS)
}

/// Reads the text whose turn it is once the engine is ready, and skips one the engine refuses.
fn say_next(env: &mut Env, next: Option<(u64, Utterance)>) -> Result<()> {
    let mut next = next;

    while let Some((id, utterance)) = next {
        let Some(engine) = with_voice(|voice| voice.engine.clone().filter(|_| voice.ready)) else {
            with_voice(|voice| voice.pending = Some((id, utterance)));
            return Ok(());
        };

        if say(env, engine.as_obj(), id, &utterance)? {
            return Ok(());
        }

        next = with_voice(|voice| voice.turns.finished(id));
    }

    Ok(())
}

fn watch_turns(env: &mut Env, engine: &JObject) -> Result<()> {
    let interface = java::framework_class(
        env,
        "android/speech/tts/TextToSpeech$OnUtteranceCompletedListener",
    )?;
    let listener = java::proxy(
        env,
        &interface,
        Arc::new(|env, invocation| {
            let ended = java::element(env, &invocation.arguments, 0)?;
            let ended = java::text(env, &ended)?;

            java::on_main(env, move |env| {
                let next = ended
                    .parse()
                    .ok()
                    .and_then(|id| with_voice(|voice| voice.turns.finished(id)));
                say_next(env, next)
            })?;
            Ok(JObject::null())
        }),
    )?;
    env.call_method(
        engine,
        jni::jni_str!("setOnUtteranceCompletedListener"),
        jni::jni_sig!("(Landroid/speech/tts/TextToSpeech$OnUtteranceCompletedListener;)I"),
        &[JValue::Object(&listener)],
    )?;

    Ok(())
}

fn give_up_engine(env: &mut Env) -> Result<()> {
    let engine = with_voice(|voice| {
        let engine = voice.engine.take();

        *voice = Voice {
            failed: Some(Instant::now()),
            ..Voice::default()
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

    let (engine, pending) = with_voice(|voice| {
        voice.ready = true;
        (voice.engine.clone(), voice.pending.take())
    });

    if let Some(engine) = engine {
        watch_turns(env, engine.as_obj())?;
    }

    say_next(env, pending)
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
    with_voice(|voice| voice.engine = Some(engine));

    Ok(())
}

pub fn speak(env: &mut Env, sound: Sound, utterance: Utterance) -> Result<()> {
    java::on_main(env, move |env| {
        if with_voice(|voice| voice.resting()) {
            return Ok(());
        }

        let (next, needs_engine) =
            with_voice(|voice| (voice.turns.add(sound, utterance), voice.engine.is_none()));
        say_next(env, next)?;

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

fn release(env: &mut Env, ended: impl IntoIterator<Item = Player>) {
    release_players(env, ended.into_iter().map(|player| player.media));
}

pub(super) fn release_players(env: &mut Env, ended: impl IntoIterator<Item = GlobalRef>) {
    for player in ended {
        let _ = java::attempt(env, |env| {
            env.call_method(
                player.as_obj(),
                jni::jni_str!("release"),
                jni::jni_sig!("()V"),
                &[],
            )
        });
    }
}

fn set_volume(env: &mut Env, player: &JObject, volume: f32) -> Result<()> {
    env.call_method(
        player,
        jni::jni_str!("setVolume"),
        jni::jni_sig!("(FF)V"),
        &[JValue::Float(volume), JValue::Float(volume)],
    )?;

    Ok(())
}

fn fade_out(env: &mut Env, player: &Player) -> Result<()> {
    for step in 1..=FADE_STEPS {
        let fading = player.clone();

        java::on_main_after(env, i64::from(step) * FADE_STEP_MS, move |env| {
            if step == FADE_STEPS {
                release(env, [fading]);
                return Ok(());
            }

            let left = 1.0 - f32::from(step) / f32::from(FADE_STEPS);
            set_volume(env, fading.media.as_obj(), fading.volume * left)
        })?;
    }

    Ok(())
}

/// Loads a sound file, ready to start at once.
pub(super) fn open_player(env: &mut Env, volume: f32, path: &str) -> Result<GlobalRef> {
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
    set_volume(env, &player, volume)?;
    env.call_method(&player, jni::jni_str!("prepare"), jni::jni_sig!("()V"), &[])?;

    java::keep(env, &player)
}

fn prepare_player(env: &mut Env, id: u64, volume: f32, path: &str) -> Result<GlobalRef> {
    let player = open_player(env, volume, path)?;
    let interface = java::framework_class(env, "android/media/MediaPlayer$OnCompletionListener")?;
    let listener = java::proxy(
        env,
        &interface,
        Arc::new(move |env, _| {
            let finished = players().finished(id);
            release(env, finished);
            Ok(JObject::null())
        }),
    )?;
    env.call_method(
        player.as_obj(),
        jni::jni_str!("setOnCompletionListener"),
        jni::jni_sig!("(Landroid/media/MediaPlayer$OnCompletionListener;)V"),
        &[JValue::Object(&listener)],
    )?;

    Ok(player)
}

fn start_sound(env: &mut Env, sound: Sound, volume: f32, path: &str) -> Result<()> {
    let id = sound.id;
    let media = prepare_player(env, id, volume, path)?;
    let oldest = players().add(
        sound,
        Player {
            media: media.clone(),
            volume,
        },
    );
    release(env, oldest);
    let started = env.call_method(
        media.as_obj(),
        jni::jni_str!("start"),
        jni::jni_sig!("()V"),
        &[],
    );

    if started.is_err() {
        let unplayed = players().finished(id);
        release(env, unplayed);
    }

    started.map(|_| ())
}

pub fn play_sound(env: &mut Env, sound: Sound, volume_permille: i64, path: String) -> Result<()> {
    java::on_main(env, move |env| {
        let volume = volume_permille as f32 / PERMILLE;

        if let Err(error) = start_sound(env, sound, volume, &path) {
            let described = java::describe_failure(env, &error);
            log(&format!("Failed to play {path}: {described}"));
        }

        Ok(())
    })
}

pub fn stop(env: &mut Env, stop: Stop) -> Result<()> {
    super::score::stop(&stop);

    java::on_main(env, move |env| {
        let ended = players().stop(&stop);

        if stop.fades {
            for player in &ended {
                fade_out(env, player)?;
            }
        } else {
            release(env, ended);
        }

        let (Stopped { is_cut_off, next }, engine) = with_voice(|voice| {
            let stopped = voice.turns.stop(&stop);

            if stopped.is_cut_off {
                voice.pending = None;
            }

            (stopped, voice.engine.clone().filter(|_| voice.ready))
        });

        if let Some(engine) = engine.filter(|_| is_cut_off) {
            env.call_method(
                engine.as_obj(),
                jni::jni_str!("stop"),
                jni::jni_sig!("()I"),
                &[],
            )?;
        }

        say_next(env, next)
    })
}
