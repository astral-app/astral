use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    NetworkRequest,
    NetworkStream,
    SpeechTranscribe,
    VisionText,
    Environment,
    Notify,
    StopAudio,
    PlaySound,
    Speak,
    Screen,
    MeasureText,
    Announce,
    WriteSecret,
    ReadSecret,
    TriggerHaptic,
    PlayHaptics,
    ReadClipboard,
    WriteClipboardImage,
    WriteClipboard,
    ShowTooltip,
    RecordFailure,
    ScrollToMessage,
    AiGenerate,
    RefreshDecorations,
    RefreshParts,
    WakeTweens,
    DeveloperLog,
    Has,
    DispatchGateway,
    DispatchGatewayMany,
    SendGateway,
    DiscordRequest,
    AiAvailability,
    SpeechAvailability,
    SetIntents,
    SetMotion,
    CapturePhoto,
    RecordAudio,
    StopRecording,
    CancelCapture,
    CancelNetworkRequest,
    CancelWebAuth,
    CancelFilePick,
    ShowAlert,
    OpenSheet,
    UpdateSheet,
    CloseSheet,
    DismissSheets,
    ShowToast,
    CloseToast,
    Confirm,
    PickDate,
    EditMedia,
    PickFile,
    WebAuth,
    PickedMedia,
    PickedVideoUrl,
    OfferPick,
    RenderImage,
    PressNode,
    OpenUrl,
    ShareText,
    AddToCalendar,
    SetAudioRate,
    KeepAwake,
    KeepAlive,
    ContinueWork,
    ReportWork,
    EndWork,
    PrivacyScreen,
    DismissNotifications,
    SilentMode,
    AppIcons,
    SetAppIcon,
    AddHomeIcon,
    AddThemePicture,
    SetCutout,
    PushRegistered,
    FocusComposer,
    InsertComposerText,
    PictureInPicture,
    VerifySignature,
}

impl Method {
    pub const fn name(self) -> &'static str {
        match self {
            Self::NetworkRequest => "networkRequest",
            Self::NetworkStream => "networkStream",
            Self::SpeechTranscribe => "speechTranscribe",
            Self::VisionText => "visionText",
            Self::Environment => "environment",
            Self::Notify => "notify",
            Self::StopAudio => "stopAudio",
            Self::PlaySound => "playSound",
            Self::Speak => "speak",
            Self::Screen => "screen",
            Self::MeasureText => "measureText",
            Self::Announce => "announce",
            Self::WriteSecret => "writeSecret",
            Self::ReadSecret => "readSecret",
            Self::TriggerHaptic => "triggerHaptic",
            Self::PlayHaptics => "playHaptics",
            Self::ReadClipboard => "readClipboard",
            Self::WriteClipboardImage => "writeClipboardImage",
            Self::WriteClipboard => "writeClipboard",
            Self::ShowTooltip => "showTooltip",
            Self::RecordFailure => "recordFailure",
            Self::ScrollToMessage => "scrollToMessage",
            Self::AiGenerate => "aiGenerate",
            Self::RefreshDecorations => "refreshDecorations",
            Self::RefreshParts => "refreshParts",
            Self::WakeTweens => "wakeTweens",
            Self::DeveloperLog => "developerLog",
            Self::Has => "has",
            Self::DispatchGateway => "dispatchGateway",
            Self::DispatchGatewayMany => "dispatchGatewayMany",
            Self::SendGateway => "sendGateway",
            Self::DiscordRequest => "discordRequest",
            Self::AiAvailability => "aiAvailability",
            Self::SpeechAvailability => "speechAvailability",
            Self::SetIntents => "setIntents",
            Self::SetMotion => "setMotion",
            Self::CapturePhoto => "capturePhoto",
            Self::RecordAudio => "recordAudio",
            Self::StopRecording => "stopRecording",
            Self::CancelCapture => "cancelCapture",
            Self::CancelNetworkRequest => "cancelNetworkRequest",
            Self::CancelWebAuth => "cancelWebAuth",
            Self::CancelFilePick => "cancelFilePick",
            Self::ShowAlert => "showAlert",
            Self::OpenSheet => "openSheet",
            Self::UpdateSheet => "updateSheet",
            Self::CloseSheet => "closeSheet",
            Self::DismissSheets => "dismissSheets",
            Self::ShowToast => "showToast",
            Self::CloseToast => "closeToast",
            Self::Confirm => "confirm",
            Self::PickDate => "pickDate",
            Self::EditMedia => "editMedia",
            Self::PickFile => "pickFile",
            Self::WebAuth => "webAuth",
            Self::PickedMedia => "pickedMedia",
            Self::PickedVideoUrl => "pickedVideoURL",
            Self::OfferPick => "offerPick",
            Self::RenderImage => "renderImage",
            Self::PressNode => "pressNode",
            Self::OpenUrl => "openURL",
            Self::ShareText => "shareText",
            Self::AddToCalendar => "addToCalendar",
            Self::SetAudioRate => "setAudioRate",
            Self::KeepAwake => "keepAwake",
            Self::KeepAlive => "keepAlive",
            Self::ContinueWork => "continueWork",
            Self::ReportWork => "reportWork",
            Self::EndWork => "endWork",
            Self::PrivacyScreen => "privacyScreen",
            Self::DismissNotifications => "dismissNotifications",
            Self::SilentMode => "silentMode",
            Self::AppIcons => "appIcons",
            Self::SetAppIcon => "setAppIcon",
            Self::AddHomeIcon => "addHomeIcon",
            Self::AddThemePicture => "addThemePicture",
            Self::SetCutout => "setCutout",
            Self::PushRegistered => "pushRegistered",
            Self::FocusComposer => "focusComposer",
            Self::InsertComposerText => "insertComposerText",
            Self::PictureInPicture => "pictureInPicture",
            Self::VerifySignature => "verifySignature",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Call<'a> {
    NetworkRequest {
        request: u64,
        options: &'a Value,
    },
    NetworkStream {
        request: u64,
        options: &'a Value,
    },
    SpeechTranscribe {
        request: u64,
        data: &'a str,
        format: &'a str,
        language: &'a str,
    },
    VisionText {
        request: u64,
        data: &'a str,
        level: &'a str,
    },
    Environment,
    Notify {
        identifier: &'a str,
        title: &'a str,
        body: &'a str,
        delay: f64,
        link: &'a str,
        reply: &'a Value,
        group: &'a str,
        image: &'a str,
    },
    StopAudio,
    PlaySound {
        path: &'a str,
        volume: f64,
    },
    Speak {
        text: &'a str,
        language: &'a str,
        rate: f64,
    },
    Screen,
    MeasureText {
        text: &'a str,
        size: f64,
        weight: f64,
    },
    Announce {
        text: &'a str,
    },
    WriteSecret {
        name: &'a str,
        value: &'a str,
    },
    ReadSecret {
        name: &'a str,
    },
    TriggerHaptic {
        strength: &'a str,
    },
    PlayHaptics {
        events: &'a str,
    },
    ReadClipboard,
    WriteClipboardImage {
        encoded: &'a str,
        mime: &'a str,
    },
    WriteClipboard {
        text: &'a str,
    },
    ShowTooltip {
        text: &'a str,
    },
    RecordFailure {
        identifier: &'a str,
        name: &'a str,
        error: &'a str,
        trace: &'a str,
    },
    ScrollToMessage {
        message: u64,
        animated: bool,
        align: &'a str,
    },
    AiGenerate {
        request: u64,
        prompt: &'a str,
        instructions: &'a str,
        maximum_tokens: i64,
        spec: &'a str,
    },
    RefreshDecorations,
    RefreshParts,
    WakeTweens,
    DeveloperLog {
        line: &'a str,
    },
    Has {
        method: Method,
    },
    DispatchGateway {
        message: &'a str,
    },
    DispatchGatewayMany {
        messages: &'a str,
    },
    SendGateway {
        frame: &'a str,
    },
    DiscordRequest {
        request: u64,
        options: &'a Value,
    },
    AiAvailability,
    SpeechAvailability {
        language: &'a str,
    },
    SetIntents {
        intents: &'a str,
    },
    SetMotion {
        rate: i64,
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
    CancelNetworkRequest {
        request: u64,
    },
    CancelWebAuth {
        request: u64,
    },
    CancelFilePick {
        request: u64,
    },
    ShowAlert {
        title: &'a str,
        message: &'a str,
    },
    OpenSheet {
        sheet: u64,
        spec: &'a Value,
    },
    UpdateSheet {
        sheet: u64,
        spec: &'a Value,
    },
    CloseSheet {
        sheet: u64,
    },
    DismissSheets,
    ShowToast {
        toast: u64,
        spec: &'a Value,
    },
    CloseToast {
        toast: u64,
    },
    Confirm {
        request: u64,
        spec: &'a Value,
    },
    PickDate {
        request: u64,
        spec: &'a Value,
    },
    EditMedia {
        request: u64,
        url: &'a str,
    },
    PickFile {
        request: u64,
        extensions: &'a [String],
    },
    WebAuth {
        request: u64,
        url: &'a str,
        callback: &'a str,
    },
    PickedMedia {
        slot: &'a str,
    },
    PickedVideoUrl {
        slot: &'a str,
    },
    OfferPick {
        encoded: &'a str,
        name: &'a str,
    },
    RenderImage {
        spec: &'a Value,
    },
    PressNode {
        wanted: &'a str,
        prefix: bool,
        after: f64,
        label: &'a str,
    },
    OpenUrl {
        url: &'a str,
    },
    ShareText {
        text: &'a str,
    },
    AddToCalendar {
        title: &'a str,
        starts_ms: i64,
        ends_ms: i64,
        location: &'a str,
        notes: &'a str,
    },
    SetAudioRate {
        rate: f64,
    },
    KeepAwake {
        on: bool,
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
    DismissNotifications {
        prefix: &'a str,
        id: &'a str,
        group: &'a str,
    },
    PrivacyScreen {
        on: bool,
    },
    SilentMode,
    AppIcons,
    AddHomeIcon,
    AddThemePicture {
        url: &'a str,
    },
    SetAppIcon {
        name: &'a str,
    },
    SetCutout {
        visible: bool,
    },
    PushRegistered,
    FocusComposer {
        focus: bool,
    },
    InsertComposerText {
        text: &'a str,
        replace: bool,
    },
    PictureInPicture {
        width: u64,
        height: u64,
    },
    VerifySignature {
        directory: &'a str,
        main: &'a str,
    },
}

impl Call<'_> {
    pub const fn method(&self) -> Method {
        match self {
            Self::NetworkRequest { .. } => Method::NetworkRequest,
            Self::NetworkStream { .. } => Method::NetworkStream,
            Self::SpeechTranscribe { .. } => Method::SpeechTranscribe,
            Self::VisionText { .. } => Method::VisionText,
            Self::Environment => Method::Environment,
            Self::Notify { .. } => Method::Notify,
            Self::StopAudio => Method::StopAudio,
            Self::PlaySound { .. } => Method::PlaySound,
            Self::Speak { .. } => Method::Speak,
            Self::Screen => Method::Screen,
            Self::MeasureText { .. } => Method::MeasureText,
            Self::Announce { .. } => Method::Announce,
            Self::WriteSecret { .. } => Method::WriteSecret,
            Self::ReadSecret { .. } => Method::ReadSecret,
            Self::TriggerHaptic { .. } => Method::TriggerHaptic,
            Self::PlayHaptics { .. } => Method::PlayHaptics,
            Self::ReadClipboard => Method::ReadClipboard,
            Self::WriteClipboardImage { .. } => Method::WriteClipboardImage,
            Self::WriteClipboard { .. } => Method::WriteClipboard,
            Self::ShowTooltip { .. } => Method::ShowTooltip,
            Self::RecordFailure { .. } => Method::RecordFailure,
            Self::ScrollToMessage { .. } => Method::ScrollToMessage,
            Self::AiGenerate { .. } => Method::AiGenerate,
            Self::RefreshDecorations => Method::RefreshDecorations,
            Self::RefreshParts => Method::RefreshParts,
            Self::WakeTweens => Method::WakeTweens,
            Self::DeveloperLog { .. } => Method::DeveloperLog,
            Self::Has { .. } => Method::Has,
            Self::DispatchGateway { .. } => Method::DispatchGateway,
            Self::DispatchGatewayMany { .. } => Method::DispatchGatewayMany,
            Self::SendGateway { .. } => Method::SendGateway,
            Self::DiscordRequest { .. } => Method::DiscordRequest,
            Self::AiAvailability => Method::AiAvailability,
            Self::SpeechAvailability { .. } => Method::SpeechAvailability,
            Self::SetIntents { .. } => Method::SetIntents,
            Self::SetMotion { .. } => Method::SetMotion,
            Self::CapturePhoto { .. } => Method::CapturePhoto,
            Self::RecordAudio { .. } => Method::RecordAudio,
            Self::StopRecording { .. } => Method::StopRecording,
            Self::CancelCapture { .. } => Method::CancelCapture,
            Self::CancelNetworkRequest { .. } => Method::CancelNetworkRequest,
            Self::CancelWebAuth { .. } => Method::CancelWebAuth,
            Self::CancelFilePick { .. } => Method::CancelFilePick,
            Self::ShowAlert { .. } => Method::ShowAlert,
            Self::OpenSheet { .. } => Method::OpenSheet,
            Self::UpdateSheet { .. } => Method::UpdateSheet,
            Self::CloseSheet { .. } => Method::CloseSheet,
            Self::DismissSheets => Method::DismissSheets,
            Self::ShowToast { .. } => Method::ShowToast,
            Self::CloseToast { .. } => Method::CloseToast,
            Self::Confirm { .. } => Method::Confirm,
            Self::PickDate { .. } => Method::PickDate,
            Self::EditMedia { .. } => Method::EditMedia,
            Self::PickFile { .. } => Method::PickFile,
            Self::WebAuth { .. } => Method::WebAuth,
            Self::PickedMedia { .. } => Method::PickedMedia,
            Self::PickedVideoUrl { .. } => Method::PickedVideoUrl,
            Self::OfferPick { .. } => Method::OfferPick,
            Self::RenderImage { .. } => Method::RenderImage,
            Self::PressNode { .. } => Method::PressNode,
            Self::OpenUrl { .. } => Method::OpenUrl,
            Self::ShareText { .. } => Method::ShareText,
            Self::AddToCalendar { .. } => Method::AddToCalendar,
            Self::SetAudioRate { .. } => Method::SetAudioRate,
            Self::KeepAwake { .. } => Method::KeepAwake,
            Self::KeepAlive { .. } => Method::KeepAlive,
            Self::ContinueWork { .. } => Method::ContinueWork,
            Self::ReportWork { .. } => Method::ReportWork,
            Self::EndWork { .. } => Method::EndWork,
            Self::PrivacyScreen { .. } => Method::PrivacyScreen,
            Self::DismissNotifications { .. } => Method::DismissNotifications,
            Self::SilentMode => Method::SilentMode,
            Self::AppIcons => Method::AppIcons,
            Self::SetAppIcon { .. } => Method::SetAppIcon,
            Self::AddHomeIcon => Method::AddHomeIcon,
            Self::AddThemePicture { .. } => Method::AddThemePicture,
            Self::SetCutout { .. } => Method::SetCutout,
            Self::PushRegistered => Method::PushRegistered,
            Self::FocusComposer { .. } => Method::FocusComposer,
            Self::InsertComposerText { .. } => Method::InsertComposerText,
            Self::PictureInPicture { .. } => Method::PictureInPicture,
            Self::VerifySignature { .. } => Method::VerifySignature,
        }
    }

    pub fn arguments(&self) -> Value {
        match *self {
            Self::NetworkRequest { request, options }
            | Self::NetworkStream { request, options }
            | Self::DiscordRequest { request, options } => json!([request, options]),
            Self::SpeechTranscribe {
                request,
                data,
                format,
                language,
            } => json!([request, data, format, language]),
            Self::VisionText {
                request,
                data,
                level,
            } => json!([request, data, level]),
            Self::Environment
            | Self::StopAudio
            | Self::Screen
            | Self::ReadClipboard
            | Self::RefreshDecorations
            | Self::RefreshParts
            | Self::WakeTweens
            | Self::AiAvailability
            | Self::DismissSheets
            | Self::SilentMode
            | Self::AppIcons
            | Self::AddHomeIcon
            | Self::PushRegistered => json!([]),
            Self::Notify {
                identifier,
                title,
                body,
                delay,
                link,
                reply,
                group,
                image,
            } => json!([identifier, title, body, delay, link, reply, group, image]),
            Self::DismissNotifications { prefix, id, group } => json!([prefix, id, group]),
            Self::PlaySound { path, volume } => json!([path, volume]),
            Self::Speak {
                text,
                language,
                rate,
            } => json!([text, language, rate]),
            Self::MeasureText { text, size, weight } => json!([text, size, weight]),
            Self::Announce { text }
            | Self::WriteClipboard { text }
            | Self::ShowTooltip { text }
            | Self::ShareText { text } => json!([text]),
            Self::AddToCalendar {
                title,
                starts_ms,
                ends_ms,
                location,
                notes,
            } => json!([title, starts_ms, ends_ms, location, notes]),
            Self::WriteSecret { name, value } => json!([name, value]),
            Self::ReadSecret { name } | Self::SetAppIcon { name } => json!([name]),
            Self::AddThemePicture { url } => json!([url]),
            Self::TriggerHaptic { strength } => json!([strength]),
            Self::PlayHaptics { events } => json!([events]),
            Self::WriteClipboardImage { encoded, mime } => json!([encoded, mime]),
            Self::RecordFailure {
                identifier,
                name,
                error,
                trace,
            } => json!([identifier, name, error, trace]),
            Self::ScrollToMessage {
                message,
                animated,
                align,
            } => json!([message, animated, align]),
            Self::AiGenerate {
                request,
                prompt,
                instructions,
                maximum_tokens,
                spec,
            } => json!([request, prompt, instructions, maximum_tokens, spec]),
            Self::DeveloperLog { line } => json!([line]),
            Self::Has { method } => json!([method.name()]),
            Self::DispatchGateway { message } => json!([message]),
            Self::DispatchGatewayMany { messages } => json!([messages]),
            Self::SendGateway { frame } => json!([frame]),
            Self::SpeechAvailability { language } => json!([language]),
            Self::SetIntents { intents } => json!([intents]),
            Self::SetMotion { rate } => json!([rate]),
            Self::CapturePhoto {
                request,
                front,
                max_side,
            } => json!([request, front, max_side]),
            Self::RecordAudio { request, seconds } => json!([request, seconds]),
            Self::StopRecording { request }
            | Self::CancelCapture { request }
            | Self::CancelNetworkRequest { request }
            | Self::CancelWebAuth { request }
            | Self::CancelFilePick { request } => json!([request]),
            Self::ShowAlert { title, message } => json!([title, message]),
            Self::OpenSheet { sheet, spec } | Self::UpdateSheet { sheet, spec } => {
                json!([sheet, spec])
            }
            Self::CloseSheet { sheet } => json!([sheet]),
            Self::ShowToast { toast, spec } => json!([toast, spec]),
            Self::CloseToast { toast } => json!([toast]),
            Self::Confirm { request, spec } | Self::PickDate { request, spec } => {
                json!([request, spec])
            }
            Self::EditMedia { request, url } => json!([request, url]),
            Self::PickFile {
                request,
                extensions,
            } => json!([request, extensions]),
            Self::WebAuth {
                request,
                url,
                callback,
            } => json!([request, url, callback]),
            Self::PickedMedia { slot } | Self::PickedVideoUrl { slot } => json!([slot]),
            Self::OfferPick { encoded, name } => json!([encoded, name]),
            Self::RenderImage { spec } => json!([spec]),
            Self::PressNode {
                wanted,
                prefix,
                after,
                label,
            } => json!([wanted, prefix, after, label]),
            Self::OpenUrl { url } => json!([url]),
            Self::SetAudioRate { rate } => json!([rate]),
            Self::KeepAwake { on } | Self::KeepAlive { on } | Self::PrivacyScreen { on } => {
                json!([on])
            }
            Self::ContinueWork { request, title } => json!([request, title]),
            Self::ReportWork {
                request,
                title,
                permille,
                subtitle,
            } => json!([request, title, permille, subtitle]),
            Self::EndWork { request, success } => json!([request, success]),
            Self::SetCutout { visible } => json!([visible]),
            Self::FocusComposer { focus } => json!([focus]),
            Self::InsertComposerText { text, replace } => json!([text, replace]),
            Self::PictureInPicture { width, height } => json!([width, height]),
            Self::VerifySignature { directory, main } => json!([directory, main]),
        }
    }
}
