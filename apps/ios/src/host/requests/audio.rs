use core::ptr::NonNull;
use std::sync::Once;
use std::sync::atomic::Ordering;
use std::time::Duration;

use astral_core::app::host::Reply;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSData, NSString, NSURL};

use crate::runtime::shared::Shared;

use super::main_thread::{main_after, main_async};

use super::{
    AUDIO_RETRY, AVAudioSessionCategoryPlayback, AVAudioSessionInterruptionNotification,
    AVAudioSessionMediaServicesWereResetNotification, AVSpeechUtteranceMaximumSpeechRate,
    AVSpeechUtteranceMinimumSpeechRate, BOUNDARY_IMMEDIATE, CURRENT_PLAYER, KEEP_ALIVE_PLAYER,
    KEEP_ALIVE_WANTED, MIX_WITH_OTHERS, PERMILLE, SILENCE_SAMPLE_RATE, SPEECH,
    UIApplicationDidEnterBackgroundNotification, log_line, ns,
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

fn silent_player() -> Option<Retained<AnyObject>> {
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

fn speech() -> &'static AnyObject {
    SPEECH
        .get_or_init(|| Shared(unsafe { msg_send![class!(AVSpeechSynthesizer), new] }))
        .get()
}

pub(super) fn speak(rate_permille: i64, text: &str, language: &str) -> Reply {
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

    main_async(move || {
        let _: () = unsafe { msg_send![speech(), speakUtterance: &*utterance] };
    });

    Reply::Flag(true)
}

fn keep_player(player: Option<Retained<AnyObject>>) {
    let Ok(mut current) = CURRENT_PLAYER.lock() else {
        return;
    };

    if let Some(previous) = current.take() {
        let _: () = unsafe { msg_send![previous.get(), stop] };
    }

    *current = player.map(Shared);
}

pub(super) fn play_sound(volume_permille: i64, path: &str) -> Reply {
    let file = NSURL::fileURLWithPath(&ns(path));
    let volume = (volume_permille as f64 / PERMILLE) as f32;
    main_async(move || {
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
                    let reason: Retained<NSString> =
                        unsafe { msg_send![error, localizedDescription] };

                    reason.to_string()
                })
                .unwrap_or_default();
            log_line(&format!("Failed to play {name}: {reason}"));
            return;
        };

        let _: () = unsafe { msg_send![&*player, setVolume: volume] };
        keep_player(Some(player.clone()));
        let _: bool = unsafe { msg_send![&*player, play] };
    });

    Reply::Flag(true)
}

fn current_player() -> Option<Retained<AnyObject>> {
    let current = CURRENT_PLAYER.lock().ok()?;

    current.as_ref().map(|player| player.0.clone())
}

fn plays_file(player: &AnyObject, path: &str) -> bool {
    let file: Option<Retained<NSURL>> = unsafe { msg_send![player, url] };

    file.and_then(|file| file.path())
        .is_some_and(|playing| playing.to_string() == path)
}

/// Fades out the file at `path` if it is the one playing.
pub(super) fn stop_sound(path: &str) -> Reply {
    let path = path.to_owned();

    main_async(move || {
        let Some(player) = current_player().filter(|player| plays_file(player, &path)) else {
            return;
        };

        let _: () =
            unsafe { msg_send![&*player, setVolume: 0f32, fadeDuration: SOUND_FADE.as_secs_f64()] };

        main_after(SOUND_FADE, move || {
            if current_player().is_some_and(|current| core::ptr::eq(&*current, &*player)) {
                keep_player(None);
            }
        });
    });

    Reply::Done
}

pub(super) fn stop_audio() -> Reply {
    main_async(|| {
        let _: bool = unsafe { msg_send![speech(), stopSpeakingAtBoundary: BOUNDARY_IMMEDIATE] };
        keep_player(None);
    });

    Reply::Done
}
