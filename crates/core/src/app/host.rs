use std::sync::{Arc, RwLock};

use serde_json::Value;

/// Something to put in the phone's calendar, with times in milliseconds since 1970.
#[derive(Clone, Copy, Debug)]
pub struct CalendarEntry<'a> {
    pub title: &'a str,
    pub starts_ms: i64,
    pub ends_ms: i64,
    pub location: &'a str,
    pub notes: &'a str,
}

#[derive(Debug)]
pub enum Request<'a> {
    ShowAlert {
        title: &'a str,
        message: &'a str,
    },
    ShowTooltip {
        text: &'a str,
    },
    TriggerHaptic {
        strength: &'a str,
    },
    PlayHaptics {
        events: &'a [crate::lua::host::haptics::HapticEvent],
    },
    WriteClipboard {
        value: &'a str,
    },
    ReadClipboard,
    WriteClipboardImage {
        data: &'a [u8],
        mime: &'a str,
    },
    OpenUrl {
        url: &'a str,
    },
    OpenFirstUrl {
        urls: &'a [String],
    },
    CanOpenUrl {
        url: &'a str,
    },
    LinksOpenElsewhere,
    OpenLinkSettings,
    Notify {
        delay_ms: i64,
        title: &'a str,
        payload: &'a str,
    },
    Speak {
        rate_permille: i64,
        text: &'a str,
        language: &'a str,
    },
    PlaySound {
        volume_permille: i64,
        path: &'a str,
    },
    StopAudio,
    WebAuth {
        request: u64,
        url: &'a str,
        callback_url: &'a str,
    },
    CancelWebAuth {
        request: u64,
    },
    Confirm {
        request: u64,
        spec: &'a str,
    },
    OpenSheet {
        sheet: u64,
        spec: &'a str,
    },
    UpdateSheet {
        sheet: u64,
        spec: &'a str,
    },
    CloseSheet {
        sheet: u64,
    },
    PickFile {
        request: u64,
        extensions: &'a str,
    },
    CancelFilePick {
        request: u64,
    },
    FetchPickedMedia {
        limit: u64,
    },
    FindPickedVideo {
        url: &'a str,
        source: &'a str,
    },
    IdentifyAt {
        x: f64,
        y: f64,
    },
    TapAt {
        x: f64,
        y: f64,
        hold: bool,
    },
    PressNode {
        identifier: &'a str,
        prefix: bool,
        after: i64,
        label: &'a str,
    },
    InsertComposerText {
        text: &'a str,
        replace: bool,
    },
    TypeText {
        text: &'a str,
    },
    DismissKeyboard,
    DispatchGateway {
        message: &'a str,
    },
    DispatchGatewayMany {
        messages: &'a str,
    },
    SendGateway {
        message: &'a str,
    },
    RefreshEmoji,
    AppIcons,
    PinShortcut {
        title: &'a str,
        url: &'a str,
        icon: &'a [u8],
    },
    SetAppIcon {
        name: &'a str,
    },
    OpenReport {
        text: &'a str,
        url: &'a str,
    },
    ExportBackup,
    SaveFile {
        name: &'a str,
        contents: &'a [u8],
    },
    ImportBackup,
    RestartGatewaySession,
    EditText {
        request: u64,
        title: &'a str,
        value: &'a str,
        maximum: i32,
        verbatim: bool,
    },
    EnvironmentFacts,
    DiscordRequest {
        request: u64,
        method: &'a str,
        path: &'a str,
        body: &'a str,
    },
    KeepAlive {
        on: bool,
    },
    ContinueWork {
        request: u64,
        title: &'a str,
    },
    ReportWork {
        request: u64,
        title: &'a str,
        permille: i64,
        subtitle: &'a str,
    },
    EndWork {
        request: u64,
        success: bool,
    },
    OfferPick {
        name: &'a str,
        data: &'a [u8],
    },
    DismissSheets,
    SetAudioRate {
        rate_permille: i64,
    },
    KeepAwake {
        on: bool,
    },
    DismissNotifications {
        spec: &'a str,
    },
    PrivacyScreen {
        on: bool,
    },
    SetGlass {
        glass: super::glass::Glass,
    },
    SilentMode,
    FpsOverlay {
        on: bool,
    },
    SetCutout {
        visible: bool,
    },
    PickDate {
        request: u64,
        spec: &'a str,
    },
    EditMedia {
        request: u64,
        url: &'a str,
    },
    ShareText {
        text: &'a str,
    },
    AddToCalendar {
        entry: CalendarEntry<'a>,
    },
    MeasureText {
        text: &'a str,
        size_permille: i64,
        weight: i64,
    },
    PictureInPicture {
        width: u64,
        height: u64,
    },
    RefreshDecorations,
    RefreshSettings,
    Announce {
        text: &'a str,
    },
    ReadSecret {
        name: &'a str,
    },
    WriteSecret {
        name: &'a str,
        value: &'a str,
    },
    Screen,
    CaptureScreen,
    MirrorStart {
        frames_per_second: u32,
        bits_per_second: u32,
        longest_side: u32,
    },
    MirrorStop,
    AiAvailability,
    SetIntents {
        intents: &'a str,
    },
    SetMotion {
        rate: i64,
    },
    PickPhoto {
        request: u64,
        max_side: i64,
    },
    CapturePhoto {
        request: u64,
        front: bool,
        max_side: i64,
    },
    RecordAudio {
        request: u64,
        seconds: i64,
    },
    StopRecording {
        request: u64,
    },
    CancelCapture {
        request: u64,
    },
    VisionText {
        request: u64,
        data: &'a [u8],
        fast: bool,
    },
    SpeechAvailability {
        language: &'a str,
    },
    SpeechTranscribe {
        request: u64,
        data: &'a [u8],
        format: &'a str,
        language: &'a str,
    },
    AiGenerate {
        request: u64,
        prompt: &'a str,
        instructions: &'a str,
        maximum_tokens: i64,
        spec: &'a str,
    },
    InjectGateway {
        message: &'a str,
    },
    FileSavedMedia {
        album: &'a str,
        since_ms: i64,
    },
    TextEmbeddings {
        texts: &'a [String],
    },
    BrowseBridges {
        seconds: u64,
    },
}

pub enum Reply {
    Done,
    Flag(bool),
    Text(Option<String>),
    Bytes(Option<Vec<u8>>),
    Unsupported,
}

impl Reply {
    pub fn flag(&self) -> bool {
        matches!(self, Reply::Done | Reply::Flag(true))
    }

    pub fn into_text(self) -> Option<String> {
        match self {
            Reply::Text(text) => text,
            _ => None,
        }
    }

    pub fn into_bytes(self) -> Option<Vec<u8>> {
        match self {
            Reply::Bytes(bytes) => bytes,
            _ => None,
        }
    }

    pub fn supported(&self) -> bool {
        !matches!(self, Reply::Unsupported)
    }
}

pub trait Bridge: Send + Sync {
    fn deliver(&self, bytes: &[u8]);
    fn request(&self, request: Request) -> Reply;
    fn log(&self, line: &str);

    fn wake_tweens(&self) {}
}

static BRIDGE: RwLock<Option<Arc<dyn Bridge>>> = RwLock::new(None);

pub fn set_bridge(bridge: Arc<dyn Bridge>) {
    super::install_hooks();
    *BRIDGE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(bridge);
}

fn current() -> Option<Arc<dyn Bridge>> {
    BRIDGE
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

fn log_notification(title: &str, payload: &str) {
    let payload: serde_json::Value = serde_json::from_str(payload).unwrap_or_default();

    if payload[super::notices::REPEATED] == true {
        return;
    }

    super::notification_log::record(
        super::notification_log::Kind::Notification,
        title,
        payload["body"].as_str().unwrap_or_default(),
    );
}

pub fn request(request: Request) -> Reply {
    if let Request::Notify { title, payload, .. } = &request {
        log_notification(title, payload);
    }

    current().map_or(Reply::Unsupported, |bridge| bridge.request(request))
}

pub fn toast(title: &str, content: &str) {
    super::toasts::show(
        0,
        &serde_json::json!({ "title": title, "content": content }),
    );
}

pub fn deliver(bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }

    unsafe { crate::wire::identifiers::astral_wire_note_identifiers(bytes.as_ptr(), bytes.len()) };

    if let Some(bridge) = current() {
        bridge.deliver(bytes);
    }
}

pub fn wake_tweens() {
    if let Some(bridge) = current() {
        bridge.wake_tweens();
    }
}

pub fn log(line: &str) {
    if let Some(bridge) = current() {
        bridge.log(line);
    }
}

pub fn json_text(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_default()
}
