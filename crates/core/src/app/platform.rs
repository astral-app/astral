use crate::support::playing::{Sound, Stop};
use crate::support::question::{DateQuestion, Question};
use core::ffi::c_char;
use std::path::Path;

use serde_json::{Value, json};

use super::host::{self, Reply, Request};
use super::notices::{Dismissal, Notice};
use super::reports;
use super::state::{REFRESH_DECORATIONS, signing_key};
use crate::support::bridge::{AstralRustString, bytes};

const PERMILLE: f64 = 1000.0;

#[derive(Clone, Copy)]
enum Method {
    Has,
    ShowToast,
    CloseToast,
    ShowTooltip,
    ShowAlert,
    WriteClipboard,
    ReadClipboard,
    WriteClipboardImage,
    OpenUrl,
    TriggerHaptic,
    PlayHaptics,
    Announce,
    ReadSecret,
    WriteSecret,
    Speak,
    PlaySound,
    PlayScore,
    StopAudio,
    Notify,
    ScrollToMessage,
    FocusComposer,
    InsertComposerText,
    RefreshDecorations,
    RefreshParts,
    WakeTweens,
    Environment,
    DeveloperLog,
    RecordFailure,
    VerifySignature,
    NetworkRequest,
    NetworkStream,
    DiscordRequest,
    CancelNetworkRequest,
    Confirm,
    OpenSheet,
    UpdateSheet,
    CloseSheet,
    PressNode,
    RenderImage,
    PickFile,
    CancelFilePick,
    WebAuth,
    CancelWebAuth,
    DispatchGateway,
    DispatchGatewayMany,
    SendGateway,
    PickedMedia,
    PickedVideoUrl,
    KeepAlive,
    ContinueWork,
    ReportWork,
    EndWork,
    PushRegistered,
    OfferPick,
    DismissSheets,
    PictureInPicture,
    SetAudioRate,
    KeepAwake,
    PrivacyScreen,
    DismissNotifications,
    SilentMode,
    AppIcons,
    SetAppIcon,
    AddHomeIcon,
    AddThemePicture,
    SetCutout,
    PickDate,
    EditMedia,
    ShareText,
    AddToCalendar,
    MeasureText,
    Screen,
    AiAvailability,
    AiGenerate,
    VisionText,
    SetIntents,
    SetMotion,
    CapturePhoto,
    RecordAudio,
    StopRecording,
    CancelCapture,
    SpeechAvailability,
    SpeechTranscribe,
}

impl Method {
    fn parse(name: &str) -> Option<Method> {
        Some(match name {
            "has" => Method::Has,
            "showToast" => Method::ShowToast,
            "closeToast" => Method::CloseToast,
            "showTooltip" => Method::ShowTooltip,
            "showAlert" => Method::ShowAlert,
            "writeClipboard" => Method::WriteClipboard,
            "readClipboard" => Method::ReadClipboard,
            "writeClipboardImage" => Method::WriteClipboardImage,
            "openURL" => Method::OpenUrl,
            "triggerHaptic" => Method::TriggerHaptic,
            "playHaptics" => Method::PlayHaptics,
            "announce" => Method::Announce,
            "readSecret" => Method::ReadSecret,
            "writeSecret" => Method::WriteSecret,
            "speak" => Method::Speak,
            "aiAvailability" => Method::AiAvailability,
            "aiGenerate" => Method::AiGenerate,
            "visionText" => Method::VisionText,
            "setIntents" => Method::SetIntents,
            "setMotion" => Method::SetMotion,
            "capturePhoto" => Method::CapturePhoto,
            "recordAudio" => Method::RecordAudio,
            "stopRecording" => Method::StopRecording,
            "cancelCapture" => Method::CancelCapture,
            "speechAvailability" => Method::SpeechAvailability,
            "speechTranscribe" => Method::SpeechTranscribe,
            "playSound" => Method::PlaySound,
            "playScore" => Method::PlayScore,
            "stopAudio" => Method::StopAudio,
            "notify" => Method::Notify,
            "scrollToMessage" => Method::ScrollToMessage,
            "focusComposer" => Method::FocusComposer,
            "insertComposerText" => Method::InsertComposerText,
            "refreshDecorations" => Method::RefreshDecorations,
            "refreshParts" => Method::RefreshParts,
            "wakeTweens" => Method::WakeTweens,
            "environment" => Method::Environment,
            "developerLog" => Method::DeveloperLog,
            "recordFailure" => Method::RecordFailure,
            "verifySignature" => Method::VerifySignature,
            "networkRequest" => Method::NetworkRequest,
            "networkStream" => Method::NetworkStream,
            "discordRequest" => Method::DiscordRequest,
            "cancelNetworkRequest" => Method::CancelNetworkRequest,
            "confirm" => Method::Confirm,
            "openSheet" => Method::OpenSheet,
            "updateSheet" => Method::UpdateSheet,
            "closeSheet" => Method::CloseSheet,
            "pressNode" => Method::PressNode,
            "renderImage" => Method::RenderImage,
            "pickFile" => Method::PickFile,
            "cancelFilePick" => Method::CancelFilePick,
            "webAuth" => Method::WebAuth,
            "cancelWebAuth" => Method::CancelWebAuth,
            "dispatchGateway" => Method::DispatchGateway,
            "dispatchGatewayMany" => Method::DispatchGatewayMany,
            "sendGateway" => Method::SendGateway,
            "pickedMedia" => Method::PickedMedia,
            "pickedVideoURL" => Method::PickedVideoUrl,
            "keepAlive" => Method::KeepAlive,
            "continueWork" => Method::ContinueWork,
            "reportWork" => Method::ReportWork,
            "endWork" => Method::EndWork,
            "pushRegistered" => Method::PushRegistered,
            "offerPick" => Method::OfferPick,
            "dismissSheets" => Method::DismissSheets,
            "pictureInPicture" => Method::PictureInPicture,
            "setAudioRate" => Method::SetAudioRate,
            "keepAwake" => Method::KeepAwake,
            "privacyScreen" => Method::PrivacyScreen,
            "dismissNotifications" => Method::DismissNotifications,
            "silentMode" => Method::SilentMode,
            "appIcons" => Method::AppIcons,
            "setAppIcon" => Method::SetAppIcon,
            "addHomeIcon" => Method::AddHomeIcon,
            "addThemePicture" => Method::AddThemePicture,
            "setCutout" => Method::SetCutout,
            "pickDate" => Method::PickDate,
            "editMedia" => Method::EditMedia,
            "shareText" => Method::ShareText,
            "addToCalendar" => Method::AddToCalendar,
            "measureText" => Method::MeasureText,
            "screen" => Method::Screen,
            _ => return None,
        })
    }

    fn advertised(name: &str) -> bool {
        matches!(
            Method::parse(name),
            Some(
                Method::Confirm
                    | Method::PickDate
                    | Method::EditMedia
                    | Method::OpenSheet
                    | Method::PickFile
                    | Method::WebAuth
                    | Method::NetworkRequest
                    | Method::NetworkStream
                    | Method::DiscordRequest
                    | Method::DispatchGateway
                    | Method::DispatchGatewayMany
                    | Method::SendGateway
            )
        )
    }
}

const PROMPT_WAITS: usize = 10;

fn prompt_can_wait() -> bool {
    static WAITED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    WAITED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < PROMPT_WAITS
}

struct Arguments<'a>(&'a Value);

impl Arguments<'_> {
    fn at(&self, index: usize) -> &Value {
        self.0.get(index).unwrap_or(&Value::Null)
    }

    fn text(&self, index: usize) -> &str {
        self.at(index).as_str().unwrap_or_default()
    }

    fn flag(&self, index: usize) -> bool {
        self.at(index).as_bool().unwrap_or(false)
    }

    fn number(&self, index: usize) -> f64 {
        self.at(index).as_f64().unwrap_or(0.0)
    }

    fn sound(&self, index: usize) -> Sound {
        Sound {
            owner: self.text(index).to_owned(),
            id: self.identifier(index + 1),
        }
    }

    fn identifier(&self, index: usize) -> u64 {
        let value = self.at(index);
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
            .unwrap_or(0)
    }
}

fn value(value: Value) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("value".to_owned(), value);
    Value::Object(fields)
}

fn open_url(url: &str) -> Value {
    if let Some(page) = super::links::discord_settings_page(url) {
        super::links::open_discord_settings(&page);
        return value(json!(true));
    }

    flag(&host::request(Request::OpenUrl { url }))
}

fn done() -> Value {
    value(Value::Null)
}

fn flag(reply: &Reply) -> Value {
    value(json!(reply.flag()))
}

fn optional_text(text: Option<String>) -> Value {
    value(text.map_or(Value::Null, Value::String))
}

fn threw() -> Value {
    json!({ "threw": true })
}

fn missing() -> Value {
    json!({ "missing": true })
}

fn slot_index(slot: &str) -> Option<u64> {
    slot.get(1..)
        .and_then(|digits| digits.parse::<u64>().ok())
        .filter(|index| *index > 0)
        .map(|index| index - 1)
}

fn picked_media(slot: &str) -> Value {
    let Some(index) = slot_index(slot) else {
        return value(Value::Null);
    };

    let entry = super::picked_media::entry(index, |limit| {
        host::request(Request::FetchPickedMedia { limit });
    });
    value(
        entry
            .as_ref()
            .map_or(Value::Null, super::picked_media::describe),
    )
}

fn picked_video(slot: &str) -> Value {
    let Some(index) = slot_index(slot) else {
        return value(Value::Null);
    };

    let url = super::picked_media::video_url(index, |url, source| {
        host::request(Request::FindPickedVideo { url, source });
    });

    optional_text(url)
}

pub fn picked_media_fetched(entries: &str) {
    if super::picked_media::fetched(entries) {
        refresh_decorations();
    }
}

pub fn picked_video_found(url: &str, file: Option<&str>) {
    if super::picked_media::found(url, file) {
        refresh_decorations();
    }
}

const REFRESH_RESEND_MS: u64 = 100;

static LAST_REFRESH_REQUEST_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn should_request_refresh(already_pending: bool, last_ms: u64, now_ms: u64) -> bool {
    !already_pending || now_ms.saturating_sub(last_ms) >= REFRESH_RESEND_MS
}

pub fn request_decoration_refresh() {
    refresh_decorations();
}

fn refresh_decorations() {
    crate::lua::host::nodes::forget_decorations();
    crate::wire::patch::refresh_all_node_patches();
    crate::wire::refresh_scope::widen();
    ask_for_refresh();
}

pub(super) fn ask_for_refresh() {
    use std::sync::atomic::Ordering;
    let already_pending = REFRESH_DECORATIONS.swap(true, Ordering::AcqRel);
    let now_ms = u64::try_from(crate::support::bridge::epoch_ms()).unwrap_or_default();

    if should_request_refresh(
        already_pending,
        LAST_REFRESH_REQUEST_MS.load(Ordering::Acquire),
        now_ms,
    ) {
        LAST_REFRESH_REQUEST_MS.store(now_ms, Ordering::Release);
        host::request(Request::RefreshDecorations);
    }
}

fn play_haptics(encoded: &str) -> Value {
    let Ok(raw) = serde_json::from_str::<Vec<crate::lua::host::haptics::HapticEvent>>(encoded)
    else {
        return Value::Bool(false);
    };

    let Ok(events) = crate::lua::host::haptics::normalized(&raw) else {
        return Value::Bool(false);
    };

    flag(&host::request(Request::PlayHaptics { events: &events }))
}

fn play_score(encoded: &str) -> Value {
    serde_json::from_str(encoded).map_or_else(
        |_| value(json!(false)),
        |score| flag(&host::request(Request::PlayScore { score: &score })),
    )
}

fn copy_image(arguments: &Arguments) -> Value {
    let Some(data) = crate::lua::host::install::decode_base64(arguments.text(0)) else {
        return value(json!(false));
    };

    flag(&host::request(Request::WriteClipboardImage {
        data: &data,
        mime: arguments.text(1),
    }))
}

fn recognize_text(arguments: &Arguments) -> Value {
    let Some(data) = crate::lua::host::install::decode_base64(arguments.text(1)) else {
        return value(json!(false));
    };

    flag(&host::request(Request::VisionText {
        request: arguments.identifier(0),
        data: &data,
        fast: arguments.text(2) == "fast",
    }))
}

fn transcribe(arguments: &Arguments) -> Value {
    let Some(data) = crate::lua::host::install::decode_base64(arguments.text(1)) else {
        return value(json!(false));
    };

    flag(&host::request(Request::SpeechTranscribe {
        request: arguments.identifier(0),
        data: &data,
        format: arguments.text(2),
        language: arguments.text(3),
    }))
}

fn offer_pick(arguments: &Arguments) -> Value {
    let Some(data) = crate::lua::host::install::decode_base64(arguments.text(0)) else {
        return value(json!(false));
    };

    flag(&host::request(Request::OfferPick {
        name: arguments.text(1),
        data: &data,
    }))
}

fn verify_signature(directory: &str, main: &str) -> bool {
    if !Path::new(directory).join("signature").is_file() {
        return false;
    }

    let digest = |contents: &[u8]| {
        crate::support::crypto::hex(&crate::support::crypto::sha256(contents)).into_bytes()
    };

    let verified_by = |key: &str| {
        crate::plugins::signature_cache::verified(key.as_bytes(), directory, main, || {
            crate::plugins::signatures::verify_directory(
                key.as_bytes(),
                directory.as_bytes(),
                main,
                digest,
            )
        })
    };

    let identifier = directory.rsplit('/').next().unwrap_or(directory);
    let pinned = crate::plugins::signers::signer(identifier);
    let trusted = crate::plugins::repositories::trusted_keys();
    let accepted =
        crate::plugins::signers::accepted(pinned.as_deref(), signing_key(), &trusted, verified_by);

    if let Some(key) = accepted {
        crate::plugins::signers::record(identifier, key);
    }

    accepted.is_some()
}

fn render_image(spec: &Value) -> Value {
    let png = crate::render::image::render(spec);
    value(png.map_or(Value::Null, |png| {
        json!(crate::lua::host::install::encode_base64(&png))
    }))
}

fn measured_width(reply: Reply) -> Value {
    let width = reply
        .into_text()
        .and_then(|text| text.trim().parse::<f64>().ok());
    value(width.map_or(Value::Null, |width| json!(width)))
}

fn json_reply(reply: Reply) -> Value {
    reply
        .into_text()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null)
}

fn scaled(value: f64) -> i64 {
    (value * PERMILLE) as i64
}

fn dispatch(method: Method, arguments: &Arguments) -> Value {
    match method {
        Method::Has => value(json!(Method::advertised(arguments.text(0)))),
        Method::ShowToast => {
            super::toasts::show(arguments.identifier(0), arguments.at(1));
            done()
        }
        Method::CloseToast => {
            super::toasts::close(arguments.identifier(0));
            done()
        }
        Method::ShowTooltip => {
            host::request(Request::ShowTooltip {
                text: arguments.text(0),
            });
            done()
        }
        Method::ShowAlert => {
            host::request(Request::ShowAlert {
                title: arguments.text(0),
                message: arguments.text(1),
            });
            done()
        }
        Method::WriteClipboard => flag(&host::request(Request::WriteClipboard {
            value: arguments.text(0),
        })),
        Method::ReadClipboard => optional_text(host::request(Request::ReadClipboard).into_text()),
        Method::WriteClipboardImage => copy_image(arguments),
        Method::OpenUrl => open_url(arguments.text(0)),
        Method::TriggerHaptic => flag(&host::request(Request::TriggerHaptic {
            strength: arguments.text(0),
        })),
        Method::PlayHaptics => play_haptics(arguments.text(0)),
        Method::Announce => flag(&host::request(Request::Announce {
            text: arguments.text(0),
        })),
        Method::ReadSecret => optional_text(
            host::request(Request::ReadSecret {
                name: &crate::plugins::signers::secret_name(arguments.text(0)),
            })
            .into_text(),
        ),
        Method::WriteSecret => flag(&host::request(Request::WriteSecret {
            name: &crate::plugins::signers::secret_name(arguments.text(0)),
            value: arguments.text(1),
        })),
        Method::Speak => flag(&host::request(Request::Speak {
            rate_permille: scaled(arguments.number(2)),
            text: arguments.text(0),
            language: arguments.text(1),
            sound: &arguments.sound(3),
        })),
        Method::PlaySound => flag(&host::request(Request::PlaySound {
            volume_permille: scaled(arguments.number(1)),
            path: arguments.text(0),
            sound: &arguments.sound(2),
        })),
        Method::PlayScore => play_score(arguments.text(0)),
        Method::StopAudio => {
            host::request(Request::StopAudio {
                stop: &Stop {
                    owner: arguments.text(0).to_owned(),
                    id: arguments.at(1).as_u64(),
                    fades: false,
                },
            });
            done()
        }
        Method::Notify => {
            let notice = Notice {
                id: arguments.text(0).to_owned(),
                title: arguments.text(1).to_owned(),
                body: arguments.text(2).to_owned(),
                link: arguments.text(4).to_owned(),
                reply: serde_json::from_value(arguments.at(5).clone()).unwrap_or_default(),
                group: arguments.text(6).to_owned(),
                image: arguments.text(7).to_owned(),
                ..Notice::default()
            };

            let delay = u64::try_from(scaled(arguments.number(3))).unwrap_or_default();
            flag(&super::notices::post(
                std::time::Duration::from_millis(delay),
                notice,
            ))
        }
        Method::DismissNotifications => flag(&super::notices::dismiss(&Dismissal {
            prefix: arguments.text(0).to_owned(),
            id: arguments.text(1).to_owned(),
            group: arguments.text(2).to_owned(),
        })),
        Method::ScrollToMessage => {
            let align = std::ffi::CString::new(arguments.text(2)).unwrap_or_default();
            let scrolled = unsafe {
                crate::wire::commands::astral_wire_scroll_to_message(
                    arguments.identifier(0),
                    core::ffi::c_int::from(arguments.flag(1)),
                    align.as_ptr(),
                )
            } != 0;

            if scrolled {
                refresh_decorations();
            }

            value(json!(scrolled))
        }
        Method::FocusComposer => {
            let focused = crate::wire::commands::astral_wire_focus_composer(
                core::ffi::c_int::from(arguments.flag(0)),
            ) != 0;

            if focused {
                refresh_decorations();
            }

            value(json!(focused))
        }
        Method::InsertComposerText => flag(&host::request(Request::InsertComposerText {
            text: arguments.text(0),
            replace: arguments.flag(1),
        })),
        Method::RefreshDecorations => {
            refresh_decorations();
            done()
        }
        Method::RefreshParts => {
            ask_for_refresh();
            done()
        }
        Method::WakeTweens => {
            host::wake_tweens();
            done()
        }
        Method::Environment => value(reports::environment()),
        Method::DeveloperLog => {
            host::log(arguments.text(0));
            crate::app::dev_server::append_log(arguments.text(0));
            done()
        }
        Method::RecordFailure => {
            reports::record_plugin_failure(
                arguments.text(0),
                arguments.text(1),
                arguments.text(2),
                arguments.text(3),
            );
            done()
        }
        Method::VerifySignature => value(json!(verify_signature(
            arguments.text(0),
            arguments.text(1)
        ))),
        Method::NetworkRequest | Method::NetworkStream
            if super::kept_requests::takes(arguments.identifier(0), arguments.at(1)) =>
        {
            done()
        }
        Method::NetworkRequest => {
            let complete: fn(u64, &Value) = crate::lua::host::complete_network_request;

            if crate::network::http::start(
                arguments.identifier(0),
                arguments.at(1).clone(),
                complete,
            ) {
                done()
            } else {
                threw()
            }
        }
        Method::NetworkStream => {
            let event: fn(u64, &Value) = crate::lua::host::network_stream_event;
            let complete: fn(u64, &Value) = crate::lua::host::complete_network_request;

            if crate::network::http::stream(
                arguments.identifier(0),
                arguments.at(1).clone(),
                event,
                complete,
            ) {
                done()
            } else {
                threw()
            }
        }
        Method::DiscordRequest => {
            let options = arguments.at(1);

            let text = |name: &str| {
                options
                    .get(name)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            };

            if super::discord::send(
                arguments.identifier(0),
                text("method"),
                text("path"),
                text("body"),
            ) {
                done()
            } else {
                threw()
            }
        }
        Method::CancelNetworkRequest => {
            crate::network::http::cancel(arguments.identifier(0));
            done()
        }
        Method::Confirm => {
            let question = Question::from_value(arguments.at(1));
            flag(&host::Reply::Flag(super::confirm(
                arguments.identifier(0),
                &question,
            )))
        }
        Method::OpenSheet => {
            let sheet = arguments.identifier(0);

            if super::open_plugin_sheet(sheet, arguments.at(1)) {
                return flag(&host::Reply::Flag(true));
            }

            if crate::lua::host::permission_prompt::is_prompt(sheet) && prompt_can_wait() {
                return flag(&host::Reply::Flag(false));
            }

            let Some(spec) = arguments.at(1).as_object() else {
                return flag(&host::Reply::Flag(false));
            };

            flag(&host::request(Request::OpenSheet { sheet, spec }))
        }
        Method::UpdateSheet => {
            let sheet = arguments.identifier(0);

            if super::phoenix_sheets::is_open(sheet) {
                super::phoenix_sheets::update(sheet, arguments.at(1));
                return done();
            }

            if let Some(spec) = arguments.at(1).as_object() {
                host::request(Request::UpdateSheet { sheet, spec });
            }

            done()
        }
        Method::CloseSheet => {
            let sheet = arguments.identifier(0);

            if super::phoenix_sheets::is_open(sheet) {
                super::phoenix_sheets::close(sheet);
                return done();
            }

            host::request(Request::CloseSheet { sheet });
            done()
        }
        Method::PressNode => flag(&host::request(Request::PressNode {
            identifier: arguments.text(0),
            prefix: arguments.flag(1),
            after: arguments.number(2) as i64,
            label: arguments.text(3),
        })),
        Method::RenderImage => render_image(arguments.at(0)),
        Method::PickFile => {
            let extensions: Vec<&str> = arguments
                .at(1)
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let joined = extensions.join("\n");
            flag(&host::request(Request::PickFile {
                request: arguments.identifier(0),
                extensions: &joined,
            }))
        }
        Method::CancelFilePick => {
            host::request(Request::CancelFilePick {
                request: arguments.identifier(0),
            });
            done()
        }
        Method::WebAuth => {
            super::web_auth::begin(arguments.identifier(0), arguments.text(2));
            flag(&host::request(Request::WebAuth {
                request: arguments.identifier(0),
                url: arguments.text(1),
                callback_url: arguments.text(2),
            }))
        }
        Method::CancelWebAuth => {
            host::request(Request::CancelWebAuth {
                request: arguments.identifier(0),
            });
            done()
        }
        Method::DispatchGateway => flag(&host::request(Request::DispatchGateway {
            message: arguments.text(0),
        })),
        Method::DispatchGatewayMany => flag(&host::request(Request::DispatchGatewayMany {
            messages: arguments.text(0),
        })),
        Method::SendGateway => flag(&host::request(Request::SendGateway {
            message: arguments.text(0),
        })),
        Method::PickedMedia => picked_media(arguments.text(0)),
        Method::PickedVideoUrl => picked_video(arguments.text(0)),
        Method::KeepAlive => flag(&host::request(Request::KeepAlive {
            on: arguments.flag(0),
        })),
        Method::ContinueWork => flag(&host::request(Request::ContinueWork {
            request: arguments.identifier(0),
            title: arguments.text(1),
        })),
        Method::ReportWork => flag(&host::request(Request::ReportWork {
            request: arguments.identifier(0),
            title: arguments.text(1),
            permille: arguments.number(2) as i64,
            subtitle: arguments.text(3),
        })),
        Method::EndWork => flag(&host::request(Request::EndWork {
            request: arguments.identifier(0),
            success: arguments.flag(1),
        })),
        Method::PushRegistered => value(json!(push_registered())),
        Method::OfferPick => offer_pick(arguments),
        Method::DismissSheets => flag(&host::request(Request::DismissSheets)),
        Method::KeepAwake => flag(&host::request(Request::KeepAwake {
            on: arguments.flag(0),
        })),
        Method::PrivacyScreen => flag(&host::request(Request::PrivacyScreen {
            on: arguments.flag(0),
        })),
        Method::SilentMode => flag(&host::request(Request::SilentMode)),
        Method::AppIcons => value(json_reply(host::request(Request::AppIcons))),
        Method::SetAppIcon => flag(&host::request(Request::SetAppIcon {
            name: arguments.text(0),
        })),
        Method::AddHomeIcon => json!(super::home_icon::choose()),
        Method::AddThemePicture => {
            super::theme_card::add_from(arguments.text(0));
            done()
        }
        Method::SetCutout => flag(&host::request(Request::SetCutout {
            visible: arguments.flag(0),
        })),
        Method::PickDate => {
            let question = DateQuestion::from_value(arguments.at(1));
            flag(&host::request(Request::PickDate {
                request: arguments.identifier(0),
                question: &question,
            }))
        }
        Method::EditMedia => flag(&host::request(Request::EditMedia {
            request: arguments.identifier(0),
            url: arguments.text(1),
        })),
        Method::AddToCalendar => flag(&host::request(Request::AddToCalendar {
            entry: host::CalendarEntry {
                title: arguments.text(0),
                starts_ms: arguments.number(1) as i64,
                ends_ms: arguments.number(2) as i64,
                location: arguments.text(3),
                notes: arguments.text(4),
            },
        })),
        Method::ShareText => flag(&host::request(Request::ShareText {
            text: arguments.text(0),
        })),
        Method::MeasureText => measured_width(host::request(Request::MeasureText {
            text: arguments.text(0),
            size_permille: scaled(arguments.number(1)),
            weight: arguments.number(2) as i64,
        })),
        Method::Screen => value(json_reply(host::request(Request::Screen))),
        Method::AiAvailability => value(json_reply(host::request(Request::AiAvailability))),
        Method::VisionText => recognize_text(arguments),
        Method::CapturePhoto => flag(&host::request(Request::CapturePhoto {
            request: arguments.identifier(0),
            front: arguments.flag(1),
            max_side: arguments.number(2) as i64,
        })),
        Method::RecordAudio => flag(&host::request(Request::RecordAudio {
            request: arguments.identifier(0),
            seconds: arguments.number(1) as i64,
        })),
        Method::StopRecording => flag(&host::request(Request::StopRecording {
            request: arguments.identifier(0),
        })),
        Method::CancelCapture => {
            host::request(Request::CancelCapture {
                request: arguments.identifier(0),
            });
            done()
        }
        Method::SetMotion => flag(&host::request(Request::SetMotion {
            rate: arguments.at(0).as_i64().unwrap_or_default(),
        })),
        Method::SetIntents => flag(&host::request(Request::SetIntents {
            intents: arguments.text(0),
        })),
        Method::SpeechAvailability => {
            value(json_reply(host::request(Request::SpeechAvailability {
                language: arguments.text(0),
            })))
        }
        Method::SpeechTranscribe => transcribe(arguments),
        Method::AiGenerate => flag(&host::request(Request::AiGenerate {
            request: arguments.identifier(0),
            prompt: arguments.text(1),
            instructions: arguments.text(2),
            maximum_tokens: arguments.number(3) as i64,
            spec: arguments.text(4),
        })),
        Method::SetAudioRate => flag(&host::request(Request::SetAudioRate {
            rate_permille: scaled(arguments.number(0)),
        })),
        Method::PictureInPicture => flag(&host::request(Request::PictureInPicture {
            width: arguments.number(0).max(0.0) as u64,
            height: arguments.number(1).max(0.0) as u64,
        })),
    }
}

pub unsafe fn platform_call(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
) -> AstralRustString {
    let name = String::from_utf8_lossy(bytes(method, method_length)).into_owned();
    let parsed =
        crate::support::platform_codec::decode_arguments(bytes(arguments, arguments_length));
    let reply =
        Method::parse(&name).map_or_else(missing, |method| dispatch(method, &Arguments(&parsed)));
    AstralRustString::new(crate::support::platform_codec::encode_reply(&reply))
}

fn push_registered() -> bool {
    let facts: Value = host::request(Request::EnvironmentFacts)
        .into_text()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    facts
        .get("push")
        .and_then(|push| push.get("registered"))
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refreshes_coalesce_until_the_pending_one_is_taken() {
        assert!(should_request_refresh(false, 1000, 1001));
        assert!(!should_request_refresh(true, 1000, 1050));
        assert!(should_request_refresh(true, 1000, 1000 + REFRESH_RESEND_MS));
    }
}
