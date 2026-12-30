use std::sync::Mutex;

use astral_core::app::pack_sounds::Replaced;
use astral_core::wire::discord_sounds::{astral_discord_sounds_set_filter, on_stop, sound_name};
use astral_core::wire::host_calls::claimed;
use astral_core::wire::host_names;
use astral_core::wire::out::Out;

static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STOPPED: Mutex<Vec<Option<String>>> = Mutex::new(Vec::new());

const VOICE: u16 = 61;
const PLAY_BUNDLED: u16 = 256;
const PLAY: u16 = 259;
const STOP: u16 = 2949;
const STOP_ALL: u16 = 2950;

unsafe fn silence_messages(name: *const u8, length: usize) -> core::ffi::c_int {
    let name =
        String::from_utf8_lossy(unsafe { core::slice::from_raw_parts(name, length) }).into_owned();
    let silenced = name == "message1";
    HEARD.lock().unwrap().push(name);

    core::ffi::c_int::from(silenced)
}

fn frame(module: u16, method: u16, sound: &str) -> Vec<u8> {
    let mut arguments = Out::default();
    arguments.put8(8);
    arguments.put32(1);
    arguments.put16(900);
    arguments.put8(6);
    arguments.put_string(sound.as_bytes());
    let arguments =
        unsafe { core::slice::from_raw_parts(arguments.bytes, arguments.length) }.to_vec();
    let mut frame = vec![1u8, 0];
    frame.extend_from_slice(&module.to_le_bytes());
    frame.extend_from_slice(&u32::from(method).to_le_bytes());
    frame.extend_from_slice(&9u32.to_le_bytes());
    frame.extend_from_slice(&(arguments.len() as u32).to_le_bytes());
    frame.extend_from_slice(&arguments);

    frame
}

fn install_voice_names() {
    host_names::install(vec![
        ("Voice".to_owned(), VOICE),
        ("Voice.playBundledSound".to_owned(), PLAY_BUNDLED),
        ("Voice.playSound".to_owned(), PLAY),
        ("Voice.stopSound".to_owned(), STOP),
        ("Voice.stopAllSounds".to_owned(), STOP_ALL),
    ]);
}

fn claims(frame: &[u8]) -> bool {
    install_voice_names();
    claimed(frame)
}

fn named(frame: &[u8]) -> Option<String> {
    install_voice_names();
    sound_name(frame)
}

#[test]
fn names_bundled_and_file_sounds_by_stem() {
    assert_eq!(
        named(&frame(VOICE, PLAY_BUNDLED, "message1")).as_deref(),
        Some("message1")
    );
    assert_eq!(
        named(&frame(
            VOICE,
            PLAY,
            "/var/containers/Bundle/Discord.app/mute.mp3?v=2"
        ))
        .as_deref(),
        Some("mute")
    );
    assert_eq!(named(&frame(VOICE, STOP, "message1")), None);
}

#[test]
fn plugins_silence_discord_sound_host_calls() {
    astral_discord_sounds_set_filter(Some(silence_messages));
    assert!(claims(&frame(VOICE, PLAY_BUNDLED, "message1")));
    assert!(!claims(&frame(VOICE, PLAY_BUNDLED, "call_ringing")));
    assert!(!claims(&frame(VOICE, STOP, "message1")));
    astral_discord_sounds_set_filter(None);
    assert!(!claims(&frame(VOICE, PLAY_BUNDLED, "message1")));
    assert_eq!(*HEARD.lock().unwrap(), ["message1", "call_ringing"]);
}

fn note_stop(name: Option<&str>) {
    STOPPED.lock().unwrap().push(name.map(str::to_owned));
}

#[test]
fn stops_reach_astral_and_still_reach_discord() {
    on_stop(Some(note_stop));
    assert!(!claims(&frame(VOICE, STOP, "call_ringing")));
    assert!(!claims(&frame(VOICE, STOP_ALL, "")));
    assert!(!claims(&frame(VOICE, PLAY, "call_ringing")));
    on_stop(None);
    assert!(!claims(&frame(VOICE, STOP, "mute")));
    assert_eq!(
        *STOPPED.lock().unwrap(),
        [Some("call_ringing".to_owned()), None]
    );
}

#[test]
fn a_stop_ends_only_the_file_that_replaced_the_sound() {
    let mut replaced = Replaced::new();
    replaced.started("call_ringing", "/packs/ring.mp3");
    replaced.started("message1", "/packs/ping.mp3");
    assert!(replaced.stopped(Some("mute")).is_empty());
    assert_eq!(replaced.stopped(Some("call_ringing")), ["/packs/ring.mp3"]);
    assert!(replaced.stopped(Some("call_ringing")).is_empty());
    assert_eq!(replaced.stopped(None), ["/packs/ping.mp3"]);
    assert!(replaced.stopped(None).is_empty());
}
