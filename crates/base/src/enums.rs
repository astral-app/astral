use crate::abi::{NAME_HEADER, NAME_TYPING, NAME_VOTER};

macro_rules! lua_enums {
    ($($enum_name:ident { $($member:ident = $value:literal),+ $(,)? })+) => {
        $(
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
            #[repr(u8)]
            pub enum $enum_name {
                #[default]
                $($member),+
            }

            impl $enum_name {
                pub const COUNT: usize = [$($value),+].len();

                pub const fn value(self) -> &'static str {
                    match self {
                        $(Self::$member => $value),+
                    }
                }

                pub fn parse(value: &str) -> Option<Self> {
                    match value {
                        $($value => Some(Self::$member),)+
                        _ => None,
                    }
                }
            }
        )+

        pub const ALL: &[(&str, &[(&str, &str)])] = &[
            $((stringify!($enum_name), &[$((stringify!($member), $value)),+])),+
        ];
    };
}

macro_rules! lua_number_enums {
    ($($enum_name:ident { $($member:ident = $value:literal),+ $(,)? })+) => {
        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $enum_name {
                $($member),+
            }

            impl $enum_name {
                pub const fn value(self) -> i64 {
                    match self {
                        $(Self::$member => $value),+
                    }
                }

                pub const fn parse(value: i64) -> Option<Self> {
                    match value {
                        $($value => Some(Self::$member),)+
                        _ => None,
                    }
                }
            }
        )+

        pub const ALL_NUMBERS: &[(&str, &[(&str, i64)])] = &[
            $((stringify!($enum_name), &[$((stringify!($member), $value)),+])),+
        ];
    };
}

lua_number_enums! {
    TextStyle {
        Bold = 1,
        Italic = 2,
        Underline = 4,
    }
    MessageFlag {
        Crossposted = 1,
        IsCrosspost = 2,
        SuppressEmbeds = 4,
        SourceMessageDeleted = 8,
        Urgent = 16,
        HasThread = 32,
        Ephemeral = 64,
        Loading = 128,
        FailedToMentionSomeRoles = 256,
        SuppressNotifications = 4096,
        IsVoiceMessage = 8192,
        HasSnapshot = 16384,
        IsComponentsV2 = 32768,
    }
    MemberFlag {
        DidRejoin = 1,
        CompletedOnboarding = 2,
        BypassesVerification = 4,
        StartedOnboarding = 8,
        IsGuest = 16,
        StartedHomeActions = 32,
        CompletedHomeActions = 64,
        QuarantinedUsername = 128,
        DmSettingsUpsellAcknowledged = 512,
        QuarantinedGuildTag = 1024,
    }
    MessageType {
        Default = 0,
        RecipientAdd = 1,
        RecipientRemove = 2,
        Call = 3,
        ChannelNameChange = 4,
        ChannelIconChange = 5,
        ChannelPinnedMessage = 6,
        UserJoin = 7,
        GuildBoost = 8,
        ThreadCreated = 18,
        Reply = 19,
        ChatInputCommand = 20,
        ThreadStarterMessage = 21,
        ContextMenuCommand = 23,
        AutoModerationAction = 24,
        PollResult = 46,
    }
}

lua_enums! {
    Target {
        MessageAuthor = "message.author",
        MessageTimestamp = "message.timestamp",
        ChannelName = "channel.name",
        MemberName = "member.name",
        ComposerPlaceholder = "composer.placeholder",
        ProfileName = "profile.name",
    }
    Failure {
        Offline = "offline",
        Timeout = "timeout",
        Refused = "refused",
        Missing = "missing",
        Limit = "limit",
        Server = "server",
        Unavailable = "unavailable",
        Invalid = "invalid",
        Other = "other",
    }
    Seam {
        UserPanel = "you-bar-card",
        ChannelList = "channel-list-panel",
        VoiceButtons = "voice-panel-buttons",
        VoiceTray = "voice-panel-tray",
        VoiceDock = "voice-dock-over-keyboard",
    }
    NodeKind {
        Author = "author",
        Reply = "reply",
        Channel = "channel",
        Member = "member",
        Composer = "composer",
        Profile = "profile",
        Timestamp = "timestamp",
    }
    Shape {
        Pill = "pill",
        Op = "op",
        Text = "text",
        Bars = "bars",
    }
    Event {
        AppForeground = "app.foreground",
        AppBackground = "app.background",
        AppInactive = "app.inactive",
        AppearanceChange = "appearance.change",
        FontScaleChange = "font_scale.change",
        AppMemoryWarning = "app.memory_warning",
        AppScreenshot = "app.screenshot",
        ScreenChange = "screen.change",
        NetworkOnline = "network.online",
        NetworkOffline = "network.offline",
        AddonsChange = "addons.change",
        AccountSwitch = "account.switch",
        MessageCreate = "message.create",
        MessageFilter = "message.filter",
        MessagesAhead = "messages.ahead",
        MessagesVisible = "messages.visible",
        Gateway = "gateway",
        GatewaySend = "gateway.send",
        VoiceGatewaySend = "voice_gateway.send",
        VoiceGatewayReceive = "voice_gateway.receive",
        VoiceState = "voice.state",
        VoiceSpeaking = "voice.speaking",
        NotificationReply = "notification.reply",
        StickerPick = "picker.sticker",
        EmojiPick = "picker.emoji",
        GifPick = "picker.gif",
        LinkOpen = "link.open",
        MessagePress = "message.press",
        MessageDoublePress = "message.double_press",
        ComposerChange = "composer.change",
        PictureInPictureStart = "picture_in_picture.start",
        PictureInPictureStop = "picture_in_picture.stop",
        AudioPlayback = "audio.playback",
        SoundPlay = "sound.play",
        ShareReceive = "share.receive",
        BackgroundRefresh = "background.refresh",
        SheetChange = "sheet.change",
        NotificationPush = "notification.push",
    }
    NoteVoice {
        Soft = "soft",
        Bell = "bell",
        Wood = "wood",
        Glass = "glass",
        Retro = "retro",
    }
    BackgroundWork {
        Continued = "continued",
        Short = "short",
        None = "none",
    }
    SheetItemType {
        Heading = "heading",
        Text = "text",
        Code = "code",
        Message = "message",
        Image = "image",
        Video = "video",
        Attachment = "attachment",
        Row = "row",
        Column = "column",
        Buttons = "buttons",
        Input = "input",
        Divider = "divider",
        Spacer = "spacer",
        Icon = "icon",
        Web = "web",
    }
    SheetAlign {
        Start = "start",
        Center = "center",
        End = "end",
        Top = "top",
    }
    SheetColor {
        Primary = "primary",
        Muted = "muted",
        Link = "link",
        Positive = "positive",
        Danger = "danger",
    }
    Direction {
        Row = "row",
        Column = "column",
    }
    ButtonStyle {
        Primary = "primary",
        Secondary = "secondary",
        Danger = "danger",
    }
    ScrollAlign {
        Start = "start",
        End = "end",
        Visible = "visible",
    }
    PatchNodeType {
        View = "view",
        Text = "text",
        Image = "image",
        Stack = "stack",
    }
    InsertNodeType {
        View = "view",
        Text = "text",
        Image = "image",
        Player = "player",
        Lottie = "lottie",
        Hscroll = "hscroll",
        Slider = "slider",
        Native = "native",
        Input = "input",
    }
    MessageAct {
        Reply = "reply",
        Edit = "edit",
        AddReaction = "add_reaction",
        CopyText = "copy_text",
        ViewProfile = "view_profile",
        OpenMenu = "message_actions",
    }
    InsertPosition {
        Start = "start",
        End = "end",
    }
    Justify {
        Start = "start",
        Center = "center",
        End = "end",
    }
    Align {
        Start = "start",
        Center = "center",
        End = "end",
        Stretch = "stretch",
    }
    ReplyPlacement {
        Above = "above",
        Bubble = "bubble",
        Inside = "inside",
    }
    NamePlacement {
        Above = "above",
        Inside = "inside",
    }
    TimePlacement {
        Header = "header",
        Inline = "inline",
        Hidden = "hidden",
    }
    BubbleGrouping {
        Grouped = "grouped",
        Separate = "separate",
        Joined = "joined",
    }
    Fact {
        Key = "key",
        ReplyToMe = "reply_to_me",
    }
    TextKind {
        Avatar = "avatar",
        Header = "header",
        Voter = "voter",
        Typing = "typing",
        Mention = "mention",
        Message = "message",
    }
    ImageItemType {
        Rect = "rect",
        Circle = "circle",
        Text = "text",
    }
    FontWeight {
        Regular = "regular",
        Semibold = "semibold",
        Bold = "bold",
    }
    TextAlign {
        Left = "left",
        Center = "center",
        Right = "right",
    }
    OptionType {
        String = "string",
        Integer = "integer",
        Number = "number",
        Boolean = "boolean",
        User = "user",
        Channel = "channel",
        Role = "role",
        Mentionable = "mentionable",
        Attachment = "attachment",
    }
    MediaKind {
        Video = "video",
        Image = "image",
    }
    PickedMediaType {
        Image = "image",
        Video = "video",
        Audio = "audio",
        Unknown = "unknown",
    }
    DispatchProblem {
        UnknownEvent = "unknown_event",
        MissingField = "missing_field",
        InvalidField = "invalid_field",
        Undelivered = "undelivered",
        AnswerLoop = "answer_loop",
    }
    Route {
        MessageHistory = "GET /channels/{channel_id}/messages",
        SendMessage = "POST /channels/{channel_id}/messages",
        EditMessage = "PATCH /channels/{channel_id}/messages/{message_id}",
        DeleteMessage = "DELETE /channels/{channel_id}/messages/{message_id}",
        MarkRead = "POST /channels/{channel_id}/messages/{message_id}/ack",
        PinnedMessages = "GET /channels/{channel_id}/messages/pins",
        StartTyping = "POST /channels/{channel_id}/typing",
        PrepareUploads = "POST /channels/{channel_id}/attachments",
        CreateThread = "POST /channels/{channel_id}/threads",
        SearchServer = "GET /guilds/{guild_id}/messages/search",
        ServerChannels = "GET /guilds/{guild_id}/channels",
        BanMember = "PUT /guilds/{guild_id}/bans/{user_id}",
        UserProfile = "GET /users/{user_id}/profile",
        RunCommand = "POST /interactions",
        SearchGifs = "GET /gifs/search",
        TrendingGifs = "GET /gifs/trending",
    }
    DispatchType {
        Ready = "READY",
        ReadySupplemental = "READY_SUPPLEMENTAL",
        Resumed = "RESUMED",
        SessionsReplace = "SESSIONS_REPLACE",
        MessageCreate = "MESSAGE_CREATE",
        MessageUpdate = "MESSAGE_UPDATE",
        MessageDelete = "MESSAGE_DELETE",
        MessageDeleteBulk = "MESSAGE_DELETE_BULK",
        MessageAck = "MESSAGE_ACK",
        MessageReactionAdd = "MESSAGE_REACTION_ADD",
        MessageReactionRemove = "MESSAGE_REACTION_REMOVE",
        MessageReactionRemoveAll = "MESSAGE_REACTION_REMOVE_ALL",
        TypingStart = "TYPING_START",
        PresenceUpdate = "PRESENCE_UPDATE",
        UserUpdate = "USER_UPDATE",
        UserNoteUpdate = "USER_NOTE_UPDATE",
        UserSettingsProtoUpdate = "USER_SETTINGS_PROTO_UPDATE",
        RelationshipAdd = "RELATIONSHIP_ADD",
        RelationshipUpdate = "RELATIONSHIP_UPDATE",
        RelationshipRemove = "RELATIONSHIP_REMOVE",
        GuildCreate = "GUILD_CREATE",
        GuildUpdate = "GUILD_UPDATE",
        GuildDelete = "GUILD_DELETE",
        GuildMemberAdd = "GUILD_MEMBER_ADD",
        GuildMemberUpdate = "GUILD_MEMBER_UPDATE",
        GuildMemberRemove = "GUILD_MEMBER_REMOVE",
        GuildMembersChunk = "GUILD_MEMBERS_CHUNK",
        GuildRoleCreate = "GUILD_ROLE_CREATE",
        GuildRoleUpdate = "GUILD_ROLE_UPDATE",
        GuildRoleDelete = "GUILD_ROLE_DELETE",
        GuildEmojisUpdate = "GUILD_EMOJIS_UPDATE",
        GuildStickersUpdate = "GUILD_STICKERS_UPDATE",
        ChannelCreate = "CHANNEL_CREATE",
        ChannelUpdate = "CHANNEL_UPDATE",
        ChannelDelete = "CHANNEL_DELETE",
        ChannelPinsUpdate = "CHANNEL_PINS_UPDATE",
        ChannelRecipientAdd = "CHANNEL_RECIPIENT_ADD",
        ChannelRecipientRemove = "CHANNEL_RECIPIENT_REMOVE",
        ThreadCreate = "THREAD_CREATE",
        ThreadUpdate = "THREAD_UPDATE",
        ThreadDelete = "THREAD_DELETE",
        ThreadListSync = "THREAD_LIST_SYNC",
        ThreadMemberUpdate = "THREAD_MEMBER_UPDATE",
        ThreadMembersUpdate = "THREAD_MEMBERS_UPDATE",
        VoiceStateUpdate = "VOICE_STATE_UPDATE",
        VoiceServerUpdate = "VOICE_SERVER_UPDATE",
        CallCreate = "CALL_CREATE",
        CallUpdate = "CALL_UPDATE",
        CallDelete = "CALL_DELETE",
        InteractionCreate = "INTERACTION_CREATE",
        InteractionSuccess = "INTERACTION_SUCCESS",
        InteractionFailure = "INTERACTION_FAILURE",
    }
    LiveSource {
        Relationships = "relationships",
        Servers = "servers",
        PrivateChannels = "private_channels",
    }
    Relationship {
        Friend = "friend",
        Blocked = "blocked",
        Incoming = "incoming",
        Outgoing = "outgoing",
    }
}

impl Relationship {
    const DISCORD_FRIEND: i64 = 1;
    const DISCORD_BLOCKED: i64 = 2;
    const DISCORD_INCOMING: i64 = 3;
    const DISCORD_OUTGOING: i64 = 4;

    pub const fn from_discord(kind: i64) -> Option<Self> {
        match kind {
            Self::DISCORD_FRIEND => Some(Self::Friend),
            Self::DISCORD_BLOCKED => Some(Self::Blocked),
            Self::DISCORD_INCOMING => Some(Self::Incoming),
            Self::DISCORD_OUTGOING => Some(Self::Outgoing),
            _ => None,
        }
    }
}

impl OptionType {
    pub const fn discord_type(self) -> i64 {
        match self {
            Self::String => 3,
            Self::Integer => 4,
            Self::Boolean => 5,
            Self::User => 6,
            Self::Channel => 7,
            Self::Role => 8,
            Self::Mentionable => 9,
            Self::Number => 10,
            Self::Attachment => 11,
        }
    }
}

impl TextKind {
    pub const fn from_wire(kind: i32) -> Self {
        match kind {
            NAME_HEADER => Self::Header,
            NAME_VOTER => Self::Voter,
            NAME_TYPING => Self::Typing,
            _ => Self::Avatar,
        }
    }
}

/// The value of a choice that was written without its enum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Text(&'static str),
    Number(i64),
}

fn choices_named(name: &str) -> impl Iterator<Item = (&'static str, Choice)> {
    let texts = ALL.iter().flat_map(|(owner, members)| {
        members
            .iter()
            .map(move |(member, value)| (*owner, *member, Choice::Text(value)))
    });
    let numbers = ALL_NUMBERS.iter().flat_map(|(owner, members)| {
        members
            .iter()
            .map(move |(member, value)| (*owner, *member, Choice::Number(*value)))
    });

    texts
        .chain(numbers)
        .filter(move |(_, member, _)| *member == name)
        .map(|(owner, _, value)| (owner, value))
}

/// What `.Text` stands for, or the enums that disagree about it. No enum has an unknown name.
pub fn choice(name: &str) -> Result<Choice, Vec<&'static str>> {
    let mut found = choices_named(name);
    let first = found.next().ok_or_else(Vec::new)?.1;

    if found.all(|(_, value)| value == first) {
        Ok(first)
    } else {
        Err(choices_named(name).map(|(owner, _)| owner).collect())
    }
}

/// Every name a choice can have.
pub fn choice_names() -> impl Iterator<Item = &'static str> {
    let texts = ALL.iter().flat_map(|(_, members)| members.iter());
    let numbers = ALL_NUMBERS.iter().flat_map(|(_, members)| members.iter());

    texts
        .map(|(member, _)| *member)
        .chain(numbers.map(|(member, _)| *member))
}
