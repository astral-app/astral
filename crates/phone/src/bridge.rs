use astral_core::support::question::Question;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use astral_core::app;
use astral_core::app::host::{Bridge, Reply, Request};
use astral_core::lua::host as lua_host;
use astral_core::support::base64::encode_base64;
use astral_core::support::enums::BackgroundWork;
use astral_core::support::executor;
use serde_json::{Map, Value, json};

use crate::bridge_log::LastAnswer;
use crate::device::{App, Device};
use crate::score::{self, Beat, Scores};
use crate::theme::{DARK, LIGHT};

const PHOTO_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const ICONS: [&str; 2] = ["AstralIcon", "AstralMidnightIcon"];
const NO_INTENTS: &str = "[]";
const ON_DEVICE_AI: &str = "on-device AI";
const SPEECH_RECOGNITION: &str = "speech recognition";
const NOT_ON_A_SIMULATED_PHONE: &str = "unavailable";

pub type Ask = fn(&Value) -> Value;

#[derive(Clone, Debug, PartialEq)]
pub struct QueuedPress {
    pub identifier: String,
    pub prefix: bool,
    pub after: usize,
    pub label: String,
    pub locate: bool,
}

enum Early {
    Sheet(u64, Value),
    Confirm(u64, Question),
}

#[derive(Default)]
struct State {
    device: Device,
    clipboard: Option<String>,
    secrets: BTreeMap<String, String>,
    icon: String,
    delivered: Vec<Vec<u8>>,
    effects: Vec<Value>,
    presses: Vec<QueuedPress>,
    inbound: Vec<String>,
    injected: Vec<String>,
    early: Vec<Early>,
    works: BTreeSet<u64>,
    calls: crate::bridge_log::BridgeLog,
    scores: Scores,
}

pub struct PhoneBridge {
    ask: Ask,
    state: Mutex<State>,
}

impl PhoneBridge {
    pub fn new(device: Device, ask: Ask) -> PhoneBridge {
        PhoneBridge {
            ask,
            state: Mutex::new(State {
                device,
                ..State::default()
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn effect(&self, effect: Value) {
        self.state().effects.push(effect);
    }

    /// Lets the scores that play go on to now.
    pub fn play_scores(&self) {
        let due = self.state().scores.take_due(Instant::now());

        for beat in due {
            match beat {
                Beat::Effect(effect) => self.effect(effect),
                Beat::Picture { score, position } => app::show_score_picture(score, position),
            }
        }
    }

    /// When a score that plays goes on.
    pub fn next_beat(&self) -> Option<Instant> {
        self.state().scores.next_due()
    }

    fn performed(&self, effect: Value) -> Reply {
        self.effect(effect);
        Reply::Flag(true)
    }

    pub fn wear(&self, theme: &str) {
        let appearance = if theme == LIGHT { LIGHT } else { DARK };
        let mut state = self.state();
        appearance.clone_into(&mut state.device.appearance);
        state.device.theme = Some(theme.to_owned());
    }

    pub fn screen(&self) -> (f64, f64) {
        let state = self.state();

        (state.device.width, state.device.height)
    }

    pub fn set_device(&self, device: Device) {
        self.state().device = device;
    }

    pub fn set_clipboard(&self, text: Option<String>) {
        self.state().clipboard = text;
    }

    pub fn set_secrets(&self, secrets: BTreeMap<String, String>) {
        self.state().secrets = secrets;
    }

    pub fn take_delivered(&self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.state().delivered)
    }

    pub fn calls_after(&self, after: u64) -> Vec<Value> {
        self.state().calls.after(after)
    }

    pub fn answers(&self) -> Vec<LastAnswer> {
        self.state().calls.answers()
    }

    pub fn note_call(&self, method: &str, detail: &str, reply: &str) {
        self.state().calls.note(method, detail, reply);
    }

    pub fn take_effects(&self) -> Vec<Value> {
        std::mem::take(&mut self.state().effects)
    }

    pub fn take_presses(&self) -> Vec<QueuedPress> {
        std::mem::take(&mut self.state().presses)
    }

    pub fn take_inbound(&self) -> Vec<String> {
        std::mem::take(&mut self.state().inbound)
    }

    pub fn take_injected(&self) -> Vec<String> {
        std::mem::take(&mut self.state().injected)
    }

    /// Opens the sheets and questions addons asked for before Discord's screen was up.
    pub fn open_early(&self) {
        if self.state().early.is_empty() || !app::sheets_ready() {
            return;
        }

        let early = std::mem::take(&mut self.state().early);

        for waiting in early {
            let (name, opened) = match waiting {
                Early::Sheet(sheet, spec) => ("sheet", app::open_plugin_sheet(sheet, &spec)),
                Early::Confirm(request, question) => ("confirm", app::confirm(request, &question)),
            };

            if !opened {
                self.effect(json!({ "kind": "unsupported", "name": name }));
            }
        }
    }

    fn unsupported(&self, name: &str) -> Reply {
        self.effect(json!({ "kind": "unsupported", "name": name }));
        Reply::Unsupported
    }

    fn unavailable(&self, name: &str, answer: &Value) -> Reply {
        self.effect(json!({ "kind": "unsupported", "name": name }));
        text(answer)
    }

    fn keep_early(&self, waiting: Early) -> Reply {
        self.state().early.push(waiting);
        Reply::Flag(true)
    }

    fn open_sheet(&self, sheet: u64, spec: &Map<String, Value>) -> Reply {
        if app::sheets_ready() {
            return self.unsupported("sheet");
        }

        self.keep_early(Early::Sheet(sheet, Value::Object(spec.clone())))
    }

    fn update_sheet(&self, sheet: u64, spec: &Map<String, Value>) -> Reply {
        for waiting in &mut self.state().early {
            if let Early::Sheet(id, kept) = waiting
                && *id == sheet
            {
                *kept = Value::Object(spec.clone());
            }
        }

        Reply::Done
    }

    fn close_sheet(&self, sheet: u64) -> Reply {
        self.state()
            .early
            .retain(|waiting| !matches!(waiting, Early::Sheet(id, _) if *id == sheet));
        executor::spawn(move || lua_host::sheet_event(sheet, "", "", true));
        Reply::Done
    }

    fn open(&self, url: &str) -> Reply {
        let (app, can_open) = {
            let state = self.state();
            (
                state.device.app_for(url).map(|app| app.name.clone()),
                state.device.can_open(url),
            )
        };

        self.performed(json!({ "kind": "open", "url": url, "app": app, "missing": !can_open }))
    }

    fn open_first(&self, urls: &[String]) -> Reply {
        let chosen = {
            let state = self.state();
            urls.iter()
                .find(|url| state.device.can_open(url))
                .or(urls.last())
                .cloned()
        };

        match chosen {
            Some(url) => self.open(&url),
            None => Reply::Flag(false),
        }
    }

    /// Lets the phone's clocks go on by `length_ms`: at once where the page moves them, otherwise by waiting.
    pub fn skip(&self, length_ms: f64) {
        if (self.ask)(&json!({ "kind": "skip", "ms": length_ms })) != true {
            std::thread::sleep(std::time::Duration::from_secs_f64(length_ms / 1000.0));
        }
    }

    pub fn install_apps(&self, apps: Vec<App>) {
        self.state().device.apps = apps;
    }

    fn write_clipboard(&self, value: &str) -> Reply {
        self.state().clipboard = Some(value.to_owned());
        self.performed(json!({ "kind": "clipboard", "text": value }))
    }

    fn write_secret(&self, name: &str, value: &str) -> Reply {
        {
            let mut state = self.state();

            if value.is_empty() {
                state.secrets.remove(name);
            } else {
                state.secrets.insert(name.to_owned(), value.to_owned());
            }
        }

        self.performed(json!({ "kind": "secret", "name": name, "value": value }))
    }

    fn set_icon(&self, name: &str) -> Reply {
        if !name.is_empty() && !ICONS.contains(&name) {
            return Reply::Flag(false);
        }

        name.clone_into(&mut self.state().icon);
        self.performed(json!({ "kind": "icon", "name": name }))
    }

    fn icons(&self) -> Reply {
        let current = self.state().icon.clone();
        text(&json!({
            "supported": true,
            "current": (!current.is_empty()).then_some(current),
            "icons": ICONS,
        }))
    }

    fn measure(&self, text: &str, size_permille: i64, weight: i64) -> Reply {
        let answer = (self.ask)(&json!({
            "kind": "measure",
            "text": text,
            "size": size_permille as f64 / 1000.0,
            "weight": weight,
        }));

        Reply::Text(answer.as_f64().map(|width| format!("{:.2}", width.ceil())))
    }

    fn capture(&self) -> Reply {
        Reply::Text(
            (self.ask)(&json!({ "kind": "screenshot" }))
                .as_str()
                .map(str::to_owned),
        )
    }

    fn inbound(&self, message: &str) -> Reply {
        self.state().inbound.push(message.to_owned());
        Reply::Flag(true)
    }

    fn start_work(&self, request: u64) -> Reply {
        self.state().works.insert(request);
        executor::spawn(move || app::background_work_started(request, BackgroundWork::Continued));

        Reply::Flag(true)
    }

    fn pin_shortcut(&self, title: &str, url: &str) -> Reply {
        if !self.state().device.android {
            return Reply::Unsupported;
        }

        self.performed(json!({
            "kind": "simulated", "line": format!("Added an icon for {title} to the home screen, which opens {url}"),
        }))
    }

    fn answer(&self, request: &Request) -> Reply {
        if self.state().device.android
            && let Some(refusal) = refused_by_android(request)
        {
            return refusal;
        }

        match *request {
            Request::ShowAlert { title, message } => {
                self.effect(json!({ "kind": "alert", "title": title, "message": message }));
                Reply::Done
            }
            Request::ShowTooltip { text } => {
                self.effect(json!({ "kind": "tooltip", "text": text }));
                Reply::Done
            }
            Request::TriggerHaptic { strength } => {
                self.performed(json!({ "kind": "haptic", "strength": strength }))
            }
            Request::PlayHaptics { events } => self.performed(score::felt(events)),
            Request::WriteClipboard { value } => self.write_clipboard(value),
            Request::ReadClipboard => Reply::Text(self.state().clipboard.clone()),
            Request::WriteClipboardImage { data, mime } => self.performed(
                json!({ "kind": "clipboardImage", "mime": mime, "data": encode_base64(data) }),
            ),
            Request::OpenUrl { url } => self.open(url),
            Request::OpenFirstUrl { urls } => self.open_first(urls),
            Request::CanOpenUrl { url } => {
                let state = self.state();
                Reply::Flag(state.device.can_open(url))
            }
            Request::Notify { delay_ms, notice } => self.performed(json!({
                "kind": "notification",
                "delay": delay_ms,
                "notice": notice,
            })),
            Request::Speak {
                rate_permille,
                text,
                language,
                sound,
            } => self.performed(json!({
                "kind": "speak", "rate": rate_permille as f64 / 1000.0, "text": text, "language": language,
                "owner": sound.owner, "sound": sound.id,
            })),
            Request::PlaySound {
                volume_permille,
                path,
                sound,
            } => self.performed(json!({
                "kind": "sound", "volume": volume_permille as f64 / 1000.0, "path": path,
                "owner": sound.owner, "sound": sound.id,
            })),
            Request::PlayScore { score } => {
                self.state().scores.add(score, Instant::now());
                Reply::Flag(true)
            }
            Request::StopAudio { stop } => {
                self.state().scores.stop(stop);
                self.effect(json!({ "kind": "stopAudio", "owner": stop.owner, "sound": stop.id, "fades": stop.fades }));
                Reply::Done
            }
            Request::SetAudioRate { rate_permille } => self.performed(
                json!({ "kind": "audioRate", "rate": rate_permille as f64 / 1000.0 }),
            ),
            Request::WebAuth {
                request,
                url,
                callback_url,
            } => self.performed(json!({
                "kind": "webAuth", "request": request, "url": url, "callback": callback_url,
            })),
            Request::CancelWebAuth { request } => {
                self.effect(json!({ "kind": "cancelWebAuth", "request": request }));
                Reply::Done
            }
            Request::PickFile {
                request,
                extensions,
            } => self.performed(json!({
                "kind": "pickFile",
                "request": request,
                "extensions": extensions.lines().collect::<Vec<_>>(),
            })),
            Request::PickPhoto { request, .. } => self.performed(json!({
                "kind": "pickFile", "request": request, "extensions": PHOTO_EXTENSIONS,
            })),
            Request::CancelFilePick { request } => {
                self.effect(json!({ "kind": "cancelFilePick", "request": request }));
                Reply::Done
            }
            Request::PressNode {
                identifier,
                prefix,
                after,
                label,
            } => {
                self.state().presses.push(QueuedPress {
                    identifier: identifier.to_owned(),
                    prefix,
                    after: usize::try_from(after).unwrap_or_default(),
                    label: label.to_owned(),
                    locate: app::press_outcome::locating(),
                });
                Reply::Flag(true)
            }
            Request::InsertComposerText { text, replace } => {
                self.performed(json!({ "kind": "composer", "text": text, "replace": replace }))
            }
            Request::DismissKeyboard => Reply::Flag(true),
            Request::TypeText { text } => {
                self.performed(json!({ "kind": "composer", "text": text, "replace": false }))
            }
            Request::DispatchGateway { message } => self.inbound(message),
            Request::DispatchGatewayMany { messages } => {
                let mut delivered = true;

                for message in messages.lines() {
                    delivered &= matches!(self.inbound(message), Reply::Flag(true));
                }

                Reply::Flag(delivered)
            }
            Request::InjectGateway { message } => {
                self.state().injected.push(message.to_owned());
                Reply::Flag(true)
            }
            Request::SendGateway { message } => {
                self.performed(json!({ "kind": "gateway", "message": message }))
            }
            Request::AppIcons => self.icons(),
            Request::SetAppIcon { name } => self.set_icon(name),
            Request::OpenReport { text, url } => {
                self.effect(json!({ "kind": "report", "text": text, "url": url }));
                Reply::Done
            }
            Request::ExportBackup => self.performed(json!({
                "kind": "share", "text": astral_core::app::export_backup(), "name": "astral-backup.toml",
            })),
            Request::SaveFile { name, contents } => {
                let text = str::from_utf8(contents).unwrap_or(name);
                self.performed(json!({
                    "kind": "share", "text": text, "name": name, "data": encode_base64(contents),
                }))
            }
            Request::ImportBackup => {
                self.effect(json!({ "kind": "importBackup" }));
                Reply::Done
            }
            Request::EditText {
                request,
                title,
                value,
                maximum,
                verbatim,
            } => self.performed(json!({
                "kind": "editText",
                "request": request,
                "title": title,
                "value": value,
                "maximum": maximum,
                "verbatim": verbatim,
            })),
            Request::EnvironmentFacts => text(&self.state().device.facts()),
            Request::DiscordRequest {
                request,
                method,
                path,
                body,
            } => {
                self.effect(json!({
                    "kind": "discord", "request": request, "method": method, "path": path, "body": body,
                }));
                Reply::Done
            }
            Request::PickDate { request, question } => self.performed(json!({
                "kind": "pickDate",
                "request": request,
                "spec": question.to_value(),
            })),
            Request::EditMedia { request, url } => {
                self.performed(json!({ "kind": "editMedia", "request": request, "url": url }))
            }
            Request::AddToCalendar { entry } => self.performed(json!({
                "kind": "calendar",
                "title": entry.title,
                "startsAt": entry.starts_ms,
                "endsAt": entry.ends_ms,
                "location": entry.location,
                "notes": entry.notes,
            })),
            Request::ShareText { text } => {
                self.performed(json!({ "kind": "share", "text": text }))
            }
            Request::OfferPick { name, data } => self.performed(
                json!({ "kind": "offerPick", "name": name, "data": encode_base64(data) }),
            ),
            Request::DismissSheets => self.performed(json!({ "kind": "dismissSheets" })),
            Request::MeasureText {
                text,
                size_permille,
                weight,
            } => self.measure(text, size_permille, weight),
            Request::ContinueWork { request, .. } => self.start_work(request),
            Request::ReportWork { request, .. } => {
                Reply::Flag(self.state().works.contains(&request))
            }
            Request::EndWork { request, .. } => Reply::Flag(self.state().works.remove(&request)),
            Request::KeepAlive { on } => self.performed(json!({ "kind": "keepAlive", "on": on })),
            Request::CapturePhoto {
                request,
                front,
                max_side,
            } => self.performed(json!({
                "kind": "capturePhoto", "request": request, "front": front, "maximum": max_side,
            })),
            Request::RecordAudio { request, seconds } => self.performed(json!({
                "kind": "recordAudio", "request": request, "seconds": seconds,
            })),
            Request::StopRecording { request } => {
                self.performed(json!({ "kind": "stopRecording", "request": request }))
            }
            Request::CancelCapture { request } => {
                self.performed(json!({ "kind": "cancelCapture", "request": request }))
            }
            Request::SetMotion { rate } => self.performed(json!({ "kind": "motion", "rate": rate })),
            Request::KeepAwake { on } => self.performed(json!({ "kind": "keepAwake", "on": on })),
            Request::DismissNotifications { dismissal } => self.performed(json!({
                "kind": "dismissNotifications",
                "dismissal": dismissal,
            })),
            Request::SetGlass { .. } => Reply::Flag(false),
            Request::PrivacyScreen { on } => {
                self.performed(json!({ "kind": "privacyScreen", "on": on }))
            }
            Request::FpsOverlay { on } => {
                self.performed(json!({ "kind": "fpsOverlay", "on": on }))
            }
            Request::SetCutout { visible } => {
                self.performed(json!({ "kind": "cutout", "on": visible }))
            }
            Request::CountScrollFrames
            | Request::LinksOpenElsewhere
            | Request::InstallPart { .. }
            | Request::CanCloseUnnoticed
            | Request::OnMeteredNetwork => Reply::Flag(false),
            Request::OpenLinkSettings => Reply::Unsupported,
            Request::SilentMode => Reply::Flag(self.state().device.silent),
            Request::Announce { text } => {
                self.performed(json!({ "kind": "announce", "text": text }))
            }
            Request::ReadSecret { name } => Reply::Text(self.state().secrets.get(name).cloned()),
            Request::WriteSecret { name, value } => self.write_secret(name, value),
            Request::Screen => text(&self.state().device.screen()),
            Request::CaptureScreen => self.capture(),
            Request::MirrorStart { .. }
            | Request::IdentifyAt { .. }
            | Request::TapAt { .. } => Reply::Flag(false),
            Request::MirrorStop => Reply::Done,
            Request::AiAvailability => self.unavailable(
                ON_DEVICE_AI,
                &json!({
                    "available": false, "reason": NOT_ON_A_SIMULATED_PHONE, "provider": "apple",
                }),
            ),
            Request::SpeechAvailability { .. } => self.unavailable(
                SPEECH_RECOGNITION,
                &json!({
                    "available": false, "reason": NOT_ON_A_SIMULATED_PHONE, "formats": [],
                }),
            ),
            Request::PinShortcut { title, url, .. } => self.pin_shortcut(title, url),
            Request::SetIntents { intents } => {
                if intents != NO_INTENTS {
                    self.effect(json!({ "kind": "unsimulated", "name": "Siri shortcuts" }));
                }

                Reply::Flag(true)
            }
            Request::FileSavedMedia { album, .. } => self.performed(json!({
                "kind": "simulated", "line": format!("Added what was saved to the album {album}"),
            })),
            Request::RefreshEmoji | Request::RefreshDecorations | Request::RefreshSettings => {
                self.effect(json!({ "kind": "refresh" }));
                Reply::Done
            }
            Request::RestartGatewaySession => {
                self.effect(json!({ "kind": "restartGateway" }));
                Reply::Done
            }
            Request::FetchPickedMedia { limit } => {
                let entries = crate::photos::entries(limit);
                executor::spawn(move || astral_core::app::platform::picked_media_fetched(&entries));
                Reply::Done
            }
            Request::FindPickedVideo { url, source } => {
                self.effect(json!({ "kind": "findVideo", "url": url, "source": source }));
                Reply::Done
            }
            Request::OpenSheet { sheet, spec } => self.open_sheet(sheet, spec),
            Request::UpdateSheet { sheet, spec } => self.update_sheet(sheet, spec),
            Request::CloseSheet { sheet } => self.close_sheet(sheet),
            Request::Confirm { request, question } if !app::sheets_ready() => {
                self.keep_early(Early::Confirm(request, question.clone()))
            }
            Request::Confirm { .. }
            | Request::PictureInPicture { .. }
            | Request::VisionText { .. }
            | Request::SpeechTranscribe { .. }
            | Request::AiGenerate { .. }
            | Request::TextEmbeddings { .. }
            | Request::BrowseBridges { .. } => {
                self.unsupported(unsupported_name(request))
            }
        }
    }
}

fn refused_by_android(request: &Request) -> Option<Reply> {
    match request {
        Request::SetAudioRate { .. } | Request::SetGlass { .. } | Request::CanOpenUrl { .. } => {
            Some(Reply::Flag(false))
        }
        Request::KeepAlive { .. }
        | Request::ContinueWork { .. }
        | Request::ReportWork { .. }
        | Request::EndWork { .. }
        | Request::OfferPick { .. }
        | Request::DismissSheets
        | Request::RefreshSettings
        | Request::AiAvailability
        | Request::AiGenerate { .. }
        | Request::VisionText { .. }
        | Request::SpeechAvailability { .. }
        | Request::SpeechTranscribe { .. }
        | Request::TextEmbeddings { .. }
        | Request::BrowseBridges { .. } => Some(Reply::Unsupported),
        _ => None,
    }
}

fn unsupported_name(request: &Request) -> &'static str {
    match request {
        Request::Confirm { .. } => "confirm",
        Request::PictureInPicture { .. } => "picture in picture",
        Request::VisionText { .. } => "text recognition",
        Request::SpeechTranscribe { .. } => SPEECH_RECOGNITION,
        Request::AiGenerate { .. } => ON_DEVICE_AI,
        Request::TextEmbeddings { .. } => "text embeddings",
        _ => "this call",
    }
}

fn text(value: &Value) -> Reply {
    Reply::Text(Some(value.to_string()))
}

impl Bridge for PhoneBridge {
    fn deliver(&self, bytes: &[u8]) {
        self.state().delivered.push(bytes.to_vec());
    }

    fn request(&self, request: Request) -> Reply {
        let detail = crate::bridge_log::bounded_debug(&request);
        let reply = self.answer(&request);
        self.state().calls.record(&detail, &reply);
        reply
    }

    fn log(&self, line: &str) {
        self.effect(json!({ "kind": "log", "line": line }));
    }
}
