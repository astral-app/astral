use core::cell::RefCell;
use core::ffi::c_void;
use core::time::Duration;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use astral_core::app;
use astral_core::app::host::{Bridge, Reply, Request};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{class, msg_send};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSData, NSDictionary, NSString, NSURL};
use serde_json::Value;

use crate::runtime::bridging::json_object;

use app_actions::{
    dismiss_keyboard, environment_facts, file_saved_media, import_backup, insert_composer_text,
    measure_text, open_report, refresh_decorations, refresh_emoji, save_file, type_text,
};

use app_icons::{app_icon_state, set_app_icon};
use audio::{play_sound, set_keep_alive, speak, stop_audio};
use clipboard::{read_clipboard, write_clipboard, write_clipboard_image};
use date_picker::pick_date;

use device::{
    announce, can_open_link, capture_screen, haptic, keep_awake, open_first_link, open_link,
    screen, show_alert, silent_mode,
};

use main_thread::main_async;
use notifications::{dismiss_notifications, notify, read_push_registered};

use presenting::{
    confirm, dismiss_sheets, edit_media, edit_text, open_sheet, pick_file, share_text,
    update_sheet, web_auth,
};

use press::{identify_at, press_identified_view, tap_at};
use secrets::{read_secret, write_secret};

mod ai;
mod app_actions;
mod app_icons;
mod audio;
mod calendar;
mod capture;
mod clipboard;
mod continued_work;
mod date_picker;
mod device;
mod embeddings;
mod haptic_pattern;
mod main_thread;
mod mirror;
mod motion;
mod notifications;
mod own_links;
pub mod presenting;
mod press;
mod score;
mod secrets;
mod speech;
mod vision;

pub(crate) use notifications::hold_next;

const PERMILLE: f64 = 1000.0;
const SILENCE_SAMPLE_RATE: u32 = 8000;
const MAIN_WAIT: Duration = Duration::from_secs(1);
const AUDIO_RETRY: Duration = Duration::from_secs(1);
const CHANNELS_LINK: &str = "https://discord.com/channels/";
const APP_CHANNELS_LINK: &str = "discord://-/channels/";
const LINK_KEY: &str = "astral_link";
const REPLY_KEY: &str = "astral_reply";
const SECRETS_SERVICE: &str = "app.astral.plugin-secrets";
const ICON_PREFIX: &str = "Astral";
const BACKUP_FILE: &str = "astral-backup.toml";
const FILE_SCHEME: &str = "file://";
const VISIBLE_ALPHA: CGFloat = 0.01;
const GESTURE_BEGAN: isize = 1;
const GESTURE_ENDED: isize = 3;
const GESTURE_POSSIBLE: isize = 0;
const TOUCH_UP_INSIDE: usize = 1 << 6;
const BUTTON_TRAIT: u64 = 1;
const MIX_WITH_OTHERS: usize = 1;
const ALERT_SOUND_BADGE: usize = 7;
const NOT_DETERMINED: isize = 0;
const BOUNDARY_IMMEDIATE: isize = 0;
const WHEELS: isize = 1;
const MODE_TIME: isize = 0;
const MODE_DATE: isize = 1;
const MODE_DATE_AND_TIME: isize = 2;
const ACTION_SHEET: isize = 0;
const ACTION_DEFAULT: isize = 0;
const ACTION_CANCEL: isize = 1;
const DATE_PICKER_HEIGHT: CGFloat = 216.0;
const STATUS_SUCCESS: i32 = 0;
const STATUS_ITEM_NOT_FOUND: i32 = -25300;

unsafe extern "C" {
    fn notify_register_check(name: *const core::ffi::c_char, token: *mut i32) -> u32;
    fn notify_get_state(token: i32, state: *mut u64) -> u32;
    fn notify_cancel(token: i32) -> u32;
    static AVAudioSessionCategoryPlayAndRecord: &'static NSString;
    static AVAudioSessionCategoryPlayback: &'static NSString;
    static AVAudioSessionCategoryRecord: &'static NSString;
    static AVAudioSessionInterruptionNotification: &'static NSString;
    static AVAudioSessionMediaServicesWereResetNotification: &'static NSString;
    static UIApplicationDidEnterBackgroundNotification: &'static NSString;
    static AVSpeechUtteranceMinimumSpeechRate: f32;
    static AVSpeechUtteranceMaximumSpeechRate: f32;
    static UIAccessibilityAnnouncementNotification: u32;
    static NSFontAttributeName: &'static NSString;
    static UIFontWeightLight: CGFloat;
    static UIFontWeightRegular: CGFloat;
    static UIFontWeightMedium: CGFloat;
    static UIFontWeightSemibold: CGFloat;
    static UIFontWeightBold: CGFloat;
    static UIFontWeightHeavy: CGFloat;
    static kSecClass: &'static AnyObject;
    static kSecClassGenericPassword: &'static AnyObject;
    static kSecAttrService: &'static AnyObject;
    static kSecAttrAccount: &'static AnyObject;
    static kSecReturnData: &'static AnyObject;
    static kSecMatchLimit: &'static AnyObject;
    static kSecMatchLimitOne: &'static AnyObject;
    static kSecValueData: &'static AnyObject;
    static kSecAttrAccessible: &'static AnyObject;
    static kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly: &'static AnyObject;
    fn NSLog(format: &NSString, ...);
    fn UIAccessibilityPostNotification(notification: u32, argument: *const AnyObject);
    fn SecItemCopyMatching(query: *const AnyObject, result: *mut *mut AnyObject) -> i32;
    fn SecItemAdd(query: *const AnyObject, result: *mut *mut AnyObject) -> i32;
    fn SecItemUpdate(query: *const AnyObject, attributes: *const AnyObject) -> i32;
    fn SecItemDelete(query: *const AnyObject) -> i32;
    fn class_getInstanceVariable(
        class: *const AnyClass,
        name: *const core::ffi::c_char,
    ) -> *const c_void;
    fn object_getIvar(object: *const AnyObject, ivar: *const c_void) -> *mut AnyObject;
}

static KEEP_ALIVE_WANTED: AtomicBool = AtomicBool::new(false);
static PUSH_REGISTERED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static KEEP_ALIVE_PLAYER: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

fn ns(text: &str) -> Retained<NSString> {
    NSString::from_str(text)
}

fn system_log(line: &str) {
    unsafe { NSLog(&ns("astral %@"), &*ns(line)) };
}

fn log_line(line: &str) {
    system_log(line);
    app::developer_log(line);
}

fn optional_text(text: *mut NSString) -> Option<String> {
    unsafe { text.as_ref() }.map(ToString::to_string)
}

fn dictionary(json: &str) -> Option<Retained<NSDictionary>> {
    json_object(json).and_then(|object| object.downcast::<NSDictionary>().ok())
}

fn dictionary_of(value: &Value) -> Option<Retained<NSDictionary>> {
    dictionary(&value.to_string())
}

fn application() -> Retained<AnyObject> {
    unsafe { msg_send![class!(UIApplication), sharedApplication] }
}

fn pasteboard() -> Retained<AnyObject> {
    unsafe { msg_send![class!(UIPasteboard), generalPasteboard] }
}

fn url(text: &str) -> Option<Retained<NSURL>> {
    NSURL::URLWithString(&ns(text))
}

fn open_url(link: &NSURL) {
    if own_links::opened_in_app(link) {
        return;
    }

    let options = NSDictionary::<NSString, AnyObject>::new();
    let nothing: *const AnyObject = core::ptr::null();

    let _: () = unsafe {
        msg_send![&*application(), openURL: link, options: &*options, completionHandler: nothing]
    };
}

fn app_link(link: &str) -> String {
    link.strip_prefix(CHANNELS_LINK).map_or_else(
        || link.to_owned(),
        |rest| format!("{APP_CHANNELS_LINK}{rest}"),
    )
}

fn answer(request: &Request) -> Reply {
    use crate::host::network_filter as network;

    match *request {
        Request::ShowAlert { title, message } => show_alert(title, message),
        Request::ShowTooltip { text } => {
            crate::phoenix::tooltips::astral_show_tooltip(&ns(text));
            Reply::Done
        }
        Request::TriggerHaptic { strength } => haptic(strength),
        Request::PlayHaptics { events } => haptic_pattern::haptic_pattern(events),
        Request::WriteClipboard { value } => write_clipboard(value),
        Request::ReadClipboard => read_clipboard(),
        Request::WriteClipboardImage { data, mime } => write_clipboard_image(data, mime),
        Request::OpenUrl { url } => open_link(url),
        Request::OpenFirstUrl { urls } => open_first_link(urls),
        Request::CanOpenUrl { url } => can_open_link(url),
        Request::Notify { delay_ms, notice } => notify(delay_ms, notice),
        Request::Speak {
            rate_permille,
            text,
            language,
            sound,
        } => speak(sound.clone(), rate_permille, text, language),
        Request::PlaySound {
            volume_permille,
            path,
            sound,
        } => play_sound(sound.clone(), volume_permille, path),
        Request::PlayScore { score } => score::play(score),
        Request::StopAudio { stop } => stop_audio(stop.clone()),
        Request::WebAuth {
            request,
            url,
            callback_url,
        } => web_auth(request, url, callback_url),
        Request::CancelWebAuth { request } => {
            crate::host::browser_auth::astral_cancel_plugin_web_auth(request);
            Reply::Done
        }
        Request::Confirm { request, question } => confirm(request, question),
        Request::OpenSheet { sheet, spec } => open_sheet(sheet, spec),
        Request::UpdateSheet { sheet, spec } => update_sheet(sheet, spec),
        Request::CloseSheet { sheet } => {
            crate::interface::plugin_sheet::astral_close_sheet(sheet);
            Reply::Done
        }
        Request::PickFile {
            request,
            extensions,
        } => pick_file(request, extensions),
        Request::CancelFilePick { request } => {
            crate::interface::file_picker::astral_cancel_plugin_file(request);
            Reply::Done
        }
        Request::FetchPickedMedia { limit } => {
            crate::interface::picked_media::astral_fetch_picked_media(
                usize::try_from(limit).unwrap_or(usize::MAX),
            );
            Reply::Done
        }
        Request::FindPickedVideo { url, source } => {
            crate::interface::picked_media::astral_find_picked_video(url, source);
            Reply::Done
        }
        Request::IdentifyAt { x, y } => {
            main_async(move || app::node_pick::answered(identify_at(x, y)));
            Reply::Done
        }
        Request::TapAt { x, y, hold } => {
            main_async(move || app::node_pick::answered(tap_at(x, y, hold)));
            Reply::Done
        }
        Request::PressNode {
            identifier,
            prefix,
            after,
            label,
        } => {
            let identifier = identifier.to_owned();
            let label = label.to_owned();
            let after = usize::try_from(after).unwrap_or(0);
            let locate = astral_core::app::press_outcome::locating();
            astral_core::app::press_outcome::queued();
            main_async(move || {
                let (matched, point) =
                    press_identified_view(&identifier, prefix, after, &label, locate);
                astral_core::app::press_outcome::finished(matched, point);

                if !matched && !locate {
                    astral_core::app::developer_log(&format!(
                        "astral.ui.press: no control matched {identifier}"
                    ));
                }
            });
            Reply::Flag(true)
        }
        Request::InsertComposerText { text, replace } => insert_composer_text(text, replace),
        Request::TypeText { text } => type_text(text),
        Request::DismissKeyboard => dismiss_keyboard(),
        Request::DispatchGateway { message } => {
            Reply::Flag(network::astral_dispatch_local_gateway_event(&ns(message)).as_bool())
        }
        Request::DispatchGatewayMany { messages } => Reply::Flag(
            messages
                .lines()
                .map(|message| network::astral_dispatch_local_gateway_event(&ns(message)).as_bool())
                .fold(true, |all, sent| all && sent),
        ),
        Request::SendGateway { message } => {
            Reply::Flag(network::astral_send_gateway_frame(&ns(message)).as_bool())
        }
        Request::RefreshEmoji => refresh_emoji(),
        Request::AppIcons => app_icon_state(),
        Request::SetAppIcon { name } => set_app_icon(name),
        Request::OpenReport { text, url } => open_report(text, url),
        Request::ExportBackup => {
            save_file(BACKUP_FILE, astral_core::app::export_backup().as_bytes())
        }
        Request::SaveFile { name, contents } => save_file(name, contents),
        Request::ImportBackup => import_backup(),
        Request::RestartGatewaySession => {
            network::astral_restart_gateway_session();
            Reply::Done
        }
        Request::EditText {
            request,
            title,
            value,
            maximum,
            verbatim,
        } => edit_text(request, title, value, maximum, verbatim),
        Request::EnvironmentFacts => environment_facts(),
        Request::DiscordRequest {
            request,
            method,
            path,
            body,
        } => {
            network::astral_send_discord_request(request, &ns(method), &ns(path), &ns(body));
            Reply::Done
        }
        Request::KeepAlive { on } => {
            main_async(move || {
                set_keep_alive(on);
            });
            Reply::Flag(true)
        }
        Request::ContinueWork { request, title } => continued_work::start(request, title),
        Request::ReportWork {
            request,
            title,
            permille,
            subtitle,
        } => continued_work::report(request, title, permille, subtitle),
        Request::EndWork { request, success } => continued_work::end(request, success),
        Request::OfferPick { name, data } => Reply::Flag(
            crate::interface::pick_offer::astral_offer_pick(&NSData::with_bytes(data), &ns(name))
                .as_bool(),
        ),
        Request::DismissSheets => dismiss_sheets(),
        Request::SetAudioRate { rate_permille } => Reply::Flag(
            crate::interface::audio_rate::astral_set_audio_rate(
                (rate_permille as f64 / PERMILLE) as f32,
            )
            .as_bool(),
        ),
        Request::SetMotion { rate } => motion::set_motion(rate),
        Request::PinShortcut { .. } => Reply::Unsupported,
        Request::PickPhoto { request, max_side } => capture::pick_photo(request, max_side),
        Request::CapturePhoto {
            request,
            front,
            max_side,
        } => capture::capture_photo(request, front, max_side),
        Request::RecordAudio { request, seconds } => capture::record_audio(request, seconds),
        Request::StopRecording { request } => capture::stop_recording(request),
        Request::CancelCapture { request } => capture::cancel(request),
        Request::KeepAwake { on } => keep_awake(on),
        Request::LinksOpenElsewhere
        | Request::InstallPart { .. }
        | Request::CanCloseUnnoticed
        | Request::OnMeteredNetwork => Reply::Flag(false),
        Request::OpenLinkSettings => Reply::Unsupported,
        Request::SilentMode => Reply::Flag(silent_mode()),
        Request::DismissNotifications { dismissal } => dismiss_notifications(dismissal),
        Request::SetGlass { glass } => Reply::Flag(crate::interface::glass::follow(glass)),
        Request::PrivacyScreen { on } => {
            crate::host::privacy_screen::set(on);
            Reply::Flag(true)
        }
        Request::FpsOverlay { on } => {
            crate::interface::fps_overlay::astral_show_fps_overlay(Bool::new(on));
            Reply::Flag(true)
        }
        Request::CountScrollFrames => {
            crate::interface::scroll_frames::count();
            Reply::Flag(true)
        }
        Request::SetCutout { visible } => {
            crate::phoenix::dynamic_cutout::astral_set_dynamic_cutout_enabled(Bool::new(visible));
            Reply::Flag(true)
        }
        Request::PickDate { request, question } => pick_date(request, question),
        Request::EditMedia { request, url } => edit_media(request, url),
        Request::AddToCalendar { entry } => calendar::add(&entry),
        Request::ShareText { text } => share_text(text),
        Request::MeasureText {
            text,
            size_permille,
            weight,
        } => measure_text(text, size_permille, weight),
        Request::PictureInPicture { width, height } => Reply::Flag(
            crate::interface::picture_in_picture::astral_start_picture_in_picture(
                width as CGFloat,
                height as CGFloat,
            )
            .as_bool(),
        ),
        Request::RefreshDecorations => refresh_decorations(),
        Request::RefreshSettings => Reply::Done,
        Request::Announce { text } => announce(text),
        Request::ReadSecret { name } => read_secret(name),
        Request::WriteSecret { name, value } => write_secret(name, value),
        Request::Screen => screen(),
        Request::CaptureScreen => capture_screen(),
        Request::MirrorStart {
            frames_per_second,
            bits_per_second,
            longest_side,
        } => Reply::Flag(mirror::start(
            frames_per_second,
            bits_per_second,
            longest_side,
        )),
        Request::MirrorStop => {
            mirror::stop();
            Reply::Done
        }
        Request::AiAvailability => ai::availability(),
        Request::SetIntents { intents } => crate::host::intents::publish(intents),
        Request::VisionText {
            request,
            data,
            fast,
        } => vision::recognize_text(request, data, fast),
        Request::SpeechAvailability { language } => speech::availability(language),
        Request::SpeechTranscribe {
            request,
            data,
            format,
            language,
        } => speech::transcribe(request, data, format, language),
        Request::AiGenerate {
            request,
            prompt,
            instructions,
            maximum_tokens,
            spec,
        } => ai::generate(request, prompt, instructions, maximum_tokens, spec),
        Request::InjectGateway { message } => {
            Reply::Flag(network::astral_inject_gateway_message(&ns(message)).as_bool())
        }
        Request::FileSavedMedia { album, since_ms } => file_saved_media(album, since_ms),
        Request::TextEmbeddings { texts } => embeddings::text_embeddings(texts),
        Request::BrowseBridges { seconds } => crate::host::bridge_browser::browse(seconds),
    }
}

struct IosBridge;

impl Bridge for IosBridge {
    fn deliver(&self, bytes: &[u8]) {
        crate::phoenix::settings::astral_phoenix_deliver(bytes.as_ptr(), bytes.len());
    }

    fn request(&self, request: Request) -> Reply {
        autoreleasepool(|_| answer(&request))
    }

    fn log(&self, line: &str) {
        system_log(line);
    }

    fn wake_tweens(&self) {
        crate::phoenix::settings::wake_tweens();
    }
}

pub fn attach() {
    main_async(|| {
        read_push_registered();
    });
    app_icons::prime_icon_state();
    app::state::share_wire_lock(
        crate::phoenix::settings::astral_phoenix_lock_wire,
        crate::phoenix::settings::astral_phoenix_unlock_wire,
    );
    app::set_bridge(Arc::new(IosBridge));
}
