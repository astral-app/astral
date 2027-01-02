use astral_pluto_vm::marks::Marks;

macro_rules! capabilities {
    ($($variant:ident = $value:literal, $description_key:literal, $icon:literal;)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Capability {
            $($variant),+
        }

        impl Capability {
            pub const ALL: &[Capability] = &[$(Capability::$variant),+];

            pub const fn value(self) -> &'static str {
                match self {
                    $(Capability::$variant => $value),+
                }
            }

            pub const fn description_key(self) -> &'static str {
                match self {
                    $(Capability::$variant => $description_key),+
                }
            }

            pub fn description(self) -> &'static str {
                crate::support::translations::tr(self.description_key())
            }

            pub const fn icon(self) -> &'static str {
                match self {
                    $(Capability::$variant => $icon),+
                }
            }

            pub const fn sensitive(self) -> bool {
                matches!(
                    self,
                    Self::Network
                        | Self::DiscordApi
                        | Self::GatewaySend
                        | Self::DiscordMessagesSend
                        | Self::WebInject
                        | Self::Camera
                        | Self::Microphone
                )
            }

            pub fn parse(value: &str) -> Option<Capability> {
                match value {
                    $($value => Some(Capability::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

impl Capability {
    /// What text a plugin gets through this permission is made from.
    pub fn marks(self) -> Marks {
        match self {
            Self::DiscordMessages
            | Self::DiscordMessagesContent
            | Self::EventsMessages
            | Self::EventsMessagesFilter
            | Self::MessagesDisplay
            | Self::UiComposer
            | Self::UiMessageActions
            | Self::UiNotifications => Marks::MESSAGE,
            Self::EventsGateway | Self::GatewaySend | Self::DiscordApi => {
                Marks::MESSAGE | Marks::ACCOUNT
            }
            Self::DiscordGuilds
            | Self::DiscordMembers
            | Self::DiscordUsers
            | Self::DiscordRelationships
            | Self::DiscordAccounts
            | Self::DiscordSettings
            | Self::DiscordVoice => Marks::ACCOUNT,
            _ => Marks::NONE,
        }
    }
}

pub fn is_known(permission: &str) -> bool {
    Capability::parse(permission).is_some()
        || crate::host::phoenix::module_of_permission(permission).is_some()
}

pub fn names() -> impl Iterator<Item = &'static str> {
    Capability::ALL.iter().map(|capability| capability.value())
}

pub fn problems(permissions: &[String]) -> Vec<String> {
    permissions
        .iter()
        .filter(|permission| !is_known(permission))
        .map(|permission| {
            format!(
                "permission '{permission}' does not exist{}",
                astral_lint::suggest::hint(permission, names())
            )
        })
        .collect()
}

pub fn manifest_problems(manifest: &str) -> Vec<String> {
    let declared: Vec<String> = toml::from_str::<toml::Table>(manifest)
        .ok()
        .and_then(|table| {
            table
                .get("permissions")
                .and_then(toml::Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(toml::Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
        })
        .unwrap_or_default();

    problems(&declared)
}

capabilities! {
    DiscordGuilds = "discord.guilds", "ASTRAL_PERMISSION_DISCORD_GUILDS", "res://ic_mana_server";
    DiscordMembers = "discord.members", "ASTRAL_PERMISSION_DISCORD_MEMBERS", "res://ic_mana_group";
    DiscordPermissions = "discord.permissions", "ASTRAL_PERMISSION_DISCORD_PERMISSIONS", "res://ic_mana_shield";
    DiscordMessages = "discord.messages", "ASTRAL_PERMISSION_DISCORD_MESSAGES", "res://ic_mana_chat";
    DiscordMessagesContent = "discord.messages.content", "ASTRAL_PERMISSION_DISCORD_MESSAGES_CONTENT", "res://ic_mana_chat";
    DiscordVoice = "discord.voice", "ASTRAL_PERMISSION_DISCORD_VOICE", "res://ic_mana_microphone";
    DiscordApi = "discord.api", "ASTRAL_PERMISSION_DISCORD_API", "res://ic_mana_shield";
    DiscordMessagesSend = "discord.messages.send", "ASTRAL_PERMISSION_DISCORD_MESSAGES_SEND", "res://ic_mana_chat";
    MessagesDisplay = "messages.display", "ASTRAL_PERMISSION_MESSAGES_DISPLAY", "res://ic_mana_chat";
    EventsMessages = "events.messages", "ASTRAL_PERMISSION_EVENTS_MESSAGES", "res://ic_mana_chat";
    EventsMessagesFilter = "events.messages.filter", "ASTRAL_PERMISSION_EVENTS_MESSAGES_FILTER", "res://ic_mana_chat";
    EventsLifecycle = "events.lifecycle", "ASTRAL_PERMISSION_EVENTS_LIFECYCLE", "res://ic_mana_calendar";
    UiClipboard = "ui.clipboard", "ASTRAL_PERMISSION_UI_CLIPBOARD", "res://ic_mana_copy";
    NetDiscord = "net.discord", "ASTRAL_PERMISSION_NET_DISCORD", "res://ic_mana_shield";
    EventsGateway = "events.gateway", "ASTRAL_PERMISSION_EVENTS_GATEWAY", "res://ic_mana_bell";
    GatewaySend = "gateway.send", "ASTRAL_PERMISSION_GATEWAY_SEND", "res://ic_mana_bell";
    MessagesLocal = "messages.local", "ASTRAL_PERMISSION_MESSAGES_LOCAL", "res://ic_mana_chat";
    Background = "background", "ASTRAL_PERMISSION_BACKGROUND", "res://ic_mana_theme_midnight";
    Diagnostics = "diagnostics", "ASTRAL_PERMISSION_DIAGNOSTICS", "res://ic_mana_bug";
    Internal = "internal", "ASTRAL_PERMISSION_INTERNAL", "res://ic_mana_shield";
    Commands = "commands", "ASTRAL_PERMISSION_COMMANDS", "res://ic_mana_slash";
    UiText = "ui.text", "ASTRAL_PERMISSION_UI_TEXT", "res://ic_mana_text";
    UiImages = "ui.images", "ASTRAL_PERMISSION_UI_IMAGES", "res://ic_mana_image";
    UiPress = "ui.press", "ASTRAL_PERMISSION_UI_PRESS", "res://ic_mana_circle_play";
    UiNavigate = "ui.navigate", "ASTRAL_PERMISSION_UI_NAVIGATE", "res://ic_mana_link";
    UiComposer = "ui.composer", "ASTRAL_PERMISSION_UI_COMPOSER", "res://ic_mana_chat";
    UiMessageBackground = "ui.message_background", "ASTRAL_PERMISSION_UI_MESSAGE_BACKGROUND", "res://ic_mana_chat";
    UiDialogs = "ui.dialogs", "ASTRAL_PERMISSION_UI_DIALOGS", "res://ic_mana_chat";
    UiPatch = "ui.patch", "ASTRAL_PERMISSION_UI_PATCH", "res://ic_mana_paint_palette";
    UiInsert = "ui.insert", "ASTRAL_PERMISSION_UI_INSERT", "res://ic_mana_paint_palette";
    FilesRead = "files.read", "ASTRAL_PERMISSION_FILES_READ", "res://ic_mana_image";
    MediaSave = "media.save", "ASTRAL_PERMISSION_MEDIA_SAVE", "res://ic_mana_download";
    MediaPicker = "media.picker", "ASTRAL_PERMISSION_MEDIA_PICKER", "res://ic_mana_image";
    MediaOffer = "media.offer", "ASTRAL_PERMISSION_MEDIA_OFFER", "res://ic_mana_image";
    UiHaptics = "ui.haptics", "ASTRAL_PERMISSION_UI_HAPTICS", "res://ic_mana_bell";
    UiToasts = "ui.toasts", "ASTRAL_PERMISSION_UI_TOASTS", "res://ic_mana_bell";
    UiNotifications = "ui.notifications", "ASTRAL_PERMISSION_UI_NOTIFICATIONS", "res://ic_mana_bell";
    Audio = "audio", "ASTRAL_PERMISSION_AUDIO", "res://ic_mana_bell";
    UiMessageActions = "ui.message_actions", "ASTRAL_PERMISSION_UI_MESSAGE_ACTIONS", "res://ic_mana_chat";
    UiWebAuth = "ui.web_auth", "ASTRAL_PERMISSION_UI_WEB_AUTH", "res://ic_mana_link";
    DiscordUsers = "discord.users", "ASTRAL_PERMISSION_DISCORD_USERS", "res://ic_mana_user";
    DiscordAccounts = "discord.accounts", "ASTRAL_PERMISSION_DISCORD_ACCOUNTS", "res://ic_mana_group";
    DiscordSettings = "discord.settings", "ASTRAL_PERMISSION_DISCORD_SETTINGS", "res://ic_mana_paint_palette";
    WebInject = "web.inject", "ASTRAL_PERMISSION_WEB_INJECT", "res://ic_mana_window_launch";
    DiscordRelationships = "discord.relationships", "ASTRAL_PERMISSION_DISCORD_RELATIONSHIPS", "res://ic_mana_friends";
    Network = "network", "ASTRAL_PERMISSION_NETWORK", "res://ic_mana_link";
    Rooms = "rooms", "ASTRAL_PERMISSION_ROOMS", "res://ic_mana_group";
    Storage = "storage", "ASTRAL_PERMISSION_STORAGE", "res://ic_mana_download";
    Secrets = "secrets", "ASTRAL_PERMISSION_SECRETS", "res://ic_mana_lock";
    Ai = "ai", "ASTRAL_PERMISSION_AI", "res://ic_mana_chat";
    Intents = "intents", "ASTRAL_PERMISSION_INTENTS", "res://ic_mana_window_launch";
    SensorsMotion = "sensors.motion", "ASTRAL_PERMISSION_SENSORS_MOTION", "res://ic_mana_mobile_phone";
    Camera = "camera", "ASTRAL_PERMISSION_CAMERA", "res://ic_mana_image";
    Microphone = "microphone", "ASTRAL_PERMISSION_MICROPHONE", "res://ic_mana_bell";
    ShareReceive = "share.receive", "ASTRAL_PERMISSION_SHARE_RECEIVE", "res://ic_mana_share";
}
