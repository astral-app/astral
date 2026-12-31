use core::ptr::NonNull;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, Once, OnceLock, PoisonError};
use std::time::Duration;

use astral_core::app::host::Reply;
use astral_core::support::playing::{Players, Sound, Speech, Stop, Stopped};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, class, define_class, msg_send};
use objc2_foundation::{NSData, NSString, NSURL};

use crate::runtime::shared::Shared;

use super::main_thread::{main_after, main_async};

use super::{
    AUDIO_RETRY, AVAudioSessionCategoryPlayback, AVAudioSessionInterruptionNotification,
    AVAudioSessionMediaServicesWereResetNotification, AVSpeechUtteranceMaximumSpeechRate,
    AVSpeechUtteranceMinimumSpeechRate, BOUNDARY_IMMEDIATE, KEEP_ALIVE_PLAYER, KEEP_ALIVE_WANTED,
    MIX_WITH_OTHERS, PERMILLE, SILENCE_SAMPLE_RATE, UIApplicationDidEnterBackgroundNotification,
    log_line, ns,
};

const SOUND_FADE: Duration = Duration::from_millis(200);

fn silent_audio() -> Vec<u8> {
    let samples = SILENCE_SAMPLE_RATE;
    let mut wave = Vec::new();
    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(36 + samples * 2).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16u32.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&SILENCE_SAMPLE_RATE.to_le_bytes());
    wave.extend_from_slice(&(SILENCE_SAMPLE_RATE * 2).to_le_bytes());
    wave.extend_from_slice(&2u16.to_le_bytes());
    wave.extend_from_slice(&16u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&(samples * 2).to_le_bytes());
    wave.resize(wave.len() + (samples * 2) as usize, 0);

    wave
}

pub(super) fn audio_session() -> Retained<AnyObject> {
    unsafe { msg_send![class!(AVAudioSession), sharedInstance] }
}

pub(super) fn silent_player() -> Option<Retained<AnyObject>> {
    let data = NSData::with_bytes(&silent_audio());
    let failure: *mut *mut AnyObject = core::ptr::null_mut();

    let player: Option<Retained<AnyObject>> = unsafe {
        msg_send![msg_send![class!(AVAudioPlayer), alloc], initWithData: &*data, error: failure]
    };

    let player = player?;
    let _: () = unsafe { msg_send![&*player, setNumberOfLoops: -1isize] };
    let _: () = unsafe { msg_send![&*player, setVolume: 0f32] };

    Some(player)
}

fn play_silence() -> bool {
    let session = audio_session();
    let category: Option<Retained<NSString>> = unsafe { msg_send![&*session, category] };
    let options: usize = unsafe { msg_send![&*session, categoryOptions] };
    let failure: *mut *mut AnyObject = core::ptr::null_mut();
    let playback = unsafe { AVAudioSessionCategoryPlayback };

    if !category.is_some_and(|category| category.isEqualToString(playback))
        || options & MIX_WITH_OTHERS == 0
    {
        let _: bool = unsafe {
            msg_send![&*session, setCategory: playback, withOptions: MIX_WITH_OTHERS, error: failure]
        };
    }

    let _: bool = unsafe { msg_send![&*session, setActive: true, error: failure] };

    KEEP_ALIVE_PLAYER.with_borrow_mut(|player| {
        if player.is_none() {
            *player = silent_player();
        }

        player.as_ref().is_some_and(|player| {
            let playing: bool = unsafe { msg_send![&**player, isPlaying] };
            playing || unsafe { msg_send![&**player, play] }
        })
    })
}

fn watch_audio_session() {
    static WATCHED: Once = Once::new();
    WATCHED.call_once(|| {
        let center: Retained<AnyObject> = unsafe { msg_send![class!(NSNotificationCenter), defaultCenter] };
        let queue: Retained<AnyObject> = unsafe { msg_send![class!(NSOperationQueue), mainQueue] };

        let names = unsafe {
            [
                UIApplicationDidEnterBackgroundNotification,
                AVAudioSessionInterruptionNotification,
                AVAudioSessionMediaServicesWereResetNotification,
            ]
        };

        for name in names {
            let handler = RcBlock::new(|note: NonNull<AnyObject>| {
                let name: Retained<NSString> = unsafe { msg_send![note.as_ref(), name] };

                if name.isEqualToString(unsafe { AVAudioSessionMediaServicesWereResetNotification }) {
                    KEEP_ALIVE_PLAYER.with_borrow_mut(|player| *player = None);
                }

                main_after(AUDIO_RETRY, || {
                    if KEEP_ALIVE_WANTED.load(Ordering::SeqCst) {
                        play_silence();
                    }
                });
            });
            let nothing: *const AnyObject = core::ptr::null();

            let _: Retained<AnyObject> =
                unsafe { msg_send![&*center, addObserverForName: name, object: nothing, queue: &*queue, usingBlock: &*handler] };
        }
    });
}

pub(super) fn set_keep_alive(on: bool) -> bool {
    KEEP_ALIVE_WANTED.store(on, Ordering::SeqCst);

    if !on {
        KEEP_ALIVE_PLAYER.with_borrow_mut(|player| {
            if let Some(player) = player.take() {
                let _: () = unsafe { msg_send![&*player, stop] };
            }
        });
        return true;
    }

    watch_audio_session();

    play_silence()
}

struct Spoken {
    speech: Speech<Shared<AnyObject>>,
    current: Option<(u64, Shared<AnyObject>)>,
}

static PLAYERS: Mutex<Players<Shared<AnyObject>>> = Mutex::new(Players::new());

static SPOKEN: Mutex<Spoken> = Mutex::new(Spoken {
    speech: Speech::new(),
    current: None,
});

fn players() -> MutexGuard<'static, Players<Shared<AnyObject>>> {
    PLAYERS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn spoken() -> MutexGuard<'static, Spoken> {
    SPOKEN.lock().unwrap_or_else(PoisonError::into_inner)
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "AstralSpeechTurns"]
    struct SpeechTurns;

    impl SpeechTurns {
        #[unsafe(method(speechSynthesizer:didFinishSpeechUtterance:))]
        fn did_finish(&self, _synthesizer: &AnyObject, utterance: &AnyObject) {
            speak_next(utterance);
        }

        #[unsafe(method(speechSynthesizer:didCancelSpeechUtterance:))]
        fn did_cancel(&self, _synthesizer: &AnyObject, utterance: &AnyObject) {
            speak_next(utterance);
        }
    }
);

fn synthesizer() -> &'static AnyObject {
    static SYNTHESIZER: OnceLock<(Shared<AnyObject>, Shared<SpeechTurns>)> = OnceLock::new();

    SYNTHESIZER
        .get_or_init(|| {
            let turns: Retained<SpeechTurns> = unsafe { msg_send![SpeechTurns::alloc(), init] };

            let synthesizer: Retained<AnyObject> =
                unsafe { msg_send![class!(AVSpeechSynthesizer), new] };

            let _: () = unsafe { msg_send![&*synthesizer, setDelegate: &*turns] };

            (Shared(synthesizer), Shared(turns))
        })
        .0
        .get()
}

fn say(next: Option<(u64, Shared<AnyObject>)>) {
    let Some((id, utterance)) = next else {
        return;
    };

    let said = utterance.0.clone();
    spoken().current = Some((id, utterance));
    let _: () = unsafe { msg_send![synthesizer(), speakUtterance: &*said] };
}

fn speak_next(ended: &AnyObject) {
    let next = {
        let mut spoken = spoken();
        let ended = spoken
            .current
            .take_if(|(_, utterance)| core::ptr::eq(utterance.get(), ended));

        ended.and_then(|(id, _)| spoken.speech.finished(id))
    };

    say(next);
}

pub(super) fn speak(sound: Sound, rate_permille: i64, text: &str, language: &str) -> Reply {
    let utterance: Retained<AnyObject> =
        unsafe { msg_send![class!(AVSpeechUtterance), speechUtteranceWithString: &*ns(text)] };

    let fraction = (rate_permille as f64 / PERMILLE) as f32;

    let (minimum, maximum) = unsafe {
        (
            AVSpeechUtteranceMinimumSpeechRate,
            AVSpeechUtteranceMaximumSpeechRate,
        )
    };

    let _: () =
        unsafe { msg_send![&*utterance, setRate: minimum + (maximum - minimum) * fraction] };

    if !language.is_empty() {
        let voice: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(AVSpeechSynthesisVoice), voiceWithLanguage: &*ns(language)] };

        let _: () = unsafe { msg_send![&*utterance, setVoice: voice.as_deref()] };
    }

    let utterance = Shared(utterance);

    main_async(move || {
        let next = spoken().speech.add(sound, utterance);
        say(next);
    });

    Reply::Flag(true)
}

fn is_playing(player: &Shared<AnyObject>) -> bool {
    unsafe { msg_send![player.get(), isPlaying] }
}

pub(super) fn end(ended: impl IntoIterator<Item = Shared<AnyObject>>) {
    for player in ended {
        let _: () = unsafe { msg_send![player.get(), stop] };
    }
}

/// Loads a sound file, or logs why iOS cannot play it.
pub(super) fn open_player(path: &str, volume: f32) -> Option<Retained<AnyObject>> {
    let file = NSURL::fileURLWithPath(&ns(path));
    let mut failure: *mut AnyObject = core::ptr::null_mut();

    let player: Option<Retained<AnyObject>> = unsafe {
        msg_send![msg_send![class!(AVAudioPlayer), alloc], initWithContentsOfURL: &*file, error: &mut failure]
    };

    let Some(player) = player else {
        let name = file
            .lastPathComponent()
            .map(|name| name.to_string())
            .unwrap_or_default();
        let reason = unsafe { failure.as_ref() }
            .map(|error| {
                let reason: Retained<NSString> = unsafe { msg_send![error, localizedDescription] };

                reason.to_string()
            })
            .unwrap_or_default();
        log_line(&format!("Failed to play {name}: {reason}"));
        return None;
    };

    let _: () = unsafe { msg_send![&*player, setVolume: volume] };

    Some(player)
}

pub(super) fn play_sound(sound: Sound, volume_permille: i64, path: &str) -> Reply {
    let path = path.to_owned();
    let volume = (volume_permille as f64 / PERMILLE) as f32;
    main_async(move || {
        let Some(player) = open_player(&path, volume) else {
            return;
        };

        let _: bool = unsafe { msg_send![&*player, play] };
        let mut players = players();
        players.take_silent(is_playing);
        end(players.add(sound, Shared(player)));
    });

    Reply::Flag(true)
}

fn fade_out(ended: Vec<Shared<AnyObject>>) {
    for player in &ended {
        let _: () = unsafe {
            msg_send![player.get(), setVolume: 0f32, fadeDuration: SOUND_FADE.as_secs_f64()]
        };
    }

    main_after(SOUND_FADE, move || end(ended));
}

pub(super) fn stop_audio(stop: Stop) -> Reply {
    main_async(move || {
        let mut ended = players().stop(&stop);
        ended.extend(super::score::stop(&stop));

        if stop.fades {
            fade_out(ended);
        } else {
            end(ended);
        }

        let next = {
            let mut spoken = spoken();
            let Stopped { is_cut_off, next } = spoken.speech.stop(&stop);

            if is_cut_off {
                spoken.current = None;
            }

            is_cut_off.then_some(next)
        };

        if let Some(next) = next {
            let _: bool =
                unsafe { msg_send![synthesizer(), stopSpeakingAtBoundary: BOUNDARY_IMMEDIATE] };

            say(next);
        }
    });

    Reply::Done
}
