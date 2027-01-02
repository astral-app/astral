---@meta astral

---@alias astral.Argb integer
---@alias astral.ColorLike astral.Color|astral.Argb|string
---@alias astral.Snowflake string
---@alias astral.ChannelId astral.Snowflake
---@alias astral.EmojiId astral.Snowflake
---@alias astral.GuildId astral.Snowflake
---@alias astral.MessageId astral.Snowflake
---@alias astral.RoleId astral.Snowflake
---@alias astral.StickerId astral.Snowflake
---@alias astral.UserId astral.Snowflake
---@alias astral.SettingValue boolean|string|number

---@class astral.Role
---@field id astral.RoleId
---@field name string
---@field position integer
---@field hoist boolean shown apart in the member list
---@field colors? { primary_color?: integer, secondary_color?: integer, tertiary_color?: integer }

---@class astral.Guild
---@field id astral.GuildId
---@field name string
---@field owner_id astral.UserId
---@field icon string the icon hash, empty without one; API 0.1.44
---@field roles table<astral.RoleId, astral.Role>
---@field emojis { id: astral.EmojiId, name: string, animated: boolean, available: boolean }[]
---@field stickers { id: astral.StickerId, name: string, available: boolean }[] API 0.1.20

---@class astral.ReadState
---@field ack_message_id? astral.MessageId the last message you read
---@field last_message_id? astral.MessageId the newest message Discord knows of in the channel
---@field unread boolean a message arrived after the last one you read
---@field mention_count integer mentions of you since then
---@field badge_count integer

---@class astral.Member
---@field roles astral.RoleId[]
---@field nick? string
---@field joined_at? string
---@field flags? integer
---@field avatar? string
---@field communication_disabled_until? string

---@class astral.User
---@field id astral.UserId
---@field username string
---@field global_name? string
---@field bot? boolean
---@field avatar? string
---@field avatar_decoration_data? { asset: string }
---@field primary_guild? { identity_guild_id: astral.GuildId, identity_enabled: boolean, tag: string, badge: string }
---@field premium_type? integer

---@class astral.MessageReference
---@field channel_id astral.ChannelId
---@field message_id astral.MessageId
---@field guild_id? astral.GuildId

---@class astral.Message
---@field id astral.MessageId
---@field channel_id astral.ChannelId
---@field type astral.MessageType
---@field author astral.User
---@field webhook_id? astral.Snowflake
---@field reference? astral.MessageReference
---@field content? string cached text; needs discord.messages.content
---@field flags integer Discord's message flags, such as 4 for suppressed embeds
---@field embeds integer how many embeds the message has
---@field reactions { emoji_id?: astral.EmojiId, emoji_name?: string, count: integer, burst_count: integer, me: boolean }[]

---@class astral.Node
---@field kind astral.NodeKind
---@field text string
---@field user_id? astral.UserId
---@field author_id? astral.UserId
---@field channel_id? astral.ChannelId
---@field guild_id? astral.GuildId
---@field message_id? astral.MessageId
---@field media? string[] in a message menu that was opened by holding a photo, video, GIF or sticker, the addresses of what was held; API 0.29.0
---@field emoji? string
---@field burst? boolean
---@field count? integer
---@field within? string for `avatar` text runs, the accessibility id of the nearest named ancestor, such as `navigation.channel:<id>` for voice users; API 0.1.44
---@field in_list? boolean for `avatar` text runs, true inside a list, such as a reaction's user sheet; API 0.1.44
local Node = {}
---@return astral.Message?
function Node:message() end
---@return astral.Guild?
function Node:guild() end
---@return astral.Member?
function Node:member() end
---@return astral.User?
function Node:user() end
---@return integer?
function Node:permissions() end
---@return boolean
function Node:is_bot() end

---@enum astral.Target
local Target = {
	MessageAuthor = "message.author",
	MessageTimestamp = "message.timestamp",
	ChannelName = "channel.name",
	MemberName = "member.name",
	ComposerPlaceholder = "composer.placeholder",
	ProfileName = "profile.name",
}

---@enum astral.Failure
local Failure = {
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

---@enum astral.Seam
local Seam = {
	UserPanel = "you-bar-card",
	ChannelList = "channel-list-panel",
	VoiceButtons = "voice-panel-buttons",
	VoiceTray = "voice-panel-tray",
	VoiceDock = "voice-dock-over-keyboard",
}

---@enum astral.NodeKind
local NodeKind = {
	Author = "author",
	Reply = "reply",
	Channel = "channel",
	Member = "member",
	Composer = "composer",
	Profile = "profile",
	Timestamp = "timestamp",
}

---@enum astral.Shape
local Shape = {
	Pill = "pill",
	Op = "op",
	Text = "text",
	Bars = "bars",
}

---@enum astral.Event
local Event = {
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

---@enum astral.NoteVoice
local NoteVoice = {
	Soft = "soft",
	Bell = "bell",
	Wood = "wood",
	Glass = "glass",
	Retro = "retro",
}

---@enum astral.BackgroundWork
local BackgroundWork = {
	Continued = "continued",
	Short = "short",
	None = "none",
}

---@enum astral.SheetItemType
local SheetItemType = {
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

---@enum astral.SheetAlign
local SheetAlign = {
	Start = "start",
	Center = "center",
	End = "end",
	Top = "top",
}

---@enum astral.SheetColor
local SheetColor = {
	Primary = "primary",
	Muted = "muted",
	Link = "link",
	Positive = "positive",
	Danger = "danger",
}

---@enum astral.Direction
local Direction = {
	Row = "row",
	Column = "column",
}

---@enum astral.ButtonStyle
local ButtonStyle = {
	Primary = "primary",
	Secondary = "secondary",
	Danger = "danger",
}

---@enum astral.ScrollAlign
local ScrollAlign = {
	Start = "start",
	End = "end",
	Visible = "visible",
}

---@enum astral.PatchNodeType
local PatchNodeType = {
	View = "view",
	Text = "text",
	Image = "image",
	Stack = "stack",
}

---@enum astral.InsertNodeType
local InsertNodeType = {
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

---@enum astral.MessageAct
local MessageAct = {
	Reply = "reply",
	Edit = "edit",
	AddReaction = "add_reaction",
	CopyText = "copy_text",
	ViewProfile = "view_profile",
	OpenMenu = "message_actions",
}

---@enum astral.InsertPosition
local InsertPosition = {
	Start = "start",
	End = "end",
}

---@enum astral.Justify
local Justify = {
	Start = "start",
	Center = "center",
	End = "end",
}

---@enum astral.Align
local Align = {
	Start = "start",
	Center = "center",
	End = "end",
	Stretch = "stretch",
}

---@enum astral.ReplyPlacement
local ReplyPlacement = {
	Above = "above",
	Bubble = "bubble",
	Inside = "inside",
}

---@enum astral.NamePlacement
local NamePlacement = {
	Above = "above",
	Inside = "inside",
}

---@enum astral.TimePlacement
local TimePlacement = {
	Header = "header",
	Inline = "inline",
	Hidden = "hidden",
}

---@enum astral.BubbleGrouping
local BubbleGrouping = {
	Grouped = "grouped",
	Separate = "separate",
	Joined = "joined",
}

---@enum astral.Fact
local Fact = {
	Key = "key",
	ReplyToMe = "reply_to_me",
}

---@enum astral.TextKind
local TextKind = {
	Avatar = "avatar",
	Header = "header",
	Voter = "voter",
	Typing = "typing",
	Mention = "mention",
	Message = "message",
}

---@enum astral.ImageItemType
local ImageItemType = {
	Rect = "rect",
	Circle = "circle",
	Text = "text",
}

---@enum astral.FontWeight
local FontWeight = {
	Regular = "regular",
	Semibold = "semibold",
	Bold = "bold",
}

---@enum astral.TextAlign
local TextAlign = {
	Left = "left",
	Center = "center",
	Right = "right",
}

---@enum astral.OptionType
local OptionType = {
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

---@enum astral.MediaKind
local MediaKind = {
	Video = "video",
	Image = "image",
}

---@enum astral.PickedMediaType
local PickedMediaType = {
	Image = "image",
	Video = "video",
	Audio = "audio",
	Unknown = "unknown",
}

---@enum astral.DispatchProblem
local DispatchProblem = {
	UnknownEvent = "unknown_event",
	MissingField = "missing_field",
	InvalidField = "invalid_field",
	Undelivered = "undelivered",
	AnswerLoop = "answer_loop",
}

---@enum astral.Route
local Route = {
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

---@enum astral.DispatchType
local DispatchType = {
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

---@enum astral.LiveSource
local LiveSource = {
	Relationships = "relationships",
	Servers = "servers",
	PrivateChannels = "private_channels",
}

---@enum astral.Relationship
local Relationship = {
	Friend = "friend",
	Blocked = "blocked",
	Incoming = "incoming",
	Outgoing = "outgoing",
}

---@enum astral.TextStyle
local TextStyle = {
	Bold = 1,
	Italic = 2,
	Underline = 4,
}

---@enum astral.MessageFlag
local MessageFlag = {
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

---@enum astral.MemberFlag
local MemberFlag = {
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

---@enum astral.MessageType
local MessageType = {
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

---@enum astral.Permission
local Permission = {
	CREATE_INSTANT_INVITE = 1,
	KICK_MEMBERS = 2,
	BAN_MEMBERS = 4,
	ADMINISTRATOR = 8,
	MANAGE_CHANNELS = 16,
	MANAGE_GUILD = 32,
	ADD_REACTIONS = 64,
	VIEW_AUDIT_LOG = 128,
	PRIORITY_SPEAKER = 256,
	STREAM = 512,
	VIEW_CHANNEL = 1024,
	SEND_MESSAGES = 2048,
	SEND_TTS_MESSAGES = 4096,
	MANAGE_MESSAGES = 8192,
	EMBED_LINKS = 16384,
	ATTACH_FILES = 32768,
	READ_MESSAGE_HISTORY = 65536,
	MENTION_EVERYONE = 131072,
	USE_EXTERNAL_EMOJIS = 262144,
	VIEW_GUILD_INSIGHTS = 524288,
	CONNECT = 1048576,
	SPEAK = 2097152,
	MUTE_MEMBERS = 4194304,
	DEAFEN_MEMBERS = 8388608,
	MOVE_MEMBERS = 16777216,
	USE_VAD = 33554432,
	CHANGE_NICKNAME = 67108864,
	MANAGE_NICKNAMES = 134217728,
	MANAGE_ROLES = 268435456,
	MANAGE_WEBHOOKS = 536870912,
	MANAGE_GUILD_EXPRESSIONS = 1073741824,
	USE_APPLICATION_COMMANDS = 2147483648,
	REQUEST_TO_SPEAK = 4294967296,
	MANAGE_EVENTS = 8589934592,
	MANAGE_THREADS = 17179869184,
	CREATE_PUBLIC_THREADS = 34359738368,
	CREATE_PRIVATE_THREADS = 68719476736,
	USE_EXTERNAL_STICKERS = 137438953472,
	SEND_MESSAGES_IN_THREADS = 274877906944,
	USE_EMBEDDED_ACTIVITIES = 549755813888,
	MODERATE_MEMBERS = 1099511627776,
	VIEW_CREATOR_MONETIZATION_ANALYTICS = 2199023255552,
	USE_SOUNDBOARD = 4398046511104,
	CREATE_GUILD_EXPRESSIONS = 8796093022208,
	CREATE_EVENTS = 17592186044416,
	USE_EXTERNAL_SOUNDS = 35184372088832,
	SEND_VOICE_MESSAGES = 70368744177664,
	SEND_POLLS = 562949953421312,
	USE_EXTERNAL_APPS = 1125899906842624,
	PIN_MESSAGES = 2251799813685248,
	BYPASS_SLOWMODE = 4503599627370496,
}

---@class astral.Color
---@field value astral.Argb
---@field Black astral.Color
---@field White astral.Color
---@field Blurple astral.Color
---@overload fun(argb: astral.Argb): astral.Color
local Color = {}
---@param argb astral.Argb
---@return astral.Color
function Color.new(argb) end
---@param argb astral.Argb
---@return astral.Color
function Color.argb(argb) end
---@param red integer
---@param green integer
---@param blue integer
---@param alpha? integer
---@return astral.Color
function Color.rgb(red, green, blue, alpha) end
---@param text string
---@return astral.Color
function Color.hex(text) end
---@param value astral.ColorLike
---@return astral.Color
function Color.from(value) end
---@param backgrounds astral.ColorLike[]
---@return astral.Color
function Color.contrasting(backgrounds) end
---@param value any
---@return boolean
function Color.is(value) end
---@return integer red, integer green, integer blue, integer alpha
function Color:channels() end
---@return astral.Color
function Color:opaque() end
---@param alpha integer
---@return astral.Color
function Color:with_alpha(alpha) end
---@return boolean
function Color:is_transparent() end
---@return number
function Color:luminance() end

---@class astral.PillOptions
---@field color? astral.ColorLike
---@field colors? astral.ColorLike[]
---@field text_color? astral.ColorLike
---@field shape? astral.Shape
---@field icon? string
---@field tint? astral.ColorLike
---@field sheen? boolean
---@field joins_badge? boolean
---@field trailing? boolean

---@class astral.BuiltPill
---@field text string
---@field color astral.Argb
---@field text_color astral.Argb
---@field colors? astral.Argb[]
---@field shape astral.Shape
---@field icon? string
---@field tint? astral.Argb
---@field sheen? boolean
---@field joins_badge? boolean
---@field trailing? boolean

---@class astral.Pill
---@field text string
---@field shape astral.Shape
---@field stops astral.Color[]
---@field text_color? astral.Color
---@overload fun(text: string, options?: astral.PillOptions): astral.Pill
local Pill = {}
---@param text string
---@param options? astral.PillOptions
---@return astral.Pill
function Pill.new(text, options) end
---@param value any
---@return boolean
function Pill.is(value) end
---@param color astral.ColorLike
---@return astral.Pill
function Pill:color(color) end
---@param colors astral.ColorLike[]
---@return astral.Pill
function Pill:gradient(colors) end
---@param color astral.ColorLike
---@return astral.Pill
function Pill:text_colored(color) end
---@param shape astral.Shape
---@return astral.Pill
function Pill:shaped(shape) end
---Sweeps a light band across a gradient pill, like Discord's holographic role colors.
---@param enabled? boolean
---@return astral.Pill
function Pill:sheen(enabled) end
---Takes over Discord's own badge in the author row, such as a forum post's OP badge: the pill reads "OP · <text>" and Discord's badge hides.
---@param enabled? boolean
---@return astral.Pill
function Pill:joins_badge(enabled) end
---Places the pill after the message timestamp instead of before it.
---@param enabled? boolean
---@return astral.Pill
function Pill:trailing(enabled) end
---Makes the pill tappable; the decorator's `on_press(node, action)` receives `action`.
---@param action string
---@return astral.Pill
function Pill:on_press(action) end
---@return astral.BuiltPill
function Pill:build() end

---@class astral.Class
---@field new fun(...): any
---@field is fun(value: any): boolean
---@field super? astral.Class

---@class astral.NumberOptions
---@field min number
---@field max number
---@field step? number
---@field default? number
---@field subtitle? string
---@field section? string
---@field icon? string

---@class astral.SettingOptions
---@field subtitle? string
---@field section? string
---@field icon? string
---@field searchable? boolean choice settings only: open the options on a page with search, up to 256 options, API 0.1.36
---@field segmented? boolean choice settings only: show two to four options as Discord's segmented control under the title, API 0.3.0

---@class astral.ChoiceOption
---@field value string
---@field title string
---@field subtitle? string

---@class astral.Section
---@field title string
local Section = {}
---@param key string
---@param title string
---@param default boolean
---@param options? string|astral.SettingOptions
---@return boolean
function Section:switch(key, title, default, options) end
---@param key string
---@param title string
---@param callback fun()
---@param options? string|{ subtitle: string?, icon: string?, detail: string? }
function Section:button(key, title, callback, options) end
---@param key string
---@param title string
---@param options? { subtitle: string?, tone: "info"|"danger"? }
function Section:notice(key, title, options) end
---@param key string
---@param title string
---@param default? string
---@param options? string|astral.SettingOptions
---@return string
function Section:color(key, title, default, options) end
function Section:text(key, title, default, options) end
---A row that opens a searchable picker of Discord users, channels, servers or roles; stores newline-separated IDs, API 0.2.0.
---@param key string
---@param title string
---@param kind "users"|"channels"|"guilds"|"roles"
---@param options? string|astral.SettingOptions
---@return string
function Section:entities(key, title, kind, options) end
---@param key string
---@param title string
---@param options astral.NumberOptions
---@return number
function Section:number(key, title, options) end
---@param key string
---@param title string
---@param choices astral.ChoiceOption[]
---@param default string
---@param options? string|astral.SettingOptions
---@return string
function Section:choice(key, title, choices, default, options) end

---@alias astral.Decoration astral.Pill|astral.PillOptions|(astral.Pill|astral.PillOptions)[]|nil

---@class astral
---@field on_reload? fun(previous: table<string, any>) runs after a hot reload with the previous `astral.state`
---@field on_stop? fun() runs once when the plugin stops, before its hooks are removed
---@field id string
---@field api string
astral = {}
astral.Target = Target
astral.Failure = Failure
astral.Seam = Seam
astral.NodeKind = NodeKind
astral.Shape = Shape
astral.Event = Event
astral.NoteVoice = NoteVoice
astral.BackgroundWork = BackgroundWork
astral.SheetItemType = SheetItemType
astral.SheetAlign = SheetAlign
astral.SheetColor = SheetColor
astral.Direction = Direction
astral.ButtonStyle = ButtonStyle
astral.ScrollAlign = ScrollAlign
astral.PatchNodeType = PatchNodeType
astral.InsertNodeType = InsertNodeType
astral.MessageAct = MessageAct
astral.InsertPosition = InsertPosition
astral.Justify = Justify
astral.Align = Align
astral.ReplyPlacement = ReplyPlacement
astral.NamePlacement = NamePlacement
astral.TimePlacement = TimePlacement
astral.BubbleGrouping = BubbleGrouping
astral.Fact = Fact
astral.TextKind = TextKind
astral.ImageItemType = ImageItemType
astral.FontWeight = FontWeight
astral.TextAlign = TextAlign
astral.OptionType = OptionType
astral.MediaKind = MediaKind
astral.PickedMediaType = PickedMediaType
astral.DispatchProblem = DispatchProblem
astral.Route = Route
astral.DispatchType = DispatchType
astral.LiveSource = LiveSource
astral.Relationship = Relationship
astral.TextStyle = TextStyle
astral.MessageFlag = MessageFlag
astral.MemberFlag = MemberFlag
astral.MessageType = MessageType
astral.Permission = Permission
astral.Color = Color
astral.Pill = Pill

---@param ... any
function astral.log(...) end
---What kind of refusal an error raised by astral is, such as the second result of `pcall(astral.ui.share_file, file)`; nil for an error of the addon's own code. The text of the error stays as it was. API 0.31.0.
---@param problem any
---@return astral.Failure?
function astral.error_kind(problem) end

---@generic T: table
---@param name string
---@param members T
---@return T
function astral.enum(name, members) end

---@param name string
---@param parent? astral.Class
---@return astral.Class|table
function astral.class(name, parent) end

---@param key string
---@param value astral.SettingValue
function astral.on_setting(key, value) end

---The platform the plugin runs on. Signing folds `if astral.platform == "ios" then … end` into each platform's bytecode, so the other branch is never compiled. API 0.2.0.
---@type "ios"|"android"
astral.platform = "ios"
---Whether this client provides an API, such as "ui.sheet" or "Event.VoiceGatewaySend": platform-backed functions ask the platform, the rest check the astral table.
---@param path string
---@return boolean
function astral.supports(path) end

---@type table<string, any>
astral.state = {}

---@class astral.Signal
---@field value any
local Signal = {}
---Reads the value; a mounted view that reads it while drawing redraws when it changes.
---@return any
function Signal:get() end
---Changes the value and tells its subscribers and the mounted views that read it; an unchanged non-table value does nothing.
---@param value any
function Signal:set(value) end
---Sets the value to `change(value)`.
---@param change fun(value: any): any
function Signal:update(change) end
---Calls `watcher(value)` on each change; returns a function that stops it.
---@param watcher fun(value: any)
---@return fun()
function Signal:subscribe(watcher) end
---A value that redraws every `astral.ui.mount` view that read it with `get` when `set` changes it. API 0.1.42.
---@param initial? any
---@return astral.Signal
function astral.signal(initial) end

---@class astral.LiveChange
---@field added table[] rows that are new, or that `where` lets in now
---@field changed table[] rows with a new name, type or other field
---@field removed table[] rows that are gone, or that `where` leaves out now, as they were last known
---@field away boolean whether it happened while astral did not listen, such as while Discord was closed
---@field fresh boolean whether the rows started over, such as on the first start or for another account, so that `added` holds all of them
---@class astral.LiveOptions
---@field from astral.LiveSource relationships are `{ id, type, nickname, since, user_ignored, user = { id, username, global_name, avatar, bot } }` with an `astral.Relationship` as type; servers are `{ id, name, icon, owner_id }`; private channels are `{ id, type, name, icon, owner_id, recipient_ids, is_message_request, is_spam }`
---@field where? fun(row: table): boolean keeps only the rows it returns true for
---@field on_change? fun(change: astral.LiveChange)
---@field remember? string a name to keep the rows under between starts, for each account. What changed while Discord was closed then arrives as a change with `away`. Needs `storage`
---@class astral.LiveRows
---@field all fun(self: astral.LiveRows): table[]
---@field get fun(self: astral.LiveRows, id: string): table?
---@field count fun(self: astral.LiveRows): integer
---@field remove fun(self: astral.LiveRows) stops following
---Follows what Discord knows about your relationships, servers or private channels: astral fills the rows, keeps them current and tells `on_change` only what was added, changed or removed, shortly after Discord has it. The rows start empty and are filled within moments. Only Discord's complete list at the start of a session decides that a row went away unseen, and a server with an outage stays. With `remember`, a row that only Discord's own store had and the list leaves out goes away with an empty change, as that is no news. Relationships need `discord.relationships`, the others `discord.guilds`. API 0.39.0.
---@param options astral.LiveOptions
---@return astral.LiveRows
function astral.live(options) end

astral.settings = {}
---@type table<string, astral.SettingValue>
astral.settings.values = {}
---@param key string
---@param title string
---@param default boolean
---@param options? astral.SettingOptions
---@return boolean
function astral.settings.switch(key, title, default, options) end
---@param key string
---@param title string
---@param choices astral.ChoiceOption[]
---@param default string
---@param options? astral.SettingOptions
---@return string
function astral.settings.choice(key, title, choices, default, options) end
---@param key string
---@param title string
---@param options astral.NumberOptions
---@return number
function astral.settings.number(key, title, options) end
function astral.settings.text(key, title, default, options) end
---@param key string
---@param title string
---@param default? string
---@param options? astral.SettingOptions
---@return string
function astral.settings.color(key, title, default, options) end
---A row that opens a searchable picker of Discord users, channels, servers or roles; stores newline-separated IDs, API 0.2.0.
---@param key string
---@param title string
---@param kind "users"|"channels"|"guilds"|"roles"
---@param options? astral.SettingOptions
---@return string
function astral.settings.entities(key, title, kind, options) end
---@class astral.IdList the IDs a setting holds, each once and in order; `#list` counts them
---@field ids string[]
local IdList = {}
---@param id string|integer|nil
---@return boolean
function IdList:contains(id) end
---The IDs stored in a text setting, such as one of `astral.settings.entities`, whatever separates them. The text is read
---once and again only after it changed, so `astral.settings.list("users"):contains(id)` is cheap for every message. API 0.34.0.
---@param key string
---@return astral.IdList
function astral.settings.list(key) end
---Adds a tappable row to the plugin's settings page that calls `callback` when pressed.
---@param key string
---@param title string
---@param callback fun()
---@param options? { subtitle: string?, section: string?, icon: string?, detail: string? }
function astral.settings.button(key, title, callback, options) end
---Adds a read-only notice row to the plugin's settings page, API 0.1.44.
---@param key string
---@param title string
---@param options? { subtitle: string?, section: string?, tone: "info"|"danger"? }
function astral.settings.notice(key, title, options) end
---The stored value of a setting, else the default its row or `settings.toml` declared, else `fallback`.
---@param key string
---@param fallback? astral.SettingValue
---@return astral.SettingValue?
function astral.settings.get(key, fallback) end
---@param key string
---@param value astral.SettingValue
function astral.settings.set(key, value) end
---@param title string
---@return astral.Section
function astral.settings.section(title) end
---@param value string
---@param title string
---@param subtitle? string
---@return astral.ChoiceOption
function astral.settings.option(value, title, subtitle) end
---@param key string
---@param listener fun(value: astral.SettingValue, key: string)
function astral.settings.on_change(key, listener) end
---Runs `func(group)` as a task while at least one of these switches is on, now or later, and cancels the group when all of them are off. What the function starts through the group stops with it, so a feature that is switched off costs nothing. API 0.35.0.
---@param keys string|string[]
---@param func fun(group: astral.TaskGroup)
function astral.settings.while_on(keys, func) end
---@class astral.SettingSchemaEntry
---@field key string
---@field type "switch"|"choice"|"number"|"text"|"color"|"notice"
---@field title string an i18n key
---@field subtitle? string an i18n key
---@field section? string an i18n key
---@field default? boolean|number|string
---@field choices? { value: string, title: string, subtitle?: string }[] titles are i18n keys
---@field min? number
---@field max? number
---@field step? number
---@field max_length? integer
---Declares settings rows from schema entries, translating their i18n keys. astral calls it with the plugin's `settings.toml` before `main.lua` runs. API 0.1.45.
---@param entries astral.SettingSchemaEntry[]
function astral.settings.apply_schema(entries) end

astral.i18n = {}
---@type string
astral.i18n.locale = ""
---The device's preferred languages, most preferred first, as BCP 47 tags that usually carry the region, such as `en-AT`. API 0.2.0.
---@type string[]
astral.i18n.languages = {}
---A `count` value picks the key's plural form (a `[KEY]` table of `one`, `few`, `other`, ...) by the locale's CLDR rules (API 0.5.0).
---@param key string|integer A key from i18n/, or the integer id signing compiles a literal key to (API 0.2.0).
---@param values? table<string, string|number>
---@return string
function astral.i18n.t(key, values) end
---`value` grouped and punctuated for the device's preferred language, such as `1.234,5` in German; nil for NaN or infinity. API 0.5.0.
---@param value number
---@param options? { fraction?: integer } fraction: the exact number of fraction digits; by default up to three, trailing zeros dropped
---@return string?
function astral.i18n.number(value, options) end
---The local date of a Unix timestamp in milliseconds, written for the device's preferred language and its calendar. API 0.5.0.
---@param milliseconds integer
---@param options? { length?: "short"|"medium"|"long", time?: boolean } length defaults to medium; time adds hours and minutes, with the phone's 12- or 24-hour clock
---@return string?
function astral.i18n.date(milliseconds, options) end
---`text` for comparing and searching without capitals in every language, unlike `string.lower`, which only knows A to Z: `fold("ПРИВЕТ") == fold("привет")`. Not for showing, and positions in it do not fit the original, because the length can change. API 0.28.0.
---@param text string
---@return string
function astral.i18n.fold(text) end
---Which of two texts comes first for readers of the device's preferred language: -1 for `left`, 1 for `right`, 0 when they are equal. Numbers inside names go by value, so `room2` comes before `room10`. API 0.28.0.
---@param left string
---@param right string
---@return integer
function astral.i18n.compare(left, right) end
---Discord's own translation of `key` (such as `"CROP"`) in the first of the device's preferred languages Discord ships, else British English, with `{name}` placeholders filled from `values`; nil when Discord has no such string. API 0.2.0.
---@param key string
---@param values? table<string, string|number>
---@return string?
function astral.i18n.discord(key, values) end

---@class astral.HapticEvent
---@field time? number milliseconds from the start, default 0
---@field intensity? number 0 to 1, default 1
---@field sharpness? number 0 (round) to 1 (crisp), default 0.5
---@field duration? number milliseconds of continuous vibration; leave out for a tap

---@class astral.VoiceState
---@field user_id astral.UserId
---@field channel_id astral.ChannelId
---@field guild_id? astral.GuildId
---@field self_mute boolean
---@field self_deaf boolean
---@field self_video boolean
---@field self_stream boolean
---@field mute boolean
---@field deaf boolean
---@field suppress boolean
---@field speaking? boolean set by `astral.voice.members`
---@field me? boolean whether this is the signed-in user

astral.voice = {}
---Your own voice state, or `nil` outside voice. Needs `discord.voice`; API 0.5.0.
---@return astral.VoiceState?
function astral.voice.state() end
---Everyone in a voice channel, your own by default, with `speaking` and `me`. Needs `discord.voice`; API 0.5.0.
---@param channel_id? astral.ChannelId
---@return astral.VoiceState[]
function astral.voice.members(channel_id) end
---The user IDs speaking in your call right now. Needs `discord.voice`; API 0.5.0.
---@return string[]
function astral.voice.speaking() end
---@class astral.VoiceStream
---@field rid? string the simulcast layer, such as `"100"` for full quality
---@field type? string `video`
---@field active? boolean
---@field quality? integer 0 to 100
---@field bitrate? integer the most bits per second Discord sends
---@field framerate? integer the most frames per second
---@field width? integer the largest width
---@field height? integer the largest height
---The codecs your voice connection settled on and the video streams Discord sends, as the voice server (op 4) and Discord (op 12) last stated them: `{ audio_codec?, video_codec?, streams }`. Needs `discord.voice`; API 0.7.0.
---@return { audio_codec?: string, video_codec?: string, streams: astral.VoiceStream[] }
function astral.voice.media() end

astral.haptics = {}
---Plays up to 64 haptic events within 10 seconds: Core Haptics on iOS, a vibration waveform on Android, where sharpness is ignored. Needs `ui.haptics`; API 0.3.0.
---@param events astral.HapticEvent[]
---@return boolean played false when the phone has no haptic motor or its last pattern was refused
function astral.haptics.pattern(events) end

---A sound or a spoken text that `handle = true` asked for.
---@class astral.Sound
---@field id integer
---@field stop fun(self: astral.Sound) ends this one and leaves the plugin's others alone

astral.audio = {}
---Reads a text aloud after those that wait already. With `handle = true` it returns an `astral.Sound` that can stop it, or nil when it did not start (API 0.35.0).
---@param text string
---@param options? { language: string?, rate: number? }
---@return boolean
---@overload fun(text: string, options: { language: string?, rate: number?, handle: true }): astral.Sound?
function astral.audio.speak(text, options) end
---Plays a sound beside those of other plugins; the oldest of more than eight ends. With `handle = true` it returns an `astral.Sound` that can stop it, or nil when it did not start (API 0.35.0).
---@param file string
---@param options? { volume: number? }
---@return boolean
---@overload fun(file: string, options: { volume: number?, handle: true }): astral.Sound?
function astral.audio.play(file, options) end
---@class astral.Note
---@field pitch number the MIDI note, 0 to 127: 60 is middle C, and 12 more is an octave up
---@field time? number milliseconds from the start, up to 10000, default 0
---@field strength? number 0 to 1, default 1
---@field voice? astral.NoteVoice the voice of this note alone

---@class astral.NoteOptions
---@field voice? astral.NoteVoice default `astral.NoteVoice.Bell`
---@field length? number how many milliseconds a note rings, 40 to 2000, default 900
---@field brightness? number 0 (dull) to 1 (sharp), default 0.4
---@field echo? number 0 to 1, default 0

---Plays up to 32 notes, a chord or a little tune, without a sound file. A tune is made once and kept, so playing it again starts at once. With `handle = true` it returns an `astral.Sound` that can stop it, or nil when it did not start. Needs `audio`; API 0.37.0.
---@param notes astral.Note[]
---@param options? astral.NoteOptions | { volume: number? }
---@return boolean
---@overload fun(notes: astral.Note[], options: astral.NoteOptions | { volume: number?, handle: true }): astral.Sound?
function astral.audio.notes(notes, options) end
---Makes a tune ready in the background, so that `astral.audio.notes` with the same notes and options starts at once. Worth it for long tunes that must land on a moment. Needs `audio`; API 0.37.0.
---@param notes astral.Note[]
---@param options? astral.NoteOptions
function astral.audio.prepare(notes, options) end
---Ends all sounds and spoken texts of this plugin; those of others go on.
function astral.audio.stop() end
---Plays an https audio URL in Discord's own voice message player, which also fills the lock-screen now-playing card. Needs `audio`; API 0.1.33.
---@param url string
---@param options? { id: string?, title: string? }
---@return boolean started
function astral.audio.stream(url, options) end

---One moment of a score. It can hold a sound, a vibration and a node change together, or only one of them.
---@class astral.Cue
---@field time? number milliseconds from the start, up to 10000, default 0
---@field sound? string a sound file, as `astral.audio.play` takes it
---@field notes? astral.Note[] notes instead of a file, as `astral.audio.notes` takes them
---@field volume? number 0 to 1, default 1, for `sound` or `notes`
---@field voice? astral.NoteVoice for `notes`, default `astral.NoteVoice.Bell`
---@field length? number for `notes`: how many milliseconds a note rings, 40 to 2000, default 900
---@field brightness? number for `notes`: 0 (dull) to 1 (sharp), default 0.4
---@field echo? number for `notes`: 0 to 1, default 0
---@field haptics? astral.HapticEvent[] as `astral.haptics.pattern` takes them; their times count from the cue
---@field node? astral.Node|astral.ViewNode|integer the node to move
---@field to? astral.AnimatedValues the values `node` springs to, as `astral.ui.animate` takes them
---@field spring? {mass?: number, stiffness?: number, damping?: number}
---@field from? astral.AnimatedValues the values `node` starts from

---A score that `astral.score.play` started.
---@class astral.Score
---@field id integer
---@field stop fun(self: astral.Score) ends its sounds and vibration and drops the cues still to come; a node stays where its last cue sent it

astral.score = {}
---Plays sounds, vibration and node changes as one moment, such as a door slam's thud, bump and shake. astral checks and prepares all of up to 64 cues first, then starts them from one clock, each sooner by the delay the phone reports for it. A score has at most 8 sounds and 64 haptic events and starts its last cue within 10 seconds; the oldest of more than four scores ends. Returns nil and the reason when nothing starts: Phoenix refuses to move one of the nodes, or the user turned the addon's sounds off and there is nothing else. `astral.audio.stop` and stopping the plugin end its scores too. Each cue needs what the single functions need: `audio`, `ui.haptics` or `ui.patch`; API 0.40.0.
---@param cues astral.Cue[]
---@return astral.Score? score
---@return string? reason
function astral.score.play(cues) end

---@class astral.TaskGroup
---@field cancelled boolean
---@field add fun(self: astral.TaskGroup, cancel: fun()): fun() runs `cancel` when the group is cancelled, or now if it already was
---@field own fun(self: astral.TaskGroup, registration: astral.Registration): astral.Registration removes what `astral.ui.patch`, `astral.net.intercept` or any other function that returns a registration added when the group is cancelled (API 0.35.0)
---@field after fun(self: astral.TaskGroup, delay_ms: integer, callback: fun()): integer
---@field every fun(self: astral.TaskGroup, interval_ms: integer, callback: fun()): integer
---@field request fun(self: astral.TaskGroup, options: table, callback: fun(response: table)): integer `astral.net.request`, cancelled with the group
---@field discord fun(self: astral.TaskGroup, options: astral.DiscordApiRequest, callback: fun(response: table)): integer `astral.discord.request`, whose callback is skipped once the group is cancelled
---@field on fun(self: astral.TaskGroup, event: astral.Event, callback: fun(event: any): any, types?: (astral.DispatchType|string)[]): integer `astral.events.on`, switched off with the group (API 0.5.0)
---@field listen fun(self: astral.TaskGroup, topic: string, callback: fun(payload: any, sender: string)): integer `astral.bus.on`, switched off with the group (API 0.5.0)
---@field tap fun(self: astral.TaskGroup, module: string, callback: fun(call: astral.TappedCall)): integer `astral.events.tap`, removed with the group (API 0.5.0)
---@field worker fun(self: astral.TaskGroup, work: fun(arguments: any): any, arguments: any, callback: fun(result: any, error: string?)): integer `astral.worker.run`, whose callback is skipped once the group is cancelled (API 0.5.0)
---@field async fun(self: astral.TaskGroup, func: fun(...), ...): thread `astral.async`, stopped at its wait with the group, which runs what it deferred (API 0.5.0)
---@field scope fun(self: astral.TaskGroup, func: fun(group: astral.TaskGroup, ...), ...): astral.TaskGroup a child scope, cancelled with this one (API 0.5.0)
---@field cancel fun(self: astral.TaskGroup)
astral.task = {}
---One handle for a batch of timers and requests: `group:cancel()` stops every timer, cancels every request and skips every callback still to come, such as when a feature is switched off. API 0.1.54.
---@return astral.TaskGroup
function astral.task.group() end
---Structured cancellation: runs `func(group, ...)` as an `astral.async` task and returns the group. Everything started through the group, including child scopes and awaits, stops with `group:cancel()`: a task that waits or pauses goes no further and runs what it deferred, and one that cancels its own group stops at its next wait. An error in one of its tasks cancels the rest of the scope and is raised again. API 0.5.0; before API 0.35.0 only callbacks stopped, and only an error before the first await cancelled the scope.
---@param func fun(group: astral.TaskGroup, ...)
---@return astral.TaskGroup
function astral.task.scope(func, ...) end
---Pauses the task until the next tick so other work runs first. Only inside `astral.async`; long loops in a task also pause by themselves. API 0.8.0.
function astral.task.yield() end

astral.bus = {}
---Listens for messages other plugins, or this one, send on `topic`. The callback gets the payload and the sender's plugin id. At most 32 per plugin; API 0.1.54.
---@param topic string
---@param callback fun(payload: any, sender: string)
---@return integer subscription
function astral.bus.on(topic, callback) end
---@param subscription integer
---@return boolean
function astral.bus.off(subscription) end
---Sends a JSON-compatible payload of at most 64 KiB to every plugin listening on `topic`, after the current callback returns. API 0.1.54.
---@param topic string
---@param payload? any
function astral.bus.emit(topic, payload) end

astral.data = {}
---Freezes a JSON-compatible table, up to 16 MB, under `name` so this plugin's workers and other plugins read it without copying, and returns a read-only view of it. Views index, `#`, and `pairs` like tables; sharing again replaces it, and it ends when the plugin stops. At most 16 per plugin. API 0.5.0.
---@param name string
---@param value table
---@return table view
function astral.data.share(name, value) end
---Returns a read-only view of a table shared under `name` by this plugin, or by the plugin `plugin`, or nil. Workers get this function too. API 0.5.0.
---@param name string
---@param plugin? string
---@return table? view
function astral.data.get(name, plugin) end
---Copies a view, or part of one, into an ordinary table, for `table.sort` or `astral.json.encode`. API 0.5.0.
---@param view table
---@return table
function astral.data.copy(view) end

astral.plugins = {}
---Offers `methods` to other plugins as `spec` ("name@major.minor"), which the manifest must list under `[provides] api`. Exposing again replaces the table. API 0.5.0.
---@param spec string
---@param methods table<string, function>
function astral.plugins.expose(spec, methods) end
---Returns a proxy to the api another plugin exposes as `spec`, starting that plugin if needed. The manifest must list it under `[uses] api`. Arguments and results are copied as JSON. API 0.5.0.
---@param spec string
---@return table<string, function>
function astral.plugins.use(spec) end

astral.time = {}
---@class astral.IsoOptions
---@field local_time? boolean
---@class astral.ZoneOptions
---@field utc? boolean Count in UTC instead of the phone's time zone.
---@field zone? string Count in this time zone, such as "Europe/London", instead of the phone's; a name the phone does not know is an error. API 0.44.0.
---@class astral.ZoneReading
---@field name string the time zone's name, in its usual spelling
---@field abbreviation string what the clock there is called at that moment, such as "GMT" or "BST", or "+03" where the place has no short name
---@field offset_minutes integer How far the clock there is ahead of UTC at that moment.
---@field dst boolean Daylight saving time is on.
---@class astral.TimeParts
---@field year integer
---@field month integer 1 to 12
---@field day integer
---@field hour integer 0 to 23
---@field minute integer
---@field second integer
---@field millisecond integer
---@field weekday integer 1 for Monday to 7 for Sunday
---@field day_of_year integer
---@field offset_minutes integer How far the clock is ahead of UTC at that moment.
---@class astral.TimeFields
---@field year integer
---@field month? integer 1 to 12
---@field day? integer
---@field hour? integer 0 to 23
---@field minute? integer
---@field second? integer
---@field millisecond? integer
---@class astral.TimeAmount
---@field years? integer
---@field months? integer
---@field weeks? integer
---@field days? integer
---@field hours? integer
---@field minutes? integer
---@field seconds? integer
---@field milliseconds? integer
---Milliseconds since the Unix epoch.
---@return integer
function astral.time.now_ms() end
---@param delay_ms integer
---@param callback fun()
---@return integer
function astral.time.after(delay_ms, callback) end
---@param interval_ms integer
---@param callback fun()
---@return integer
function astral.time.every(interval_ms, callback) end
---Runs callback once no plugin code has run for a quarter second, or at deadline_ms (default 5000) at the latest.
---@param callback fun()
---@param deadline_ms? integer
---@return integer
function astral.time.idle(callback, deadline_ms) end
---Formats a time, or now, as "YYYY-MM-DD HH:MM UTC", or in the device's time zone without the suffix with `{ local_time = true }`.
---@param milliseconds? integer
---@param options? astral.IsoOptions
---@return string
function astral.time.iso(milliseconds, options) end
---@param timer integer
function astral.time.cancel(timer) end
---Reads a date such as Discord's `2026-12-25T18:00:00.000000+00:00`, or `2026-12-25 18:00` and `2026-12-25`, which count in the phone's time zone. Returns milliseconds since the Unix epoch, or nil when the text is no date. API 0.28.0.
---@param text string
---@param options? astral.ZoneOptions
---@return integer?
function astral.time.parse(text, options) end
---What the calendar and the clock show at a time, or now, in the phone's time zone. API 0.28.0.
---@param milliseconds? integer
---@param options? astral.ZoneOptions
---@return astral.TimeParts
function astral.time.parts(milliseconds, options) end
---The time at which the calendar and the clock show `parts`, or nil when there is no such date. A missing month or day is 1, and a missing part of the time of day is 0. API 0.28.0.
---@param parts astral.TimeFields
---@param options? astral.ZoneOptions
---@return integer?
function astral.time.from_parts(parts, options) end
---Moves a time by `amount`, back when a number is negative. Years, months, weeks and days keep the time of day even when the clock changes in between, and end on the last day of a shorter month; the rest is time that passes. Returns nil past the year 9999. API 0.28.0.
---@param milliseconds integer
---@param amount astral.TimeAmount
---@param options? astral.ZoneOptions
---@return integer?
function astral.time.add(milliseconds, amount, options) end
---The start of the minute, hour, day, week (from Monday), month or year that a time, or now, is in. API 0.28.0.
---@param unit string
---@param milliseconds? integer
---@param options? astral.ZoneOptions
---@return integer
function astral.time.start_of(unit, milliseconds, options) end
---How many times midnight passes from one time to another: 0 for the same day, 1 for the next one and -1 for the one before. API 0.28.0.
---@param from integer
---@param to integer
---@param options? astral.ZoneOptions
---@return integer
function astral.time.days_between(from, to, options) end
---What the clock in a time zone such as "Europe/London" is like at a time, or now; nil when the phone does not know that name. API 0.44.0.
---@param name string
---@param milliseconds? integer
---@return astral.ZoneReading?
function astral.time.zone(name, milliseconds) end
---The names of the time zones the phone knows, sorted, for a list to pick from. Ask once and keep the answer. API 0.44.0.
---@return string[]
function astral.time.zones() end

astral.base64 = {}
---Encodes bytes as standard base64.
---@param text string
---@return string
function astral.base64.encode(text) end
---Decodes standard or URL-safe base64, or returns nil for anything else.
---@param text string
---@return string?
function astral.base64.decode(text) end

astral.db = {}
---Runs one SQL statement in the plugin's own SQLite database and returns its rows as tables keyed by column name (NULL columns are absent); at most 10,000 rows. `params` fill `?` placeholders. Needs `storage`; API 0.2.0.
---@param sql string
---@param params? (string|number|boolean|nil)[]
---@return table<string, string|number>[]
function astral.db.query(sql, params) end
---Runs one SQL statement that changes the plugin's database, such as `CREATE TABLE`, `INSERT` or `UPDATE`, and returns how many rows it changed. The database holds up to 16 MiB, is removed with the plugin, and cannot attach other databases. Needs `storage`; API 0.2.0.
---@param sql string
---@param params? (string|number|boolean|nil)[]
---@return integer
function astral.db.exec(sql, params) end

astral.worker = {}
---Runs a pure function off the plugin's thread, in a fresh state with only the standard and Pluto libraries, then calls `callback(result, error)` on the plugin's thread. The function may use globals but no outer locals; `arguments` and the result are plain data. Each job gets 64 MiB and a billion instructions; at most 16 wait per plugin. API 0.3.0.
---@param work fun(arguments: any): any
---@param arguments any
---@param callback fun(result: any, error: string?)
---@return integer job
function astral.worker.run(work, arguments, callback) end

astral.crypto = {}
---SHA-256 of up to 2 MiB, as lowercase hex, or as 32 raw bytes with `"raw"`. API 0.2.0.
---@param data string
---@param format? "raw"
---@return string
function astral.crypto.sha256(data, format) end
---HMAC-SHA-256 of `data` under `key`, as lowercase hex, or as 32 raw bytes with `"raw"`. API 0.2.0.
---@param key string
---@param data string
---@param format? "raw"
---@return string
function astral.crypto.hmac_sha256(key, data, format) end
---`length` (1 to 1024) bytes from the system's secure random source. API 0.2.0.
---@param length integer
---@return string
function astral.crypto.random_bytes(length) end
---A random version 4 UUID such as `"0f8fad5b-d9cb-469f-a165-70867728950e"`. API 0.2.0.
---@return string
function astral.crypto.uuid() end
---Compares two strings in time that depends only on their length, for checking signatures and tokens. API 0.2.0.
---@param left string
---@param right string
---@return boolean
function astral.crypto.equal(left, right) end

astral.text = {}
---Splits text into user-perceived characters (grapheme clusters), so an emoji with skin tone or a flag stays whole. API 0.1.42.
---@param text string up to 1 MiB
---@return string[]
function astral.text.graphemes(text) end
---Counts user-perceived characters (grapheme clusters). API 0.1.42.
---@param text string up to 1 MiB
---@return integer
function astral.text.length(text) end
---The text in lowercase, accented and non-Latin letters included, which `string.lower` leaves as they are. API 0.46.0.
---@param text string
---@return string
function astral.text.lower(text) end
---The text in uppercase, accented and non-Latin letters included, which `string.upper` leaves as they are. API 0.46.0.
---@param text string
---@return string
function astral.text.upper(text) end
---@class astral.MarkdownRun
---@field start integer 1-based byte offset into the text
---@field length integer bytes
---@field style "marker"|"bold"|"italic"|"underline"|"strike"|"code"|"spoiler"|"heading1"|"heading2"|"heading3"|"subtext"|"quote"|"emoji"
---@field emoji? { id: string, name: string, animated: boolean } for `emoji`: which custom emoji it is
---Finds the formatting in a message's text, as Discord reads it. Each mark, such as `**` or `# `, is a `marker` run of its own, and formatting inside other formatting gives runs that overlap. Runs come in reading order and fit `astral.ui.composer` and a sheet's message, which skip `emoji` runs. API 0.38.0.
---@param text string up to 16 KiB; a longer one gives no runs
---@return astral.MarkdownRun[]
function astral.text.markdown(text) end
---Keeps text of unknown direction apart from what is around it, so an Arabic or Hebrew name does not move the numbers and words next to it. It adds two invisible marks (U+2068 and U+2069). API 0.37.0.
---@param text string up to 1 MiB
---@return string
function astral.text.isolate(text) end
---Shortens text to at most `limit` user-perceived characters, ending in `suffix` (default "…") when cut. API 0.1.42.
---@param text string up to 1 MiB
---@param limit integer
---@param suffix? string
---@return string
function astral.text.truncate(text, limit, suffix) end

astral.protobuf = {}
---Sets the boolean at a path of field numbers to true in a protobuf message, in every repeated match.
---@param text string the encoded message
---@param path integer[] field numbers from the outer message to the boolean
---@param options? { create?: boolean } creates missing messages along the path
---@return string? updated
---@return boolean changed
---@return boolean found
function astral.protobuf.set_bool_path(text, path, options) end
astral.snowflake = {}
---Milliseconds since 1970 for Discord's epoch (2015-01-01).
astral.snowflake.EPOCH = 1420070400000
---When a Discord id was created, in Unix milliseconds, or nil for anything that isn't an id.
---@param id string
---@return integer?
function astral.snowflake.timestamp(id) end
---The smallest id created at a Unix time in milliseconds, for `before`/`after` queries.
---@param milliseconds integer
---@return string?
function astral.snowflake.from_time(milliseconds) end
---Whether a string is a Discord id.
---@param id any
---@return boolean
function astral.snowflake.is_valid(id) end
---Orders two ids by creation: -1, 0 or 1, or nil when either isn't an id.
---@param left string
---@param right string
---@return integer?
function astral.snowflake.compare(left, right) end

---Runs `func` as a task that can pause on `astral.await` and `astral.sleep`; returns its coroutine. From API 0.8.0 a long loop in a task pauses every 8 ms and continues on the next tick instead of failing on the instruction budget. API 0.1.21.
---@param func fun(...)
---@return thread
function astral.async(func, ...) end
---Calls `start(..., done)` and pauses the task until `done` is called, then returns what `done` received. Works with any callback-last API, such as `astral.discord.request` or `astral.ui.confirm`. Only inside `astral.async`. API 0.1.21.
---@param start function
---@return any ...
function astral.await(start, ...) end
---Pauses the task for `milliseconds`. Only inside `astral.async`. API 0.1.21.
---@param milliseconds integer
function astral.sleep(milliseconds) end

astral.ui = {}
function astral.ui.alert(title, message) end
---@class astral.ConfirmSpec
---@field title string
---@field message? string
---@field image? string https URL shown above the title
---@field icon? string a Discord icon name such as "StarIcon", or a res:// URI, shown in a tile above the title
---@field subtitle? string a short line under the title
---@field details? { icon?: string, text: string }[] up to 6 rows in a card under the message
---@field confirm? string
---@field cancel? string
---@field destructive? boolean
---Asks a yes/no question in a native sheet and calls `callback(accepted)`.
---@param spec astral.ConfirmSpec
---@param callback fun(accepted: boolean)
---@return integer request
function astral.ui.confirm(spec, callback) end
---@class astral.DatePickerSpec
---@field title? string
---@field mode? "date"|"time"|"datetime" defaults to "date"
---@field initial? integer Unix milliseconds shown first, now by default
---@field minimum? integer Unix milliseconds
---@field maximum? integer Unix milliseconds
---Asks for a date or time with the system picker and calls `callback(milliseconds)`, or `callback(nil)` when cancelled. Needs `ui.dialogs` and API 0.1.21.
---@param spec astral.DatePickerSpec
---@param callback fun(milliseconds: integer?)
---@return integer request
function astral.ui.pick_date(spec, callback) end
---@class astral.CalendarEntry
---@field title string
---@field starts_at integer milliseconds since 1970
---@field ends_at? integer an hour after the start when left out
---@field location? string
---@field notes? string
---Opens the phone's calendar with a new event filled in, which the person can change, save or drop. Answers whether it could be opened. Needs `ui.dialogs`. API 0.29.0.
---@param entry astral.CalendarEntry
---@return boolean
function astral.ui.add_to_calendar(entry) end
---@class (partial) astral.SheetItemFields : astral.SheetItem
---@class astral.SheetItem
---@field type astral.SheetItemType
---@field text? string
---@field url? string https image for `image`
---@field decoration_url? string https image overlaid on `image`
---@field runs? { start: integer, length: integer, style: string, image?: string }[] styled byte ranges in `text`; `image` style uses an https image
---@field author? { name: string, color?: astral.ColorLike, avatar_url?: string, decoration_url?: string, guild_tag?: string, guild_badge_url?: string } author displayed by a `message`
---@field content? string message body for `message`
---@field attachments? astral.SheetItem[] media and files displayed below a `message`
---@field filename? string file name displayed by an `attachment`
---@field items? astral.SheetItem[] children of `row` and `column`
---@field grow? boolean takes the room left in a `row`, pushing later items to its end
---@field buttons? { label: string, action: string, style: astral.ButtonStyle?, disabled: boolean? }[] a `disabled` button is greyed out and ignores taps
---@field background? astral.SheetColor|astral.Argb|string fills the item as a rounded card
---@field border? astral.SheetColor|astral.Argb|string outlines the item as a rounded card
---@field border_width? number outline width, 1 by default
---@field radius? number card corner radius
---@field padding? number card inner padding
---@field direction? astral.Direction how `buttons` are laid out
---@field align? astral.SheetAlign where text sits, or `astral.SheetAlign.Top` to top-align a row's children
---@field color? astral.SheetColor|astral.Argb|string text or icon colour
---@field name? string Discord icon name for `icon`
---@field size? number font, icon, image or spacer size
---@field width? number fixed width for `image` or `video`
---@field fit? "cover" | "contain" image or video scaling mode
---@field bold? boolean
---@field round? boolean a circular `image`
---@field spacing? number gap between the children of `row` and `column`
---@field lines? integer at most this many lines of text
---@field action? string sent to the handler when the item is tapped or the input is submitted; an `input` without it has no send button
---@field long_action? string sent to the handler when the item is held
---@field touch? boolean a view gets every finger on it: `on_press(node, action, touches)` runs at most once a frame with the new `astral.Touch`es, and what Discord draws around it neither scrolls nor reacts meanwhile. It needs `action` and `label`; a screen reader's activation calls `on_press` without `touches` (API 0.37.0)
---@field label? string what VoiceOver and TalkBack read for a tappable item, API 0.2.0
---@field change_action? string sent with the input's text on every edit
---@field value? string what an `input` holds until something is typed in it; API 0.41.0
---@field key? string an `input` keeps its typed text and focus across `update` while its key stays the same
---@field height? number fixed height for `image` or `video`, or height of a scrolling `code` block (minimum with `fill`)
---@field fill? boolean a `code` block grows into the sheet's free space and scrolls inside it
---@class astral.Sheet
---@field title? string
---@field items astral.SheetItem[]
---@field header? astral.SheetItem[] pinned between the subtitle and the scrolling items
---@field footer? astral.SheetItem[] pinned under the scrolling items, above the keyboard
---@field expanded? boolean open at full height
---@field dismissable? boolean false stops swipe-down and outside taps from closing it; API 0.1.22
---@field grabber? boolean false hides the drag handle; API 0.1.22
---@field compact? boolean sizes the sheet to its content instead of a fixed height; API 0.1.23
---@field scrim? boolean false leaves Discord undimmed behind the sheet; API 0.1.54
---@field expand? boolean in `update`, opens a compact sheet to full height, as dragging it up would; API 0.1.54
---@class astral.SheetHandle
---@field id integer
---@field update fun(self: astral.SheetHandle, spec: astral.Sheet)
---@field close fun(self: astral.SheetHandle)
---Element helpers for sheets: `heading`, `text`, `code` (text, fields), `row` and `column` (children or fields, children), `image` (url, fields), `icon` (name, fields), `button` (label, action, fields), `buttons` (entries, fields), `input` (action, fields), `divider()` and `spacer(size)`. API 0.1.21.
astral.ui.build = {}
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.heading(text, fields) end
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.text(text, fields) end
---@param text string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.code(text, fields) end
---@param fields astral.SheetItem|astral.SheetItem[]
---@param children? astral.SheetItem[]
---@return astral.SheetItem
function astral.ui.build.row(fields, children) end
---@param fields astral.SheetItem|astral.SheetItem[]
---@param children? astral.SheetItem[]
---@return astral.SheetItem
function astral.ui.build.column(fields, children) end
---@param url string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.image(url, fields) end
---@param name string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.icon(name, fields) end
---@param label string
---@param action string
---@param fields? { style: astral.ButtonStyle?, disabled: boolean? }
---@return astral.SheetItem
function astral.ui.build.button(label, action, fields) end
---@param entries { label: string, action: string, style: astral.ButtonStyle?, disabled: boolean? }[]
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.buttons(entries, fields) end
---@param action string
---@param fields? astral.SheetItemFields
---@return astral.SheetItem
function astral.ui.build.input(action, fields) end
---@return astral.SheetItem
function astral.ui.build.divider() end
---@param size number
---@return astral.SheetItem
function astral.ui.build.spacer(size) end
---A web frame: an https URL or an HTML string, drawn `height` points tall (240 by default). Needs `network` and API 0.1.22.
---@param source string
---@param fields? table
---@return astral.SheetItem
function astral.ui.build.web(source, fields) end
---@class astral.MountedView
---@field state table
---@field update fun(changes: table?)
---@field close fun()
---Opens a sheet drawn by `render(state, view)`, which returns a sheet spec whose item lists may nest lists and skip `false`. A tap or submit on action `name` or `name:argument` calls `actions[name](state, value, argument, view)`; a returned table is merged into `state` and the sheet redraws. API 0.1.21.
---@param render fun(state: table, view: astral.MountedView): astral.Sheet
---@param state? table
---@param actions? table<string, fun(state: table, value: string, argument: string?, view: astral.MountedView): table?>
---@return astral.MountedView
function astral.ui.mount(render, state, actions) end
---Opens a Discord-styled bottom sheet. `handler(action, value)` gets taps and submitted input, then `"closed"` once.
---@param spec astral.Sheet
---@param handler fun(action: string, value: string)
---@return astral.SheetHandle
function astral.ui.sheet(spec, handler) end
---Shows a toast with a title and body; shorthand for `astral.toasts.show`. Needs `ui.toasts`.
---@param title string
---@param content? string
---@return astral.Toast
function astral.ui.toast(title, content) end
---@class astral.ToastButton
---@field content string
---@field variant? "primary"|"secondary"|"tertiary"
---@field on_press? fun(toast: astral.Toast) the toast stays open; call `toast:close()` to dismiss it
---@class astral.ToastOptions
---@field title? string
---@field content? string
---@field icon? string a `res://` asset such as `res://ic_mana_circle_check`
---@field tinted_icon? boolean tints the icon with the theme's icon colour; defaults to true
---@field duration? integer milliseconds before it closes; 0 keeps it until dismissed; leave it out and it stays 5 seconds, or up to 15 when its text takes longer to read in the user's language
---@field progress? number|false fills a bar to this fraction and holds the toast open; `false` clears it so the duration runs
---@field buttons? astral.ToastButton[]
---@field on_close? fun(toast: astral.Toast) runs once when the toast closes
---@field position? "top"|"bottom" the screen edge it slides in from; defaults to "top", API 0.1.54
---@field passthrough? boolean lets touches outside the card reach Discord while it shows, API 0.1.54
---@field announce? boolean reads the title and content aloud through VoiceOver or TalkBack; defaults to true, API 0.1.54
---@class astral.Toast
---@field id integer
---@field options astral.ToastOptions
---@field update fun(self: astral.Toast, changes: astral.ToastOptions)
---@field close fun(self: astral.Toast)
astral.toasts = {}
---Shows a toast at the top of the screen like Unbound's; up to three show at once. Needs `ui.toasts`.
---@param options astral.ToastOptions
---@return astral.Toast
function astral.toasts.show(options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.success(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.info(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.warning(title, options) end
---@param title string
---@param options? astral.ToastOptions
---@return astral.Toast
function astral.toasts.error(title, options) end
---Shows a short tooltip above the point the user last touched; needs `ui.toasts`.
---@param text string
function astral.ui.tooltip(text) end
function astral.ui.web_auth(url, callback_url, callback) end
function astral.ui.cancel_web_auth(request) end
function astral.ui.copy(value) end
---Copies a PNG, JPEG, GIF or WebP image of up to 8 MiB to the system clipboard; needs `ui.clipboard`, API 0.1.47.
---@param bytes string the encoded image
---@return boolean
function astral.ui.copy_image(bytes) end
---@return string?
function astral.ui.paste() end
---@param url string
---@return boolean
function astral.ui.open(url) end
---Opens a channel inside Discord, optionally at a message.
---@param channel_id astral.ChannelId
---@param message_id? astral.MessageId
---@return boolean opened
function astral.ui.open_channel(channel_id, message_id) end
---Opens Discord's User Settings, or one of its pages such as "account", "privacy", "appearance" or "notifications" (API 0.8.0).
---@param page? string
---@return boolean opened
function astral.ui.open_settings(page) end
---@class astral.ScrollOptions
---@field animated? boolean defaults to true
---@field align? astral.ScrollAlign defaults to `astral.ScrollAlign.Visible`, the least scrolling that shows it
---Scrolls the open chat to a message that is loaded in it.
---@param message_id astral.MessageId
---@param options? astral.ScrollOptions
---@return boolean scrolled false when the message is not loaded
function astral.ui.scroll_to(message_id, options) end
---@class astral.TextSpan
---@field text? string
---@field color? astral.ColorLike
---@field weight? integer
---@field link? string
---@field font? string
---@field bg? integer background colour behind the span, as ARGB
---@field bg_radius? number
---@field scale? number
---@field bold? boolean
---@field strike? boolean
---@field underline? boolean
---Changes how message text is drawn. Return a new list of spans, or nothing to keep Discord's.
---@param transform fun(spans: astral.TextSpan[], context: { message_id: astral.MessageId, author_id?: astral.UserId }): astral.TextSpan[]?
---@return astral.Registration
function astral.ui.text_transform(transform) end
---Rewrites the URL of every image Discord draws whose URL starts with `prefix`.
---@param prefix string
---@param rewrite fun(url: string): string?
---@return astral.Registration
function astral.ui.image_rewrite(prefix, rewrite) end
---Presses Discord's own control with this accessibility id, or the first starting with it when it ends in "*". With `after`, presses the control that many places later in screen order (API 0.1.34). With `label`, presses only a control with that accessibility label, and `string` names the Discord string it is, so it matches in every language (API 0.16.0).
---@param identifier string
---@param options? { after?: integer, label?: string, string?: string }
---@return boolean pressed
function astral.ui.press(identifier, options) end
---Sends one of Discord's elements an event it listens to, as if the person had done it, such as `longPress`, `rowLongPress`, `dismiss` or `pageSelect`. Takes the newest element with this accessibility id, or one starting with it when it ends in "*". `payload` holds what the event carries, by the names `astral.ui.on` gives it, such as `{ index = 2 }`. Addons that listen with `astral.ui.on` don't hear it. Elements for buying things, passwords and ending an account are off limits. Answers false and why when it wasn't sent: "missing", "not_listened", "off_limits", "payload" or "unsupported". On iOS it needs API 0.41.0, and before 0.45.0 it arrives up to a few seconds later while nothing is touched, so ask `astral.supports("ui.send_event")`. Needs `ui.press`; API 0.27.0. From API 0.45.0 it also takes a node, such as a list that answers for its rows and has no id of its own.
---@param identifier string|integer|astral.ViewNode
---@param event string
---@param payload? table<string, any>
---@return boolean sent
---@return string? problem
function astral.ui.send_event(identifier, event, payload) end
---The identifier of the last Discord node astral names that the user pressed, such as "message.sticker:<id>".
---@return string?
function astral.ui.last_press() end
---@class astral.ViewNode
---@field id integer
---@field type? string such as "view", "stack", "text" or "image"
---@field identifier? string the node's accessibilityId
---@field label? string the node's accessibility label
---@field text? string the start of a text node's text
---@field parent? integer
---@field children integer[] child ids in Discord's order
---A node of the view tree on screen, such as `node.node` from a patch target; nil once Discord removes it. Fields load from the tree on first use and stay in the table. Needs `ui.patch`; API 0.1.41.
---@param id integer
---@return astral.ViewNode?
function astral.ui.node(id) end
---The message the user last touched in a chat, such as the one whose media they opened, or nil. Needs `discord.messages` and API 0.1.18.
---@return { channel_id: astral.ChannelId, message_id: astral.MessageId }?
function astral.ui.last_message() end
---The https image, video and Lottie URLs Discord shows inside the node with this accessibility id, nearest first. Needs `ui.insert` and API 0.1.18.
---@param identifier string
---@return string[]
function astral.ui.media_under(identifier) end
---The text in the chat input right now.
---@return string
function astral.ui.composer_text() end
---The channel the chat input on screen writes to, or nil when there is none. Needs `ui.composer`. API 0.25.0.
---@return astral.Snowflake?
function astral.ui.composer_channel() end
function astral.ui.can_send_staged() end
---Whether the chat input is replying to a message. Needs `ui.composer`.
---@return boolean
function astral.ui.composer_replying() end
---Runs every decoration, patch, insert and text transform again on what is on screen.
---With a target only the parts of the screen that belong to that message, user or channel are asked again, which keeps an update about one person cheap (API 0.20.0; older versions refresh everything). A part that names nobody is asked too.
---`element` asks only what is attached to elements whose identifier starts with that text, such as `{ element = "composer" }`, or with one of several texts (API 0.32.0; older versions refresh everything).
---@param target? { message?: astral.MessageId, user?: astral.UserId, channel?: astral.ChannelId, element?: string|string[] }
function astral.ui.refresh(target) end
---Draws one message again as soon as Discord has stored it, for a callback that asked for `astral.discord.raw_message` too early and got nothing. Does nothing when the message is stored already, and gives up after about eight seconds (API 0.43.0).
---@param channel_id astral.ChannelId
---@param message_id astral.MessageId
function astral.ui.refresh_when_loaded(channel_id, message_id) end
---Types text into the chat input at the cursor, or replaces all of it. The text may be up to 10,000 characters long, counted as Discord does; before API 0.25.0 it was 4,000 bytes.
---@param text string
---@param options? { replace?: boolean }
---@return boolean inserted
function astral.ui.insert_text(text, options) end
---Focuses the chat input, or hides the keyboard when `focus` is false.
---@param focus? boolean defaults to true
---@return boolean
function astral.ui.focus_composer(focus) end
---Posts a system notification. A title over 120 characters or a body over 2,048 is shortened; before API 0.25.0 it was an error.
---@param title string
---@param body string
---@param options? { delay: number?, channel_id: astral.ChannelId?, message_id: astral.MessageId?, id: string?, group: string?, image: string?, reply: { title: string, placeholder: string?, send: string? }? } `reply` adds a text reply action; the answer arrives as a `notification.reply` event with `channel_id`, `message_id` and `text`, after the next launch when Discord was closed. A notification with the same `id` is replaced, those with the same `group` are stacked, and `image` is an https PNG, JPEG or GIF shown beside the text, added a moment later the first time (`id`, `group` and `image` API 0.26.0)
---@return boolean
function astral.ui.notify(title, body, options) end
---Takes away the plugin's own notifications, shown or still scheduled: the one with `id`, those in `group`, or all of them. Needs `ui.notifications`; API 0.26.0.
---@param options? { id: string?, group: string? }
---@return boolean
function astral.ui.dismiss_notifications(options) end
---Moves the playing video into a picture-in-picture window; `size` sets its aspect ratio. Needs `ui.navigate`.
---@param size? { width: number, height: number }
---@return boolean entered
function astral.ui.picture_in_picture(size) end
function astral.ui.haptic(strength) end
---Reads text aloud through VoiceOver or TalkBack when one is on, without moving focus. Needs no permission; API 0.1.29.
---@param text string
---@return boolean announced
function astral.ui.announce(text) end
---Hides the app's content from the app switcher: a blur on iOS while Discord is inactive, and on Android a blank
---recents preview that also blocks screenshots and recordings. Needs no permission, API 0.1.52.
---@param on boolean
---@return boolean applied
function astral.ui.privacy_screen(on) end
function astral.ui.announce(text) end
---Plays haptics in a rhythm: strings are strengths ("light", "medium", "heavy"…), numbers are pauses in milliseconds before the next one. Needs `ui.haptics` and API 0.1.21.
---@param steps (string|integer)[]
function astral.ui.haptic_pattern(steps) end
---Keeps the screen on while `on` is true, such as during a long read or a video. Needs `background` and API 0.1.21.
---@param on boolean
---@return boolean applied
function astral.ui.keep_awake(on) end
---Opens the system share sheet with `text`, such as a link. Needs `media.offer` and API 0.1.21.
---@param text string
---@return boolean opened
function astral.ui.share(text) end
---Downloads the https file at `url` as `name` and hands it to the system: the share sheet on iOS, Downloads on Android. Calls `callback(saved)`. Needs `media.offer`, plus `network`, or `net.discord` for Discord media; API 0.1.26.
---@param url string
---@param name string
---@param callback fun(saved: boolean)
---@return integer request
function astral.ui.share_file(url, name, callback) end
---The width in points of `text` in the system font at `size` (16 by default) and `weight` (100–900, 400 by default), or nil where the build cannot measure. API 0.1.21.
---@param text string
---@param size? number
---@param weight? integer
---@return number?
function astral.ui.text_width(text, size, weight) end
---The size an insert node will take, estimated before inserting it: text through `text_width` (one line per newline, `max_lines` and `line_height` respected, no wrapping), images 24 points unless sized, views from their children (`row` lays them side by side, `absolute` ones take no space) plus padding; `width`, `height` and `margin` apply as in `astral.ui.insert`. `fills_width` and `fills_height` report `fill` and `fill_height`, which take whatever the parent gives. API 0.2.0.
---@param node table an insert node, as `astral.ui.insert`'s build returns
---@return { width: number, height: number, fills_width: boolean, fills_height: boolean }
function astral.ui.measure(node) end
---@class astral.ComposerRun
---@field start integer 1-based byte offset into the composer text
---@field length integer bytes
---@field style "bold"|"italic"|"underline"|"strike"|"code"|"spoiler"|"marker"|"heading1"|"heading2"|"heading3"|"subtext"|"quote"|"image"
---@field image? string for `image`: a Discord CDN image drawn over the run, whose text stays as typed
---Styles the composer as the user types; `context` names the open channel and its server.
---@param formatter fun(text: string, context: { channel_id?: astral.ChannelId, guild_id?: astral.GuildId }): astral.ComposerRun[]
---@return astral.Registration
function astral.ui.composer(formatter) end
---Closes the sheets and pages Discord shows over its main screen.
---@return boolean dismissed
function astral.ui.dismiss() end
---What a function that adds something to Discord's screens returns, to take it back without stopping the plugin. API 0.26.0.
---@class astral.Registration
---@field remove fun(self: astral.Registration): boolean takes away what was added and draws what it changed again; false when it was already gone
---@param target astral.Target
---@param decorator fun(node: astral.Node): astral.Decoration
---@param on_press? fun(node: astral.Node, action: string)
---@return astral.Registration
function astral.ui.decorate(target, decorator, on_press) end
---@param target astral.Target
---@param relabeler fun(node: astral.Node): string?
---@return astral.Registration
function astral.ui.relabel(target, relabeler) end
---Turns one kind of Discord's view animation on or off while the plugin runs: `fade` (views fading in and out), `layout` (views sliding to new positions, such as a message arriving), `springs` (timed and spring animations on views; turned off they finish at once) or `transitions` (iOS: Discord's native screen slides, such as the channel drawer, which Discord skips as it does under the system's Reduce Motion).
---@param kind "fade"|"layout"|"springs"|"transitions"
---@param enabled boolean
function astral.ui.motion(kind, enabled) end
---@class astral.AnimatedValues
---@field opacity? number
---@field scale? number
---@field rotation? number degrees
---@field translate_x? number
---@field translate_y? number
---@field background? astral.ColorLike API 0.16.0
---@field border_color? astral.ColorLike API 0.16.0
---@field border_width? number API 0.16.0
---@field width? number API 0.16.0
---@field height? number API 0.16.0
---Springs a node's `opacity`, `scale`, `rotation` (degrees), `translate_x` or `translate_y` to the given values on Phoenix's own animation thread, from where the last call left them (opacity and scale start at 1, the rest at 0). Since API 0.16.0 it also takes `background`, `border_color`, `border_width`, `width` and `height`; colours and sizes need a `from` value the first time, and sizes lay the view out again on every frame. `spring` defaults to Discord's switch spring: mass 1, stiffness 300, damping 27. Returns false and the reason when Phoenix runs its own animation on that node or has sent no animated view yet. Needs `ui.patch`; API 0.6.0.
---@param node astral.Node|integer
---@param properties astral.AnimatedValues
---@param spring? {mass?: number, stiffness?: number, damping?: number}
---@param from? astral.AnimatedValues values to jump to before springing, such as `{ opacity = 0 }` for a fade-in; API 0.7.0
---@return boolean animated
---@return string? reason
function astral.ui.animate(node, properties, spring, from) end

---@class astral.SnapPoint
---@field x number
---@field y number

---@class astral.DragOptions
---@field points astral.SnapPoint[] 1 to 32 offsets from where Discord draws the node; it starts at the first
---@field momentum? number how far a flick carries, 0 to 1; default 0.2
---@field spring? {mass?: number, stiffness?: number, damping?: number}

---Lets a finger drag a node and springs it to the nearest of `points` on release, on Phoenix's own animation thread. The drag stays inside the box around the points. Pass nil to stop and spring it back. Returns false and the reason when Phoenix runs its own animation on that node or has sent no animated view yet. Needs `ui.patch`; experimental, API 0.16.0.
---@param node astral.Node|integer
---@param options? astral.DragOptions
---@return boolean dragging
---@return string? reason
function astral.ui.drag(node, options) end
---Animates each node matching `selector` in as Discord draws it: from `from` (default `{ opacity = 0, scale = 0.92 }`) to rest on Phoenix's animation thread, once per node, such as a fade or scale-fade for arriving messages. Needs `ui.patch`; API 0.7.0.
---@param selector string|astral.PatchSelector
---@param options? { from?: {opacity?: number, scale?: number, rotation?: number, translate_x?: number, translate_y?: number}, spring?: {mass?: number, stiffness?: number, damping?: number} }
---@return astral.Registration
function astral.ui.entrance(selector, options) end
function astral.ui.composer_button(key, options, on_press) end
---How many composer buttons the user moved into the dock above the composer.
---@return integer count
function astral.ui.composer_dock_size() end
---@class astral.ArrangedItem
---@field id string the owning plugin's id and the item's key or label, joined by a slash; `discord/<action>` for one of Discord's own rows
---@field label string
---@field icon string
---@field plugin string the owning plugin's name, or "Discord"
---@field dock? boolean for `composer`: shown in the dock above the composer
---@field place? "top" | "before_delete" | "discord" | "hidden" for `message_menu`: where the row sits; Discord's own rows take `discord` or `hidden`
---@field stock? boolean one of Discord's own message menu rows, seen once its menu has opened; API 0.10.0
---The user's order of composer buttons (`composer`) or message menu rows (`message_menu`), first to last. Internal plugins only.
---@param kind "composer" | "message_menu"
---@return astral.ArrangedItem[]
function astral.ui.arrangement(kind) end
---Saves the user's order and placement for `kind` and redraws. Internal plugins only.
---@param kind "composer" | "message_menu"
---@param items astral.ArrangedItem[]
function astral.ui.arrange(kind, items) end
---@class astral.TextRunStyle
---@field color? astral.Color|integer|string the run's text colour
---@field image? string an https image shown beside the run (typing names and mentions)
---@field round? boolean round the image; true by default
---@field hide_at? boolean drop the @ of a mention
---@field after? boolean put a mention's image after its text
---@field still? boolean stop the typing dots beside typing names from animating (API 0.1.34)
---@class astral.Condition
---@field setting? string one of the plugin's settings, by key
---@field default? boolean|number|string the setting's value while the user has not chosen one
---@field fact? astral.Fact something about the row instead of a setting
---@field is? boolean|number|string holds when the value is this
---@field is_not? boolean|number|string holds when the value is anything else
---@field contains? string holds when the text contains this
---@class astral.SettingValue
---@field setting string the key of a number setting, or of a choice whose values are numbers
---@field default? number the value while the user has not chosen one
---@field times? number multiplies the value, such as 0.01 for a percentage
---@class astral.TextRule: astral.TextRunStyle
---@field kind? astral.TextKind only this kind of text; every kind by default
---@field when? astral.Condition[] apply only while all of these hold, at most 16
---Styles runs of Discord's text: message author names, member-list headers, poll voters, typing names, mentions and whole message text. `node.kind` says which; return a style, a colour, or nil. A table instead of a function styles without running Lua (API 0.12.0).
---@param styler astral.TextRule|fun(node: astral.Node): astral.TextRunStyle|astral.Color|integer|string|nil
---@return astral.Registration
function astral.ui.style_text(styler) end
---@class astral.SheetStyle
---@field background? integer the sheet's background colour
---@field gradient? { angle: number, colors: integer[] } a gradient drawn over the background
---Styles every sheet astral presents (What's New, Sort & Filter, plugin sheets); called as each sheet opens. One styler per plugin (API 0.1.49).
---@param styler fun(): astral.SheetStyle|nil
---@return astral.Registration
function astral.ui.style_sheets(styler) end
---What an element near the match has to be; every field given has to fit.
---@class astral.NearSelector
---@field type? astral.PatchNodeType
---@field id? string accessibilityId prefix
---@field label? string the exact accessibility label
---@field text? string the exact text
---@field string? string the key of the Discord string that the text is, in the language Discord shows
---@field source? string image, player and Lottie nodes whose source URL starts with this text
---@class astral.PatchSelector
---@field id? string accessibilityId prefix, such as "message.content:"
---@field label? string patches only: matches nodes without an accessibilityId whose accessibility label is exactly this text
---@field text_suffix? string patches only: matches text nodes without an accessibilityId or label whose text ends with this text, such as Discord's "N blocked messages" rows
---@field string? string the key of the Discord string that `label` or `text_suffix` is, such as "QUESTS"; the selector then matches it in the language Discord shows, and US English keeps the text given; API 0.16.0
---@field source? string patches only: matches image, player and Lottie nodes without an accessibilityId or label whose source URL starts with this text; API 0.1.19
---@field within? string patches only: matches only nodes under a node with this accessibilityId, such as "xp.grid"; API 0.1.20
---@field type? astral.PatchNodeType
---@field path? string steps from each matching node: "^" (parent), ">" (first child) and "+" (next sibling), so "^^" patches the grandparent; patches take ">" and "+" from API 0.2.0
---@field nearest? astral.NearSelector the closest element that fits: below the match first, then below each element above it; `path` then starts there; API 0.20.0
---@field around? astral.NearSelector|astral.NearSelector[] the smallest element that holds the closest element for each entry, and the match itself unless they are all inside it; `path` then starts there; API 0.20.0
---@field after? astral.NearSelector the first element that fits among those after the match under the same parent; `path` then starts there; API 0.20.0

---@class astral.PatchTarget
---@field id string
---@field key string the part of id after the prefix, such as a message ID
---@field type string
---@field message_id? astral.MessageId
---@field author_id? astral.UserId
---@field channel_id? astral.ChannelId the open channel
---@field parent_id? string the accessibility id of an image selector's parent
---@field node? integer the node's id; a new node means Discord drew it again
---@field checked? boolean whether a checkbox or switch is on, as Discord drew it
---@field label? string the node's accessibility label
---@field text? string the text a `text_suffix` selector matched; API 0.1.20

---@class astral.NodePatch
---@field background? astral.Color|integer|string
---@field radius? number
---@field opacity? number
---@field padding? number|number[]
---@field margin? number|number[]
---@field border_color? astral.Color|integer|string
---@field border_width? number
---@field text_color? astral.Color|integer|string
---@field hidden? boolean
---@field reverse? boolean lays the node's children out in reverse order, so a row's buttons swap sides; API 0.1.40
---@field no_holes? boolean fills the cutouts Phoenix punches into the node, such as an avatar's gap for its status dot; API 0.2.0
---@field text_scale? number 0.5 to 3, scales every text inside the node
---@field size_scale? number 0.25 to 3, multiplies the fixed width and height of the node and the single-child views wrapping it; API 0.1.19
---@field gradient? { angle?: number, colors: (astral.Color|integer|string)[] } a background gradient of up to 8 colours
---@field see_through? boolean children painted with this node's own background turn transparent, so a new background shows through
---@field label? { text?: string, color?: astral.Color|integer|string, tint?: astral.Color|integer|string } sets the text and colour of the texts inside the node and tints its images; the patcher runs again when Discord flips `checked`
---@field props? table<string, any> up to 64 more properties by Phoenix's own names, such as `{ numberOfLines = 1 }`. A value is used only when Discord gives that property the same kind of value in the running build, and stays across redraws; the fields above win over the same property here. API 0.27.0

---@class astral.PatchRule: astral.NodePatch
---@field when? astral.Condition[] apply only while all of these hold, at most 16
---@field radius? number|astral.SettingValue
---@field opacity? number|astral.SettingValue
---@field text_scale? number|astral.SettingValue
---@field size_scale? number|astral.SettingValue
---Changes how matching nodes are drawn. A table instead of a function applies without running Lua, and follows the settings it names (API 0.12.0).
---@param selector string|astral.PatchSelector
---@param patcher astral.PatchRule|fun(node: astral.PatchTarget): astral.NodePatch?
---@return astral.Registration
function astral.ui.patch(selector, patcher) end
---Keeps every node the selector matches hidden across Phoenix redraws, without running Lua per node. Shares `astral.ui.patch`'s limit of 32 per plugin and ends when the plugin stops. Needs `ui.patch`; API 0.2.0.
---@param selector string|astral.PatchSelector
function astral.ui.hide(selector) end
---@class astral.ViewEventTarget
---@field id string
---@field key string the part of id after the prefix, such as a message ID
---@field type string
---@field node integer
---@field message_id? astral.MessageId
---@field channel_id? astral.ChannelId the open channel
---@field shortened? true a text in the payload was longer than 64 KiB and was cut; API 0.24.0

---Pauses a task until Discord shows an element, or until a function returns something, and returns it: the node of the element, or what the function returned. Returns nil when that takes longer than `within`, 5000 ms by default and 60000 at most. A selector is noticed as Discord draws it; one with `nearest`, `around`, `after` or `path` only finds elements drawn after the wait began. A function is asked 20 times a second. To press something as soon as it is there, wait for the press: `astral.ui.wait_for(|| -> astral.ui.press("nav.back"))`. An element can be on screen shortly before it reacts, and also when another screen covers it. At most 8 waits at once; a selector counts towards `astral.ui.patch`'s limit of 32 while it waits and needs `ui.patch`. Call it inside `astral.async`. API 0.37.0.
---@generic T
---@param wanted string|astral.PatchSelector|fun(): T?
---@param options? { within?: number }
---@return (astral.ViewNode|T)?
function astral.ui.wait_for(wanted, options) end
---Runs `listener` when Phoenix sends `event` for a node the selector matches, such as `press`, `longPress`, `layout`, `dismiss` or `pageSelect`. Returning true claims the event, so neither Discord nor a later plugin sees it. astral asks the phone for events Discord does not listen to and keeps them from Discord. `payload` holds what the event carries, or nil. Typed text is not available here. Counts towards `astral.ui.patch`'s limit of 32. Needs `ui.patch`; API 0.16.0.
---@param selector string|astral.PatchSelector
---@param event string
---@param listener fun(node: astral.ViewEventTarget, payload: any): boolean?
---@return integer listener for `astral.ui.off`
function astral.ui.on(selector, event, listener) end
---Ends an `astral.ui.on` listener; false when it had already ended. Needs `ui.patch`; API 0.16.0.
---@param listener integer
---@return boolean
function astral.ui.off(listener) end
---Stops hiding what `astral.ui.hide(selector)` hid; false when nothing matched.
---@param selector string|astral.PatchSelector
---@return boolean
function astral.ui.show(selector) end

---@class astral.InsertMotion
---@field opacity? number starting opacity, 0 to 1; rest is 1
---@field x? number starting horizontal offset in points; rest is 0
---@field y? number starting vertical offset in points; rest is 0
---@field scale? number starting scale, 0 to 4; rest is 1
---@field duration? number milliseconds, 50 to 10000; 300 by default
---@field delay? number milliseconds before it starts, up to 10000
---@field curve? "ease"|"spring" `spring` overshoots and settles; `ease` by default
---@field loop? boolean swings between the starting values and rest forever, one way per `duration`

---@class astral.Touch
---@field finger integer 1 for the first finger that is down, 2 for the next, and so on
---@field phase "down"|"move"|"up"
---@field x number points from the node's left edge; a finger can leave the node
---@field y number points from the node's top edge
---@field time number milliseconds since the first finger came down

---@class astral.ScrollPlace
---@field offset number how far the list is scrolled from its top or left edge, in points; negative while it is pulled past it
---@field viewport number how high the part on screen is, in points
---@field content number how high everything in it is, in points
---@field done boolean true once it came to rest; always false for an "hscroll"

---@class astral.NodeDrag
---@field offset number how far down the finger is from where it was held, in points; negative above it
---@field across number how far to the right of it the finger is, negative to the left; API 0.45.0
---@field x? number where the finger is across the screen, in points, once it moved; API 0.45.0
---@field y? number where the finger is down the screen, in points, once it moved; API 0.45.0
---@field done boolean the finger let go
---@class astral.InsertNode
---@field type? astral.InsertNodeType
---@field uri? string what a player plays: an https or content URL
---@field muted? boolean a player plays without sound
---@field fill_height? boolean take the full height of the parent
---@field cover? boolean an image fills its box, cropping instead of fitting
---@field animated? boolean an image plays its animation (GIF, APNG, animated WebP)
---@field fixed? boolean never shrink to make room for siblings
---@field text? string
---@field icon? string a Discord icon name, res:// URI, https URL or a png in the plugin folder
---@field color? astral.Color|integer|string text colour or the tint of an image, or "text" for the colour of Discord's own text near the target (API 0.1.45)
---@field background? astral.Color|integer|string|"surface" "surface" takes the background Discord painted near the target; API 0.1.51
---@field group? string nodes with the same group are wrapped in one view; API 0.1.50
---@field group_style? astral.InsertNode the style of the view wrapping a group; API 0.1.50
---@field group_frame? astral.InsertNode a view wrapping the group's view once more; API 0.1.51
---@field radius? number|"surface" "surface" takes the corner radius of the node whose background "surface" follows; API 0.1.51
---@field padding? number|number[]
---@field margin? number|number[]
---@field size? number font size
---@field width? number
---@field height? number
---@field row? boolean lay children out in a row
---@field justify? astral.Justify where children sit along the main axis
---@field align? astral.Align where children sit across it
---@field fill? boolean take the full width of the parent
---@field bold? boolean
---@field weight? integer font weight from 100 to 900; bold is 600
---@field action? string passed to on_press when the node is tapped
---@field long_action? string passed to on_press when the node is long-pressed (API 0.2.0)
---@field drag_action? string passed to on_press with an `astral.NodeDrag` when the node is held, each time the finger then moves, and once it lets go; the list around it stays still. `long_action` is then sent when the finger lets go without having moved; API 0.41.0
---@field label? string what VoiceOver and TalkBack read for the node; API 0.1.25
---@field value? number|string a slider's starting position, 0 to 1; API 0.1.22. The text an `input` of a region starts with; API 0.45.0
---@field steps? integer a slider's number of stops, 100 by default; API 0.1.22
---@field kind? astral.PhoenixKind|string a `native` node's Phoenix view type, such as "ring"; API 0.1.22
---@field props? astral.PhoenixProps a `native` node's Phoenix properties by name; API 0.1.22
---@field placeholder? string an `input` node's hint while empty; its `action` gets the text when submitted or when a node in the same build with the same `action` is tapped, and astral keeps what was typed across rebuilds; API 0.10.0
---@field touch? boolean a view of a region gets every finger on it, as in a sheet: `on_press(action, touches)` runs with the new `astral.Touch`es, and without them for a screen reader; API 0.45.0
---@field watch? boolean like `touch`, but the views inside keep their presses, holds and scrolling, as for a swipe across a list; API 0.45.0
---@field change_action? string passed to on_press with the text of an `input` each time it changes; regions only, API 0.45.0
---@field scroll_action? string passed to on_press with an `astral.ScrollPlace` as a `native` node of the kind "scroll" or "hscroll" moves; regions only, API 0.45.0
---@field key? string names a node of a region among its siblings, so that `update` keeps it, with its scrolling, its text and its motion, and `region:node(key)` finds it; API 0.45.0
---@field pulse? number fades the node in and out forever, one cycle every this many milliseconds (200 to 10000)
---@field pulse_delay? number milliseconds the pulse is offset by, to stagger several nodes
---@field animate? astral.InsertMotion starts the node at these values and moves it to rest each time astral builds it (API 0.2.0)
---@field position? astral.InsertPosition where the nodes go among the target's children
---@field children? astral.InsertNode[]
---@field runs? { text: string, color?: astral.Color|integer|string, bold?: boolean, italic?: boolean, underline?: boolean }[] styled runs of a text node; code-block inserts only
---@field font? "monospace" code-block inserts only
---@field line_height? number code-block inserts only
---@field max_lines? integer code-block inserts only
---@field grow? boolean take the room left in a row; code-block inserts only

---@param selector string|astral.PatchSelector|astral.PatchSelector[] a list is tried in order: the first one Discord draws pins the insert, API 0.5.0
---@param build fun(node: astral.PatchTarget): astral.InsertNode|astral.InsertNode[]|nil
---@param on_press? fun(node: astral.PatchTarget, action: string, value?: number) `value` is a slider's new position
---@return astral.Registration
function astral.ui.insert(selector, build, on_press) end
---Puts rows first in the list that holds them, in your order; the others keep Discord's. `keys` are what follows `prefix` in the accessibility ids of the rows, or of an element inside them, such as channel ids for "dm.row:". Discord draws every row of that list while it has an order. An empty list gives the rows back. Lists whose rows Discord finds by place, such as messages or the server list, keep Discord's order, but from API 0.45.0 their rows are all drawn too, so that `send_event` reaches every one. At most 8 per plugin. Needs `ui.patch`; API 0.41.0.
---@param prefix string accessibility id prefix, 3 to 95 characters
---@param keys string[] at most 1000
function astral.ui.order_rows(prefix, keys) end
---What follows `prefix` in the accessibility ids of the rows Discord has drawn in a list, in Discord's own order even when `order_rows` gave them another. Empty while no such list is on screen. Needs `ui.patch`; API 0.41.0.
---@param prefix string accessibility id prefix, 3 to 95 characters
---@return string[]
function astral.ui.row_keys(prefix) end
---@class astral.Region
---@field update fun(self: astral.Region, tree: astral.InsertNode|astral.InsertNode[]) redraws every copy of the region
---@field remove fun(self: astral.Region) takes the region away everywhere
---@field node fun(self: astral.Region, key: string): integer? the node with this `key` in the newest copy on screen, for `astral.ui.animate`; nil while none is shown; API 0.45.0

---@class astral.RegionOptions
---@field position? astral.InsertPosition where the region goes among the anchor's children
---@field on_press? fun(action: string, value?: any) called when a node with an `action` is pressed; `value` is an `input`'s text, an `astral.NodeDrag` or the list of touches

---Puts a whole region, up to 4096 nodes, under every node whose accessibility id starts with `anchor`. The tree is kept until `update`, which sends only what changed; Lua does not run per node. Needs `ui.insert`; at most 8 per plugin; API 0.5.0.
---@param anchor string accessibility id prefix, 3 to 95 characters
---@param tree astral.InsertNode|astral.InsertNode[]
---@param options? astral.RegionOptions
---@return astral.Region
function astral.ui.region(anchor, tree, options) end
---@class astral.ProfileTabOptions
---@field footer? fun(node: astral.PatchTarget): astral.InsertNode|astral.InsertNode[]|nil nodes pinned below the profile's scroll while the tab is shown, such as an `input`; API 0.10.0

---Adds a tab to user profiles after Discord's own. Tapping it shows the nodes `build` returns in place of the tab pages; `node.author_id` is the profile's user. Needs `ui.insert`; at most 2 per plugin; API 0.1.31.
---@param label string 1 to 32 characters
---@param build fun(node: astral.PatchTarget): astral.InsertNode|astral.InsertNode[]|nil
---@param on_press? fun(node: astral.PatchTarget, action: string, value?: number|string) `value` is a slider's position or an `input`'s submitted text
---@param options? astral.ProfileTabOptions
---@return astral.Registration
function astral.ui.profile_tab(label, build, on_press, options) end
---@class astral.MessageBackgroundStyle
---@field color astral.Color|integer|string
---@field radius? number
---@field bubble? boolean
---@field reply? astral.ReplyPlacement
---@field name? astral.NamePlacement where the author line sits on the first message of a group
---@field time? astral.TimePlacement where the time sits: in the author line, beside the text, or nowhere
---@field grouping? astral.BubbleGrouping how one author's consecutive bubbles meet: corners squared by the avatar, all round, or touching
---@field padding_x? number horizontal padding inside a bubble
---@field padding_y? number vertical padding inside a bubble
---@field blur? number backdrop blur radius behind the bubble, API 0.1.35
---@field corner_curve? "continuous" | "circular" corner shape, API 0.1.35
---@field media_corners? "unchanged" | "concentric" | "flush" | "reround" how bubble and media corners meet, API 0.1.35
---@field round_outer? boolean keep the corners away from the avatar round, API 0.1.35
---@field group_spacing? number gap between bubbles of one group, API 0.1.35
---@field group_gap? number gap after the last bubble of a group, API 0.1.35
---@field roomy? boolean extra vertical room around each bubble, API 0.1.35
---@field border_color? astral.Color|integer|string outline colour, API 0.1.35
---@field border_width? number outline width, API 0.1.35
---@param decorator fun(node: astral.Node): astral.MessageBackgroundStyle?
---@return astral.Registration
function astral.ui.message_background(decorator) end
---@class astral.CodeBlock : astral.PatchTarget
---@field index integer which code block of the message, from 0
---@field code string
---@class astral.MessageActionOptions
---@field icon? string
---@field danger? boolean draws the row in Discord's red destructive style, like Delete
---@field when? fun(node: astral.Node): boolean|string shows the action only for messages it returns true for; a string shows it under that label
---@field keep_menu? boolean presents a plugin sheet over the menu and returns to it when the sheet closes
---@field place? "top" | "before_delete" where the row goes: the top of the menu, or just above Delete Message when the menu has one, API 0.1.44
---@param label string
---@param callback fun(node: astral.Node)
---@param options? astral.MessageActionOptions
---@return astral.Registration
function astral.ui.message_action(label, callback, options) end
---@class astral.Menu : astral.Node
---@field kind "message" | "server" | "channel" | "user" | "menu" which long-press menu this is, API 0.9.0
---@field title string the menu's title, such as a server or folder name
---@field guild_id? astral.GuildId the server the menu is for: the long-pressed server, or the channel's server
---@field channel_id? astral.ChannelId set when the menu is a long-pressed channel's sheet
---@class astral.MenuActionOptions
---@field icon? string
---@field danger? boolean
---@field when? fun(menu: astral.Menu): boolean|string shows the action only in menus it returns true for; a string shows it under that label
---@field menus? ("message" | "media" | "server" | "channel" | "user" | "menu")[] the long-press menus the row joins; every menu but messages when left out, API 0.9.0. `media` joins a message's menu only when a photo, video, GIF or sticker was held, and `menu.media` lists its addresses; API 0.29.0
---@field keep_menu? boolean presents a plugin sheet over the menu and returns to it when the sheet closes
---@field place? "top" | "before_delete" where the row goes in message menus
---@field after? string the icon of the Discord row to follow in a channel's or DM's sheet, such as "res://ic_mana_pin" for Pin, in every language and whether or not that row is switched on; without such a row the action goes to its usual place; API 0.41.0
---Adds a row to Discord's long-press menus: a server's popover, a channel's sheet after Copy Channel ID, a profile's menu, any other titled popover, and with `menus` a message's menu, where `menu` also carries the message's fields. Needs `ui.message_actions`.
---@param label string
---@param callback fun(menu: astral.Menu)
---@param options? astral.MenuActionOptions
---@return astral.Registration
function astral.ui.menu_action(label, callback, options) end
---Discord's current app background gradient, or the active theme's, as ARGB colours.
---@return { angle: number, colors: integer[] }?
function astral.ui.app_background() end
---@class astral.Fold
---@field state "closed" | "half_opened" | "flat" how far the hinge is open
---@field angle number the hinge angle in degrees, 0 shut and 180 flat
---@class astral.Screen
---@field width number
---@field height number
---@field insets { top: number, left: number, bottom: number, right: number }
---@field regions { x: number, y: number, width: number, height: number }[]
---@field orientation? "portrait" | "landscape" the interface orientation, API 0.1.46
---@field orientation_locked? boolean true while the system rotation lock (or the app) holds the orientation, API 0.1.46
---@field fold? astral.Fold the hinge of a foldable, nil on other devices; iOS 27.1+, API 0.1.46
---@field appearance? "dark" | "light" the system appearance, API 0.1.53
---@field font_scale? number the system text size as a multiple of the default, API 0.1.53
---@field reduced_motion? boolean true while the phone asks for less motion, so let nothing slide, spin or pulse; `screen.change` fires when it changes, API 0.37.0
---The window's size, its safe-area insets and the regions the system draws over it, such as a camera cutout or a foldable's status area, in points. API 0.1.43.
---@return astral.Screen?
function astral.ui.screen() end

---@class astral.Theme
---@field scheme "dark" | "light" | "ash" | "onyx" the theme Discord draws with
---@field appearance "dark" | "light" the system appearance
---@field follows_system boolean true when Discord's theme follows the system appearance
---@field tokens table<string, integer> each mana token, such as `BACKGROUND_BASE_LOWEST`, as 0xAARRGGBB for `scheme`
---Discord's current colour scheme and the mana token colours it resolves to. `astral.Event.AppearanceChange` fires when the system appearance or Discord's theme changes. API 0.2.0. With the accessibility id of an element on screen, such as `astral.Seam.UserPanel`, the scheme is the one that element is drawn with: a gradient or a server's own theme may be dark while the setting is light. API 0.45.0.
---@param element? string
---@return astral.Theme
function astral.ui.theme(element) end

astral.files = {}
---Opens the system document picker. The callback gets `{ name, data }` for a file up to 1 MiB, or with `options.handle` (API 0.2.0) `{ name, size, handle }` for a file up to 1 GiB kept on disk until `release` or the plugin stops. Needs `files.read`.
---@param extensions string[]
---@param callback fun(file: { name: string, data?: string, size?: integer, handle?: string }?, reason: string?)
---@param options? { handle?: boolean }
---@return integer request
function astral.files.pick(extensions, callback, options) end
function astral.files.cancel(request) end
---Deletes a picked file kept with `options.handle`. Needs `files.read`; API 0.2.0.
---@param handle string
---@return boolean released
function astral.files.release(handle) end
---Reads part of a file Discord is uploading for a message. `name` is the `uploaded_filename` of its attachment, which Discord's answer to `/channels/<id>/attachments` calls `upload_filename`; a read asked for before the upload starts waits for it, up to a minute. The callback gets the bytes, fewer or none past the end of the file, or nil and a reason. Needs `files.read`; API 0.27.0.
---@param name string
---@param callback fun(data: string?, reason: string?)
---@param options? { offset?: integer, length?: integer } `length` is at most 1 MiB, the default
---@return boolean asked false with a reason where this build of Discord cannot read outgoing files
---@return string? reason
function astral.files.read_upload(name, callback, options) end
---Saves bytes to a file of this plugin's own, up to 16 MiB across all its files and 256 files; the plugin's page shows how much it uses. Needs `storage`; API 0.1.42.
---@param name string 1 to 128 letters, digits, `.`, `_` or `-`, not starting with `.`
---@param data string
---@return boolean saved
function astral.files.write(name, data) end
---Reads a file this plugin saved, or nil. Needs `storage`; API 0.1.42.
---@param name string
---@return string?
function astral.files.read(name) end
---Deletes a file this plugin saved. Needs `storage`; API 0.1.42.
---@param name string
---@return boolean removed
function astral.files.remove(name) end
---This plugin's files with their sizes in bytes. Needs `storage`; API 0.1.42.
---@return { name: string, size: integer }[]
function astral.files.list() end
---One of this plugin's files: its size in bytes and when it last changed, in Unix milliseconds, or nil. Needs `storage`; API 0.2.0.
---@param name string
---@return { name: string, size: integer, modified: integer }?
function astral.files.info(name) end
---Bytes this plugin's files use and the quota. Needs `storage`; API 0.1.42.
---@return { used: integer, quota: integer }
function astral.files.usage() end

---Goes through a list that may be missing: nothing happens when it is nil or not a list. Gives each value and its place,
---up to the first nil, like `ipairs`. For a list that is always there, `ipairs` says so. API 0.42.0.
---```lua
---for attachment in astral.each(message.attachments) do
---	show(attachment)
---end
---```
---@generic T
---@param list T[]?
---@return fun(): T, integer
function astral.each(list) end

astral.events = {}
---@class astral.GatewayEvent
---@field type astral.DispatchType|string the dispatch type, such as `astral.DispatchType.MessageCreate`
---@field seq? integer
---@field sender? string the id of the addon that sent the event with `astral.gateway.dispatch` or a local message, nil when it came from Discord. Compare it with `astral.id` to leave your own events alone (API 0.35.0)
---@field data any the event's payload. On accounts in many servers, `Ready` is shortened and `data.shortened` is true: each entry of `data.guilds` has no lists besides its channels (id, name, type, nsfw, parent_id), which are missing too on the largest accounts, and changes to `data.guilds` are ignored
---@class astral.GatewayFrame
---@field op integer the gateway opcode; identify's presence arrives as op 3
---@field data any the frame's payload
---@class astral.MessageEvent what `astral.Event.MessageCreate` and `astral.Event.MessageFilter` get
---@field message_id astral.MessageId
---@field channel_id astral.ChannelId
---@field author_id astral.UserId
---@field guild_id? astral.GuildId only of a new message in a server
---@field from_me boolean
---@field direct boolean
---@field open boolean whether its channel is on screen
---@field sender? string the id of the addon that sent it to this device, nil when it came from Discord (API 0.35.0)
---@field mentioned? boolean only of a new message
---@field everyone? boolean only of a new message
---@field role_mentioned? boolean only of a new message
---@field content? string only for `astral.Event.MessageFilter`
---@field referenced_author_id? astral.UserId only for `astral.Event.MessageFilter`
---@field edited? boolean only for `astral.Event.MessageFilter`
---Subscribes to an event. `astral.Event.Gateway` sees every Discord gateway dispatch, or only the types listed in `types`;
---return `false` to drop the event or a table to replace its data.
---`astral.Event.GatewaySend` (needs `gateway.send`, API 0.1.37) gets each frame Discord sends as an `astral.GatewayFrame`, or only the opcodes in `types` ("3");
---identify reaches it only as its presence (op 3), never with the token. Return `false` to drop the frame or a table to replace its data.
---`astral.Event.VoiceGatewaySend` (needs `gateway.send`, API 0.5.0) gets each frame Discord sends to a voice server, its own call's or a Go Live stream's, as an `astral.GatewayFrame`, or only the opcodes in `types` ("1", "12");
---identify (op 0) and resume (op 7) never reach it. Return `false` to drop the frame or a table to replace its data, such as the codecs of select protocol (op 1).
---`astral.Event.VoiceGatewayReceive` (needs `gateway.send`, API 0.5.0) gets each frame a voice server sends, such as the session description (op 4) naming the codecs in use. Return a table to replace its data; frames cannot be dropped.
---`astral.Event.VoiceState` (needs `discord.voice`, API 0.5.0) gets an `astral.VoiceState` whenever anyone joins, leaves or changes their state in voice; leaving sends only `user_id` and `me`.
---`astral.Event.VoiceSpeaking` (needs `discord.voice`, API 0.5.0) gets `{ user_id, speaking, me }` when someone in your call starts or stops speaking.
---`astral.Event.AudioPlayback` (needs `audio`, API 0.1.33) gets `{ state = "start"|"pause"|"stop"|"finish", id, url, title }` for Discord's voice message player.
---`astral.Event.SoundPlay` (needs `audio`, API 0.2.0) gets `{ sound }` before Discord plays one of its own sounds, such as `message1`; returning `false` silences it.
---`astral.Event.BackgroundRefresh` (needs `background`, API 0.2.0) fires when the system wakes Discord for background work: Discord's background sync job on Android, a BGAppRefreshTask in the sideloaded iOS app. astral refreshes the catalog and installs addon updates in the same slot, which lasts about 25 seconds.
---`astral.Event.ShareReceive` (needs `share.receive`, API 0.2.0) gets `{ text?, subject?, files }` when something is shared to Discord; each file has `name`, `type`, `size` and, up to 8 MB, `data_base64`. Returning `true` takes the share, so Discord skips its own share screen.
---`astral.Event.MessagePress` and `astral.Event.MessageDoublePress` (need `ui.navigate`, API 0.13.0) get `{ channel_id, message_id, guild_id? }` when a message itself is tapped or double-tapped. Returning `true` stops Discord from handling it, such as its double tap reaction. A double tap sends a press first.
---`astral.Event.ComposerChange` (needs `ui.composer`, API 0.2.0) gets `{ text, channel_id, guild_id? }` each time the chat input's text changes, so a plugin can show its own suggestions with `astral.ui.insert` and complete them with `astral.ui.insert_text(text, { replace = true })`.
---`astral.Event.AccountSwitch` (needs `events.lifecycle`, API 0.5.0) gets `{ user_id, previous_user_id }` when Discord signs in as a different account; `astral.storage.account` then reads the new account's values.
---`astral.Event.SheetChange` (needs `ui.navigate`, API 0.7.0) gets `{ state = "open"|"close", node, id }` when Discord opens or closes a sheet or modal; `id` is the first element ID inside it, such as `user-profile-sheet`. Call `astral.ui.dismiss()` from it to close what just opened.
---`astral.Event.ScreenChange` (needs `events.lifecycle`, API 0.1.43) fires when the device folds or unfolds, and on Android when the window resizes. It can fire more than once for one change.
---@param event astral.Event
---@param callback fun(event: any): any
---@class astral.EventTypes: { [integer]: astral.DispatchType|string }
---@field checked? boolean only for `astral.Event.Gateway`: leaves out events without what Discord always sends, so the callback needs no checks. `data` is a table then, and messages, reactions, typing, presences, users, servers and channels have their IDs as text, `author` and `user` with an `id`. The developer log names what was left out (API 0.42.0)
---@param types? (astral.DispatchType|string)[]|astral.EventTypes gateway event types to receive, such as `astral.DispatchType.MessageCreate`
---@return integer subscription
function astral.events.on(event, callback, types) end
---Receives Discord's gateway events with one function for each, called with the event's payload and then the whole event;
---only the listed events are asked for. A function returns `false` to drop its event or a table to replace its payload.
---A name that is not in `astral.DispatchType` is an error. Needs `events.gateway`, API 0.34.0.
---```lua
---astral.events.gateway({
---	READY = fn(data) start(data) end,
---	TYPING_START = fn(data) show(data) end,
---})
---```
---@param handlers table<astral.DispatchType, fun(data: any, event: astral.GatewayEvent): any>
---@param options? { checked: boolean? } `checked` is the same as for `astral.events.on` (API 0.42.0)
---@return integer subscription for `astral.events.off`
function astral.events.gateway(handlers, options) end

astral.gateway = {}
---@class astral.DispatchIssue
---@field reason astral.DispatchProblem
---@field field? string the field that is missing or has the wrong kind of value
---@field index? integer the event's place in the list given to `dispatch_many`
---Delivers an event to Discord as if the gateway sent it. Only this device sees it.
---The second result (API 0.20.0) says why Discord ignores it, as far as astral can tell: this Discord build has no such event, a field it needs is missing or wrong, or the event did not reach Discord. It is nil when astral sees nothing wrong, which is no promise that Discord used the event. The first problem of each kind also goes to the developer log.
---Addons that keep answering each other's events are stopped after a few rounds: the event is not sent, the reason is `astral.DispatchProblem.AnswerLoop`, and the log names them (API 0.35.0).
---@param type astral.DispatchType|string such as `astral.DispatchType.MessageCreate`
---@param data table
---@return boolean delivered
---@return astral.DispatchIssue? issue
function astral.gateway.dispatch(type, data) end
---Delivers up to 1000 events in one call, in order, as `dispatch` would one at a time. Needs `messages.local`, API 0.8.0.
---@param events { type: astral.DispatchType|string, data: table }[]
---@return boolean delivered
---@return astral.DispatchIssue? issue the first problem, with its `index` (API 0.20.0)
function astral.gateway.dispatch_many(events) end
---Sends Discord's last presence (op 3) again, so `astral.Event.GatewaySend` subscribers can change it. Needs `gateway.send`, API 0.1.37.
---After 20 presences from all plugins in a minute, only the newest is sent, once there is room.
---@return boolean sent false before Discord has sent a presence
function astral.gateway.resend_presence() end
---Sends a frame to Discord's gateway as Discord would, skipping `astral.Event.GatewaySend` subscribers.
---Heartbeat, identify and resume are refused. Needs `gateway.send`, API 0.1.52.
---All plugins together may send 60 frames a minute; more returns false.
---@param op integer the gateway opcode, such as 4 for a voice state update
---@param data any the frame's payload
---@return boolean sent false while Discord has no gateway connection
function astral.gateway.send(op, data) end

astral.image = {}
---@class astral.ImageItem
---@field type astral.ImageItemType
---@field x number
---@field y number
---@field w? number rect width
---@field h? number rect height
---@field r? number circle radius
---@field radius? number rect corner radius
---@field color? integer ARGB
---@field border? integer ARGB
---@field border_width? number
---@field text? string
---@field size? number
---@field weight? astral.FontWeight
---@field mono? boolean
---@field width? number text width; longer text is cut with an ellipsis
---@field align? astral.TextAlign
---@class astral.ImageSpec
---@field width number points, up to 2048
---@field height number points, up to 4096
---@field scale? number 1 to 3, defaults to 2
---@field background? integer ARGB
---@field items astral.ImageItem[]
---Draws shapes and text into a PNG on this device.
---@param spec astral.ImageSpec
---@return string? png
function astral.image.render(spec) end
---Width in points `text` takes in astral's image font, for laying out `astral.image.render` specs. API 0.1.32.
---@param text string
---@param size number 1 to 200
---@param weight? "regular"|"semibold"|"bold"
---@param mono? boolean
---@return number
function astral.image.measure(text, size, weight, mono) end
---@class astral.ConvertedImage
---@field data string PNG bytes
---@field width integer
---@field height integer
---Downloads an https image and converts SVG, TIFF, BMP or ICO to PNG off the Lua thread; needs `network`, or `net.discord` for Discord media (API 0.1.39).
---@param url string
---@param callback fun(png: astral.ConvertedImage?)
---@return integer request
function astral.image.convert(url, callback) end
---Decodes PNG, JPEG, GIF, WebP, TIFF, BMP or ICO bytes off the Lua thread into straight RGBA, 4 bytes per pixel, scaled so neither side exceeds `size` (API 0.1.48).
---@param bytes string
---@param size integer 1 to 256
---@param callback fun(pixels: astral.ConvertedImage?)
---@return integer request
function astral.image.pixels(bytes, size, callback) end

astral.background = {}
astral.web = {}
---Runs `script` at document start in web pages Discord opens on these hosts or their subdomains.
---@param options { hosts: string[], script: string }
function astral.web.inject(options) end
---Keeps Discord connected while it is in the background. Returns false where that isn't available.
---@param on boolean
---@return boolean
function astral.background.keep_alive(on) end
---Whether this install registered for Discord's push notifications; Android installs always report true. Needs `background`.
---@return boolean
function astral.background.push_registered() end
---Keeps the current background refresh slot open until `astral.background.release(token)` or the slot's deadline, for a plugin's own work during `background.refresh`. Returns nil outside a slot. Needs `background`.
---@return integer?
function astral.background.hold() end
---Gives back a hold from `astral.background.hold`, or ends a job from `astral.background.continue`; returns false for a token this plugin does not hold. Needs `background`.
---@param token integer
---@param success? boolean false when a job failed; true by default (API 0.17.0)
---@return boolean
function astral.background.release(token, success) end
---Keeps work the user just started running after they leave Discord, until `astral.background.release(token)`. Call it from a press. `job` gets how long it can run: `"continued"` has a system progress bar and runs as long as `astral.background.progress` moves (iOS 26 or newer, on installs whose signer kept astral's task names), `"short"` has about 30 seconds after leaving Discord, and `"none"` has no guarantee. `stopped` runs when the system or the user ends the job early. Needs `background` (API 0.17.0).
---@param title string 1 to 128 characters, shown beside the progress bar
---@param job fun(kind: astral.BackgroundWork, token: integer)
---@param stopped? fun(token: integer)
---@return integer token
function astral.background.continue(title, job, stopped) end
---Moves the progress bar of a job from `astral.background.continue`; iOS ends a continued job that stops reporting. Returns false once the job has ended. Needs `background` (API 0.17.0).
---@param token integer
---@param fraction number 0 to 1
---@param subtitle? string up to 256 characters
---@return boolean
function astral.background.progress(token, fraction, subtitle) end

astral.client = {}
---Discord's alternate icons that astral installed and the one in use (`current` is empty for Discord's own). Internal plugins only (`internal`).
---@return { supported: boolean, current: string, icons: string[] }
function astral.client.app_icons() end
---The name of a channel Discord has loaded. Internal plugins only (`internal`), API 0.46.0.
---@param channel_id astral.ChannelId
---@return string?
function astral.client.channel_name(channel_id) end
---What the user described in their own words and turned on. Internal plugins only (`internal`), API 0.46.0.
---@return { id: string, wish: string, kind: string, actions: string[], place?: string, person?: string, channel?: string, words?: string[], time?: string, find?: string, text?: string, label?: string }[]
function astral.client.local_addons() end
---Switches the home screen icon; an empty name restores Discord's. Internal plugins only (`internal`).
---@param name string
---@return boolean
function astral.client.set_app_icon(name) end
---Lets the user pick a photo and puts a Discord icon with it on the home screen: a pinned shortcut on Android, a web clip profile the user installs on iOS. Returns false when no photo picker opens. Internal plugins only (`internal`, API 0.28.0).
---@return boolean
function astral.client.add_home_icon() end
---Downloads a picture and offers to add the theme inside it. Built-in addons only; API 0.29.0.
---@param url string
---@return boolean
function astral.client.add_theme_picture(url) end
---Shows or hides astral's logo in the screen cutout. Internal plugins only (`internal`).
---@param visible boolean
---@return boolean
function astral.client.set_cutout(visible) end
---Whether Discord API requests are being recorded. Internal plugins only (`internal`).
---@return boolean
function astral.client.network_recording() end
---Starts or stops recording Discord API requests, credentials masked. Internal plugins only (`internal`).
---@param on boolean
function astral.client.set_network_recording(on) end
---The recorded requests, oldest first: `id`, `method`, `url`, `status`, `duration_ms`, `outcome`, `request_headers`, `request`, `response_headers`, `response`. Internal plugins only (`internal`).
---@return table[]
function astral.client.network_requests() end
---Drops every recorded request. Internal plugins only (`internal`).
function astral.client.clear_network() end
---Free storage in bytes (`free`), whether it is below the 256 MiB mark at which astral pauses its caches (`low`, `threshold`), and the last write that failed for lack of space (`failed_at`, `failed_file`). Internal plugins only (`internal`).
---@return { free: integer?, low: boolean, threshold: integer, failed_at: integer?, failed_file: string? }
function astral.client.storage() end

astral.phoenix = {}
---Sends `Module.method` to Phoenix's host bridge with JSON-like arguments and an optional body; returns false and a reason when it can't. With `answered`, Phoenix's reply arrives later as `answered(reply, error)`. Needs `phoenix.<Module>` in the manifest's permissions, plus the permission that covers what the method does and `network` with a listed host for web addresses; modules with sign-in, payment, stored or private data are withheld (internal plugins may call any), API 0.2.0.
---@param module string
---@param method string
---@param arguments? table|string|number|boolean
---@param body? string|fun(reply: any, error: string?)
---@param answered? fun(reply: any, error: string?)
---@return boolean sent
---@return string? reason
function astral.phoenix.call(module, method, arguments, body, answered) end
---Returns the resolved Phoenix host names containing `filter` with their numbers, limited to the modules this plugin may call. API 0.2.0.
---@param filter? string
---@return table<string, integer>
function astral.phoenix.methods(filter) end

astral.keys = {}
---Registers a hardware keyboard shortcut; `callback()` runs when it is pressed, and Discord's shortcut list (hold Command) shows `title`. `input` is one character or `up`, `down`, `left`, `right`, `escape`, `tab`, `return`, `space` or `delete`; `modifiers` lists `command`, `shift`, `option` and `control`. At most 32 per plugin; iOS only for now, elsewhere it raises. API 0.2.0.
---@param spec { input: string, modifiers?: ("command"|"shift"|"option"|"control")[], title: string }
---@param callback fun()
---@return integer id
function astral.keys.register(spec, callback) end
---Removes a shortcut `register` returned. API 0.2.0.
---@param id integer
function astral.keys.unregister(id) end

astral.diagnostics = {}
---Returns astral's sanitized environment: versions, platform, install mode, device, report count and every plugin's state.
---@return table
function astral.diagnostics.environment() end
---A zip of astral's sanitized logs, crash records and state files. Internal plugins only (`internal`); API 0.1.32.
---@return string? zip
function astral.diagnostics.archive() end
---Packs debug-card JSON into the compressed alt-text format astral's support tools read. Internal plugins only (`internal`); API 0.1.32.
---@param json string
---@return string
function astral.diagnostics.pack(json) end

astral.commands = {}
---@class astral.CommandOption
---@field name string
---@field description? string
---@field type? astral.OptionType
---@field required? boolean
---@field autocomplete? fun(typed: string|number|nil, context: { channel_id: astral.ChannelId, guild_id?: astral.GuildId }): (string|number|{ name: string, value: string|number })[] suggestions for a string, integer or number option, shown in Discord's own list as the user types (API 0.4.0)
---@field choices? (string|number|{ name: string, value: string|number })[] up to 25 fixed answers for a string, integer or number option; API 0.26.0
---@field min_value? number smallest integer or number; API 0.26.0
---@field max_value? number largest integer or number; API 0.26.0
---@field min_length? integer shortest text, 0 to 6000; API 0.26.0
---@field max_length? integer longest text, 0 to 6000; API 0.26.0
---@field channel_types? integer[] Discord's numbers for the channel kinds a channel option offers, such as `{ 0, 5 }` for text and announcement channels; API 0.26.0
---@class astral.Subcommand
---@field name string lower-case, up to 32 characters
---@field description? string
---@field options? astral.CommandOption[]
---@field execute? fun(args: table<string, any>, context: astral.CommandContext): string|table|nil
---@field subcommands? astral.Subcommand[] makes this a group; groups hold only subcommands
---@class astral.CommandContext
---@field channel_id astral.ChannelId
---@field guild_id? astral.GuildId
---@field subcommand? string the subcommand that was picked, such as "add" or "list all"; API 0.26.0
---@class astral.Command
---@field name string lower-case, up to 32 characters
---@field description string
---@field options? astral.CommandOption[]
---@field execute? fun(args: table<string, any>, context: astral.CommandContext): string|table|nil needed unless the command has subcommands
---@field subcommands? astral.Subcommand[] up to 25, instead of options and execute, such as `/note add` and `/note list`; API 0.26.0
---Adds a slash command to Discord's own command picker. Return text or a message to reply only to you,
---or `{ send = { content, file = { name, data, content_type, description } } }`, or `files` with up to 10 of them, to have Discord send it to the channel; give binary files as `data_base64` (API 0.1.32). A value outside an option's choices or limits is refused before `execute` runs. An attachment option gives the file Discord uploaded, as `{ id, filename, uploaded_filename }`. Return nil to answer later with `astral.messages.send_local`.
---@param command astral.Command
function astral.commands.register(command) end
---Removes a slash command this plugin registered. Needs `commands`.
---@param name string
function astral.commands.unregister(name) end
---Runs a slash command another running plugin registered and returns what its `execute` returned, or nil. Name a subcommand after its command, such as "note add" (API 0.26.0). Defaults to the open channel. Needs `commands`; API 0.1.42.
---@param name string
---@param args? table<string, any> option values by name
---@param context? { channel_id?: astral.ChannelId, guild_id?: astral.GuildId }
---@return string|table|nil
function astral.commands.execute(name, args, context) end
---Every slash command running plugins registered: `{ name, description, options, plugin }`. Needs `commands`; API 0.1.42.
---@return { name: string, description: string, options: table[], plugin: string }[]
function astral.commands.list() end

astral.ai = {}
---@class astral.AiAvailability
---@field available boolean
---@field reason "available"|"unsupported_system"|"device_not_eligible"|"intelligence_off"|"model_not_ready"|"unavailable"
---@field provider? string `"apple"` for Apple Foundation Models
---@class astral.AiOptions
---@field instructions? string system instructions for the session, up to 8 KiB
---@field max_tokens? integer response limit, 0 to 4096; 0 leaves it to the model
---@field schema? table JSON Schema (object, array, string with enum, integer, number, boolean) the answer must match; `text` is then JSON, up to 16 KiB
---@field tools? astral.AiTool[] up to 8 functions the model may call while it answers
---@class astral.AiTool
---@field name string letters, digits and _, up to 64 bytes
---@field description string what the tool does, up to 1 KiB
---@field parameters? table JSON Schema object for the arguments
---@field call fun(arguments: table): any returns text or a table, sent back to the model as JSON, up to 16 KiB
---@class astral.AiResult
---@field text? string the model's answer
---@field error? string why generation failed
---Reports whether the on-device language model can run. Needs `ai`; API 0.2.0.
---@return astral.AiAvailability
function astral.ai.available() end
---Runs `prompt` through the on-device language model and calls `callback` once with the answer. Nothing leaves the device. Raises when the model is unavailable. Needs `ai`; API 0.2.0.
---@param prompt string up to 32 KiB
---@param options astral.AiOptions?
---@param callback fun(result: astral.AiResult)
---@return integer request
function astral.ai.generate(prompt, options, callback) end
astral.vision = {}
---@class astral.RecognizedLine
---@field text string
---@field confidence number 0 to 1
---@field x number left edge, 0 to 1 of the image width
---@field y number top edge, 0 to 1 of the image height
---@field width number
---@field height number
---@class astral.VisionResult
---@field text? string every line, joined with newlines
---@field lines? astral.RecognizedLine[]
---@field error? string
---@class astral.VisionOptions
---@field level? "accurate"|"fast" defaults to `"accurate"`; `"fast"` skips language correction
---Recognises the text in an image on the device and calls `callback` once; after 20 seconds without an answer it reports an error. Needs `ai`; API 0.2.0.
---@param image string PNG, JPEG or HEIC bytes, up to 4 MiB
---@param options astral.VisionOptions?
---@param callback fun(result: astral.VisionResult)
---@return integer request
function astral.vision.text(image, options, callback) end
astral.speech = {}
---@class astral.SpeechAvailability
---@field available boolean
---@field reason "available"|"not_determined"|"denied"|"no_usage_description"|"no_on_device_model"|"unsupported_language"|"unsupported_system"
---@field formats? string[]
---Reports whether on-device speech recognition can run for `language` (the device language when nil). `not_determined` means the first transcription asks the user. Needs `ai`; API 0.2.0.
---@param language string?
---@return astral.SpeechAvailability
function astral.speech.available(language) end
---@class astral.SpeechOptions
---@field format? "m4a"|"wav"|"caf"|"mp3"|"aiff"|"aac" defaults to `"m4a"`
---@field language? string a BCP 47 tag; the device language when nil
---Transcribes audio on the device, never on a server, and calls `callback` once with `{ text }` or `{ error }`. Needs `ai`; API 0.2.0.
---@param audio string audio bytes, up to 4 MiB
---@param options astral.SpeechOptions?
---@param callback fun(result: astral.AiResult)
---@return integer request
function astral.speech.transcribe(audio, options, callback) end
astral.camera = {}
---@class astral.CaptureOptions
---@field facing? "back"|"front" the camera to start with, "back" when nil
---@field max_size? integer the longest side in pixels, 64 to 4096, 2048 when nil
---@class astral.Photo
---@field data string a JPEG of at most 4 MiB
---@field format "jpg"
---@field width integer
---@field height integer
---Opens the system camera. The callback gets the photo, or nil and a reason: "cancelled", "busy" during a call or another capture, "denied" when Discord may not use the camera, or "unavailable". Needs `camera`; API 0.15.0.
---@param options astral.CaptureOptions
---@param callback fun(photo: astral.Photo?, reason: string?)
---@return integer request
function astral.camera.capture(options, callback) end
astral.microphone = {}
---@class astral.RecordOptions
---@field seconds? integer the longest recording, 1 to 120, 30 when nil
---@class astral.Recording
---@field data string the audio, at most 4 MiB
---@field format "m4a"|"webm" always "m4a" on real phones; "webm" in the studio in browsers that cannot record m4a
---@field duration_ms integer
---Records the microphone behind a system sheet that shows the time and a stop button. The callback gets the recording, or nil and a reason: "cancelled", "busy" during a call or another capture, "denied" when Discord may not use the microphone, or "unavailable". Needs `microphone`; API 0.15.0.
---@param options astral.RecordOptions
---@param callback fun(recording: astral.Recording?, reason: string?)
---@return integer request
function astral.microphone.record(options, callback) end
---Ends a recording early and keeps what was recorded; false when it had already ended.
---@param request integer
---@return boolean
function astral.microphone.stop(request) end
astral.motion = {}
---@class astral.Axes
---@field x number to the right of the screen
---@field y number towards the top of the screen
---@field z number out of the screen
---@class astral.MotionSample
---@field at number when it was read, in ms; compare readings with each other, not with the clock
---@field gravity astral.Axes in g; `{ x = 0, y = 0, z = -1 }` lying flat, face up
---@field acceleration astral.Axes in g, without gravity
---@field rotation astral.Axes in radians per second
---@field pitch number in radians, how far the top edge is raised: 0 flat, π/2 upright
---@field roll number in radians, how far the phone leans to its right
---@class astral.MotionOptions
---@field rate? integer 1 to 60 readings per second, 30 when nil
---Calls `callback` with the phone's movement until `astral.motion.stop`. The sensors are off while Discord is in the background, and readings that arrive while the last one is being handled are dropped. At most 4 per plugin; phones without the sensors never call back. Needs `sensors.motion`; API 0.15.0.
---@param callback fun(sample: astral.MotionSample)
---@param options astral.MotionOptions?
---@return integer token
function astral.motion.start(callback, options) end
---Stops one of this plugin's motion callbacks; false when it was not running.
---@param token integer
---@return boolean
function astral.motion.stop(token) end
astral.intents = {}
---@class astral.IntentCall
---@field id string the intent's id
---@class astral.Intent
---@field id string 1 to 48 letters, digits, `-` or `_`, unique within the plugin
---@field title string up to 64 characters
---@field subtitle? string up to 64 characters
---@field icon? string an SF Symbol name on iOS, such as `"bolt"`; Android shows the app icon
---@field run fun(call: astral.IntentCall) runs when the user picks the action, also after a cold launch
---Adds an action to the app icon's menu and, on iOS, offers it to Siri, Spotlight and Shortcuts. Registering an existing id replaces it. At most 4 per plugin. Needs `intents`; API 0.2.0.
---@param intent astral.Intent
---@return string link a `discord://` link that runs the action
function astral.intents.register(intent) end
---Removes one of this plugin's actions; false when it had none with that id.
---@param id string
---@return boolean
function astral.intents.unregister(id) end
astral.secrets = {}
---Reads a value this plugin stored with `astral.secrets.set`, or nil. Needs `secrets`; API 0.1.29.
---@param key string 1 to 64 letters, digits, `_`, `-` or `.`
---@return string?
function astral.secrets.get(key) end
---Stores up to 8 KiB in the Keychain (iOS) or an Android Keystore-sealed store, kept apart from plugin storage, backups and the debug card. Values of 4 bytes or more read or stored this session show as `[secret]` in logs and reports. Needs `secrets`; API 0.1.29.
---@param key string
---@param value string
---@return boolean stored
function astral.secrets.set(key, value) end
---Removes a stored value. Needs `secrets`; API 0.1.29.
---@param key string
---@return boolean removed
function astral.secrets.delete(key) end

---@class astral.images
astral.images = {}
---Downloads images into astral's on-disk cache in the background, so plugin sheets show them without waiting on the network. Takes one https URL or up to 64; needs `network`, or `net.discord` for Discord media; API 0.1.30.
---@param urls string|string[]
function astral.images.prefetch(urls) end
---Prefetches images and keeps them through cache eviction until `unpin`, or until the plugin is uninstalled. At most 512 per plugin; same permissions as `prefetch`; API 0.1.30.
---@param urls string|string[]
function astral.images.pin(urls) end
---Releases images pinned with `astral.images.pin`; they stay cached until evicted. API 0.1.30.
---@param urls string|string[]
function astral.images.unpin(urls) end
---Whether an image is in astral's on-disk cache. API 0.1.30.
---@param url string
---@return boolean
function astral.images.cached(url) end
---Makes PNG bytes of up to 4 MiB, such as Pluto `canvas`'s `topng()`, into a `res://` image URI that inserts, sheets and toasts show; the same bytes give the same URI. Needs no permission; API 0.5.0.
---@param png string
---@return string uri
function astral.images.from_png(png) end
astral.json = {}
---Stands for `null`, which Discord needs to clear some fields, since a field set to `nil` is left out. It equals only itself, prints as `null` and counts as true in a condition; `decode` still gives `nil` for `null`; API 0.35.0.
---@type userdata
astral.json.null = nil
---@param text string
---@return any value nil when the text is not JSON
function astral.json.decode(text) end
---Encodes a value as JSON with sorted keys; `indent` spaces pretty-print it.
---@param value any
---@param options? { indent: integer? }
---@return string
function astral.json.encode(value, options) end
---Marks a table as a JSON array, so it encodes as [] even when empty.
---@param table? table
---@return table
function astral.json.array(table) end

astral.toml = {}
---@param text string
---@return table? value nil when the text is not TOML
function astral.toml.decode(text) end
---Encodes a table as pretty TOML; nil values and mixed arrays cannot be encoded.
---@param value table
---@return string
function astral.toml.encode(value) end
function astral.events.off(subscription) end
---@class astral.TappedCall
---@field module string the native module, such as `"Browser"`, or the event, such as `"@thermalState"`
---@field method? string the method, such as `"open"`; nil for an event
---@field arguments any the decoded arguments, with logins replaced by `•••`
---@field shortened? true a text in `arguments` was longer than 64 KiB and was cut; API 0.24.0
---Calls `callback` with each call Phoenix's guest makes into a native module, such as haptics, links or the keyboard, including local state changes that never reach the gateway. Calls arrive after the fact and cannot be changed. Modules that carry sign-in, network, stored, payment or private data, such as `Networking` or `Storage`, are refused. At most 8 taps per plugin. Needs `events.gateway`; API 0.2.0.
---A module that starts with `@` taps an event the phone sends to Phoenix instead, such as `@keyboardSettled`, `@thermalState`, `@upload` or `@playFinished`; API 0.16.0. Events that can carry sign-in, payment or private data are refused.
---@param module string a native module name as Phoenix registers it, or an event name with its `@`
---@param callback fun(call: astral.TappedCall)
---@return integer tap
function astral.events.tap(module, callback) end
---Removes a tap; false when it was not this plugin's.
---@param tap integer
---@return boolean
function astral.events.untap(tap) end

astral.media = {}
---@class astral.MediaSave
---@field url string the media Discord downloaded for the save
---@field kind astral.MediaKind
---@field channel_id? astral.ChannelId the cached message that holds the media
---@field message_id? astral.MessageId
---@class astral.MediaSaveOptions
---@field album? string files the saved item into this Photos album on iOS, or Pictures/<album> on Android (API 0.1.38)
---Runs when Discord saves media to Photos. Call `reply(url)` with an https URL to save that file instead, or `reply(nil)` to keep Discord's; `reply(url, {album = name})` also files the saved item into an album. Needs `media.save`.
---@param callback fun(save: astral.MediaSave, reply: fun(url: string?, options: astral.MediaSaveOptions?))
---@return astral.Registration
function astral.media.on_save(callback) end
---@class astral.PickedMedia
---@field size? integer bytes, when the photo library knows them
---@field duration number seconds, 0 for photos
---@field type astral.PickedMediaType
---@field url? string for a video, an https URL that plays it, or nil until astral has found its file (it refreshes the screen once found)
---Describes a media picker item from its picked:// image URI.
---@param uri string
---@return astral.PickedMedia?
function astral.media.picked(uri) end
---Plays the voice messages and other downloaded audio clips Discord plays at `rate`, including one already playing; Discord's own sounds keep their speed. Needs `audio` and API 0.1.18.
---@param rate number from 0.5 to 3
---@return boolean applied false where the build cannot change audio speed
function astral.media.set_audio_rate(rate) end
---Opens the system editor to crop and mark up the https image at `url`, saves the result to the photo library and calls `callback(saved)`. Needs `media.save` and API 0.1.22.
---@param url string
---@param callback fun(saved: boolean)
---@return integer request
function astral.media.edit(url, callback) end
---Answers Discord's next photo picker, opened within 20 seconds, with this image instead of showing the picker.
---@param bytes string the image file's bytes, up to 1 MiB
---@param name string a png, gif, webp or jpg file name
---@return boolean offered
function astral.media.offer_pick(bytes, name) end

astral.messages = {}
---Searches the messages Discord has cached on this device, newest first: every word must appear, and the last may be the start of one. Up to 100 results; 25 by default. The newest messages are read first, so while astral still reads older ones the second value is true and a later search can find more (API 0.35).
---@param query string
---@param options? { channel_id: astral.ChannelId?, limit: integer? }
---@return { channel_id: astral.ChannelId, message_id: astral.MessageId, author_id: astral.UserId, content: string }[] messages
---@return boolean catching_up
function astral.messages.search(query, options) end
---@class astral.OutgoingMessage
---@field channel_id astral.ChannelId
---@field nonce? string the id of the row Discord shows while the message sends
---@field content string the text before any change
---@field operation "create"|"edit"|"thread" what is sent: a new message, an edit, or the first message of a forum post (API 0.22.0)
---@field message_id? astral.MessageId the message an edit changes (API 0.22.0)
---@field preview boolean true while `astral.messages.preview` asks and nothing is sent, so skip anything but the change itself (API 0.22.0)
---Sends a held message, optionally changed.
---@field release fun(self: astral.OutgoingMessage, message?: table)
---Keeps a held message unsent and removes its row.
---@field cancel fun(self: astral.OutgoingMessage)
---@class astral.ReceivedMessage
---@field channel_id astral.ChannelId
---@field edited boolean true for an update, which may hold only the changed fields
---@field history boolean true when Discord loads messages rather than receives them
---@field place "chat"|"pins"|"search" where Discord shows the message; hiding a search result leaves its page and count as they are (API 0.22.0)
---@class astral.MessageHooks
---@field send? fun(message: table, context: astral.OutgoingMessage): table|string|false|nil nil sends it as it is, the message sends it changed, false keeps it unsent, astral.net.HOLD waits for `context:release()` or `context:cancel()`. It may use `astral.await` and `astral.sleep`: the message waits until it returns (API 0.37.0)
---@field receive? fun(message: table, context: astral.ReceivedMessage): table|false|nil nil shows it as it is, the message shows it changed, false hides it
---@field required? boolean keeps a message unsent when `send` fails, until the user sends it anyway or turns the plugin off
---Sees every message as a table: `send` before it goes out, with its text, `attachments`, `message_reference` and `sticker_ids`, and `receive` as it arrives, changes or loads from history. Plugins run in the order they are listed, each with the changes of the ones before. Fields you do not touch stay as they were. Plugins with `min_api_version` 0.22.0 or later also get edits and the first message of forum posts and threads in `send`; `false` leaves an edited message as it was. From API 0.22.0 on, `receive` sees pinned messages and search results too. `send` needs `net.discord`, and `messages.local` to remove an unsent row; `receive` needs `net.discord` and `events.gateway`. API 0.18.0.
---@param hooks astral.MessageHooks
function astral.messages.hook(hooks) end
---@class astral.MessageLayer
---Draws one message, a list of them, or every message astral knows again, after what your function looks up or a setting has changed. A message that comes out the same is left alone.
---@field redraw fun(self: astral.MessageLayer, messages?: astral.MessageId|astral.MessageId[])
---Takes the layer off every message.
---@field remove fun(self: astral.MessageLayer)
---Shows messages differently without losing what they were: astral keeps each message as Discord has it and lays your version on top. `draw(message, context)` gets a copy to change, and returns it or nil to leave it alone; `context.channel_id` is its channel. It runs for new, changed and loaded messages and for every `redraw`, always from the original, so an edit in Discord changes what is beneath and your layer is drawn over it again. Layers come after every `astral.messages.hook`, in the order plugins are listed, each over the ones before. Turning the plugin off takes its layer away. From API 0.22.0 on it also runs for pinned messages and search results, and a new layer starts with the messages in the open chat. astral keeps the messages that layers changed, up to about 6 MB of them, before any others. Needs `net.discord`, `events.gateway` and `messages.local`. API 0.20.0.
---@param draw fun(message: table, context: { channel_id: astral.ChannelId }): table?
---@return astral.MessageLayer
function astral.messages.layer(draw) end
---The text other plugins would turn `content` into before it is sent in a channel, the open one by default, or nil when one of them would keep it unsent. Runs every `astral.messages.transform` with the operation `preview`, then every send function of plugins with `min_api_version` 0.22.0 or later with `context.preview`. A function that is asked for a preview cannot ask for one itself. API 0.22.0.
---@param content string
---@param channel_id? astral.ChannelId
---@return string?
function astral.messages.preview(content, channel_id) end
---@class astral.TransformOptions
---@field required? boolean keeps a message unsent when the callback fails, until the user sends it anyway or turns the plugin off (API 0.18.0)
---Changes the text of messages before they are sent or edited: `callback(content, { channel_id, operation })` returns the new text or nil. `operation` is `create`, `edit`, `thread` for the first message of a forum post, `send` for the send button on Android, or `preview` when nothing is sent (`thread` and `preview` from API 0.22.0). Needs `discord.messages.send`.
---@param callback fun(content: string, context: { channel_id: astral.ChannelId, operation: string }): string?
---@param options? astral.TransformOptions
---@return astral.Registration
function astral.messages.transform(callback, options) end
---@param channel astral.ChannelId
---@param message astral.MessageId
---@param text string?
---@param options? { note?: string }
function astral.messages.set_text(channel, message, text, options) end
---@param message astral.MessageId
---@return string?
function astral.messages.get_text(message) end
---Shows a message only you see in a channel, from astral, with Discord's "Only you can see this" footer. Its `components` may hold buttons, menus and the other parts of Discord's own bot messages; `astral.messages.on_control` hears when someone uses one (API 0.38.0).
---@param channel_id astral.ChannelId
---@param message string|table text, or message fields such as content and embeds
---@return string? message_id
function astral.messages.send_local(channel_id, message) end
---Changes a message on this device only, such as one from `send_local`: Discord shows the new fields until it reloads the message. Needs `messages.local`; API 0.1.42.
---@param channel_id astral.ChannelId
---@param message_id astral.MessageId
---@param message string|table text, or message fields such as content and embeds
---@return boolean dispatched
function astral.messages.edit_local(channel_id, message_id, message) end
---Removes a message from this device's view only; Discord shows it again when it reloads the channel. Needs `messages.local`; API 0.1.42.
---@param channel_id astral.ChannelId
---@param message_id astral.MessageId
---@return boolean dispatched
function astral.messages.delete_local(channel_id, message_id) end
---@class astral.ControlUse
---@field id string the `custom_id` you gave the control or the form
---@field name string the part of `id` before its first colon
---@field argument? string the part of `id` after its first colon
---@field kind "button"|"menu"|"form"
---@field channel_id astral.ChannelId
---@field guild_id? astral.GuildId
---@field message_id? astral.MessageId the message that holds the control
---@field values? string[] what was picked in a menu: the values of its options, or the ids of users, roles or channels
---@field fields? table<string, any> what was entered in a form, by the `custom_id` of each field
---@class astral.ControlForm
---@field id string names the form as a `custom_id` names a control: sending it calls the `on_control` function of that name
---@field title string
---@field components table[] Discord's form parts, such as `{ type = 18, label = "Name", component = { type = 4, style = 1, custom_id = "name" } }`
---@class astral.ControlAnswer
---@field edit? string|table changes the message that holds the control, on this device only
---@field form? astral.ControlForm opens a form
---Runs `callback` when someone uses a control this plugin put into a message with `astral.messages.send_local` or a command's reply, or sends a form it opened. A control belongs to `name` when its `custom_id` is that name, alone or followed by a colon and more, such as `vote:yes`. Return text or a message to answer with one only you see, `{ edit = message }` to change the message, `{ form = form }` to open a form, or nothing. Discord draws all of it and says that the interaction failed when no function answers. The messages go away when Discord loads the channel again. Needs `messages.local`; API 0.38.0.
---@param name string
---@param callback fun(used: astral.ControlUse): string|table|astral.ControlAnswer|nil
---@return astral.Registration
function astral.messages.on_control(name, callback) end

---Does something with a message on screen the way Discord itself does it: opens its reply bar, starts an edit of your own message, or opens the reaction picker, the author's profile or the message menu. Answers false and why when it wasn't asked: "missing" when the message isn't on screen, "not_offered" when Discord doesn't offer that for it, such as an edit of someone else's, "not_listened" or "unsupported". Needs `ui.press`; API 0.41.0.
---@param message_id astral.MessageId
---@param action astral.MessageAct
---@return boolean sent
---@return string? problem
function astral.messages.act(message_id, action) end

astral.discord = {}
---@param id astral.GuildId
---@return astral.Guild?
function astral.discord.guild(id) end
---@param guild astral.GuildId
---@param user astral.UserId
---@return astral.Member?
function astral.discord.member(guild, user) end
---@param channel astral.ChannelId
---@return astral.GuildId?
function astral.discord.channel_guild(channel) end
---@param guild astral.GuildId
---@param user astral.UserId
---@param channel? astral.ChannelId
---@return integer?
function astral.discord.permissions(guild, user, channel) end
---@class astral.DiscordApiRequest
---@field path string an API path such as "/channels/1/messages/2"; the version prefix is added
---@field method? "GET"|"POST"|"PATCH"|"PUT"|"DELETE" defaults to GET
---@field body? string|table a table is sent as JSON
---Calls Discord's API as the signed-in account, with Discord's own headers. The answer is an `astral.Response`, so `response.json` holds a JSON body as Lua values (at any size since API 0.25.0). Needs `discord.api`.
---@param options astral.DiscordApiRequest
---@param callback fun(response: { ok: boolean, status: integer, body: string, error?: string })
---@return integer request
function astral.discord.request(options, callback) end
---Authorizes an OAuth2 app as the signed-in account without a browser, as Discord's own authorize screen does, and passes the code the app's server exchanges for a token. astral first asks the user, naming the app and its access; a no gives the error `declined` (API 0.21.0). Needs `discord.api`; API 0.1.42.
---@param client_id string the app's id
---@param scopes string[] such as { "identify" }
---@param callback fun(code: string?, location: string?, error: string?)
---@param options? { redirect_uri?: string, state?: string, prompt?: string }
---@return integer request
function astral.discord.authorize(client_id, scopes, callback, options) end

---@alias astral.SyncedSettingsGroup "preferences"|"frecency"

---Reads the settings Discord syncs between devices, as a table with Discord's own names. `preferences` holds `appearance`, `text_and_images`, `notifications`, `status`, `localization`, `guild_folders`, `favorites`, `voice_and_video` and more; `frecency` holds `favorite_gifs`, `favorite_stickers`, `favorite_emojis`, `favorite_soundboard_sounds` and how often each emoji, sticker and command is used. IDs are text, and a setting Discord leaves at its default is absent. Problems: `failed`. Needs `discord.api`; API 0.26.0.
---@param group astral.SyncedSettingsGroup
---@param callback fun(settings: table<string, any>?, problem: string?)
function astral.discord.synced_settings(group, callback) end

---Changes the settings Discord syncs between devices. `change` gets a fresh copy, edits it in place, and may return false to leave everything as it is. Only the groups it changed are sent, and settings Discord added that astral doesn't know stay. When another device changed them in between, nothing is saved and the problem is `changed`; other problems are `failed`. Saves from one addon wait for each other. Needs `discord.api`; API 0.26.0.
---@param group astral.SyncedSettingsGroup
---@param change fun(settings: table<string, any>): boolean?
---@param callback? fun(settings: table<string, any>?, problem: string?)
function astral.discord.change_synced_settings(group, change, callback) end

---Makes one of Discord's own user settings read as `value` on this device, by rewriting the settings protobuf at `path` (field numbers, wrapper field included). Overrides from every plugin apply together and end when the plugin stops. Needs `discord.settings`.
---@param path integer[] such as `{ 6, 11, 1 }` for text and images → GIF autoplay
---@param value boolean|integer
---@return boolean changed
function astral.discord.override_setting(path, value) end

---Removes this plugin's override at `path`, so Discord's own value shows again. Needs `discord.settings`.
---@param path integer[]
---@return boolean changed
function astral.discord.clear_setting(path) end
---The signed-in account's user ID.
---@return astral.UserId?
function astral.discord.me() end
---A user's avatar URL: the server avatar when `guild` (with `member`, or `discord.members` to look it up) has one, else the account avatar, else Discord's default.
---@param user { id: astral.UserId, avatar: string?, discriminator: string? }
---@param options { size: integer?, guild: astral.GuildId?, member: { avatar: string? }?, animated: boolean?, format: string? }?
---@return string?
function astral.discord.avatar_url(user, options) end
---@alias astral.PictureKind "avatar"|"banner"|"server_icon"|"role_icon"|"emoji"|"sticker"|"decoration"|"server_tag"
---The address of one of Discord's pictures, or nil when `target` has none. `target` is what Discord sends: a user for `avatar` and `banner`, a server, a role, an emoji (`{ id, animated }` or its id), a sticker (`{ id, format_type }`), an avatar decoration (`{ asset }`) or a server tag (`{ identity_guild_id, badge }`). With `guild` and `member`, `avatar` and `banner` prefer the ones for that server. Pictures that move give a GIF only with `animated`; a Lottie sticker gives its JSON. API 0.30.0.
---@param kind astral.PictureKind
---@param target table|string
---@param options? { size: integer?, format: string?, animated: boolean?, guild: astral.GuildId?, member: table? }
---@return string?
function astral.discord.image_url(kind, target, options) end
---Whether a message mentions you, by name or through one of your roles, and with `everyone` also through @everyone or
---@here. Takes a message from the gateway or Discord's API, and what `astral.Event.MessageCreate` gets. Messages from the API
---name no server, so pass its ID as `guild_id`. API 0.34.0.
---@param message table
---@param options? { everyone: boolean?, guild_id: astral.GuildId? }
---@return boolean
function astral.discord.mentions_me(message, options) end
---A message's text as a person reads it: names instead of mention codes, `:name:` for custom emoji and dates written out.
---`user`, `role` and `channel` stand in for names Discord has not loaded. API 0.34.0.
---@param message table
---@param options? { guild_id: astral.GuildId?, user: string?, role: string?, channel: string? }
---@return string
function astral.discord.readable(message, options) end
---Every server in Discord's cache, as `{ id, name }`.
---@return { id: astral.GuildId, name: string }[]
function astral.discord.guilds() end
---A custom emoji's name and whether it is animated, from your servers or cached messages and reactions; `guild_id` and `available` are set for server emojis (API 0.1.20).
---@param id astral.EmojiId
---@return { id: astral.EmojiId, name: string, animated: boolean, guild_id?: astral.GuildId, available?: boolean }?
function astral.discord.emoji(id) end
---A server sticker from your servers, with the server it belongs to. Needs `discord.guilds` and API 0.1.20.
---@param id astral.StickerId
---@return { id: astral.StickerId, name: string, guild_id: astral.GuildId, available: boolean }?
function astral.discord.sticker(id) end
function astral.discord.emoji_named(name, guild_id) end
---@param channel astral.ChannelId
---@param message astral.MessageId
---@return astral.Message?
function astral.discord.message(channel, message) end
---The full stored record of a message, without the author's private fields. Needs `discord.messages.content`.
---@param channel_id astral.ChannelId
---@param message_id astral.MessageId
---@return discord.Message?
function astral.discord.raw_message(channel_id, message_id) end
---@class astral.Account
---@field id astral.UserId
---@field username? string
---@field global_name? string
---@field avatar? string
---@field current boolean whether Discord is signed in to it right now

---Calls `callback` with the accounts in Discord's account switcher, the current one first. It has names and pictures only, never a login, and switching stays with Discord. Needs `discord.accounts`. API 0.29.0.
---@param callback fun(accounts: astral.Account[])
function astral.discord.accounts(callback) end
---@class astral.FetchOptions
---@field fresh? boolean asks Discord even when the phone has a copy, such as before changing the record

---Gets a message, user or channel wherever it is, as Discord sends it: from the phone when it is there, else from Discord. Returns the record when it is known now, `false` when Discord has none, or nil while astral asks. `callback(record, problem)` runs once, at once for a known answer; `problem` is `missing`, `failed` or `busy` (100 requests are waiting). Without a callback the screen is drawn again once there is an answer. Requests for the same record are sent once, two run at a time, a slow-down from Discord is waited out, and answers are kept for five minutes, after which the old one is returned while a new one is fetched. Needs `discord.api` with `discord.messages` and `discord.messages.content` for messages, `discord.users` for users or `discord.guilds` for channels. API 0.26.0.
---@param kind "message"|"user"|"channel"|"events" `events` is the list of a server's events that have not ended, for its id, read again after five minutes; API 0.29.0
---@param target astral.Snowflake|{ channel_id: astral.ChannelId, message_id: astral.MessageId } an id, or for a message a table with both ids, such as a node
---@param callback? fun(record: table?, problem: string?)
---@param options? astral.FetchOptions
---@return table|false|nil record
function astral.discord.fetch(kind, target, callback, options) end
---A record from Discord's on-device store, read-only, or nil. `key` joins ids with `:`. API 0.1.22.
---@param table "guilds"|"channels"|"channel_topics"|"channel_overwrites"|"channel_stubs"|"guild_emojis"|"guild_stickers"|"members"|"users"|"relationships"|"messages"|"message_channels"
---@param key string
---@return table?
function astral.discord.stored(table, key) end
---Up to `limit` records (50 by default, at most 200) whose key starts with the whole ids in `prefix`, in key order. `after` continues behind a key, such as the last one of the previous records; it needs API 0.28.0. API 0.1.22.
---@param table "guilds"|"channels"|"channel_topics"|"channel_overwrites"|"channel_stubs"|"guild_emojis"|"guild_stickers"|"members"|"users"|"relationships"|"messages"|"message_channels"
---@param prefix? string
---@param limit? integer
---@param after? string
---@return { key: string, value: table }[]
function astral.discord.stored_scan(table, prefix, limit, after) end
---@param id astral.UserId
---@return astral.User?
function astral.discord.user(id) end
---@param id astral.UserId
---@return string?
function astral.discord.nickname(id) end
---@param id astral.UserId
---@return astral.Relationship?
function astral.discord.relationship(id) end
---@param id astral.UserId
---@return boolean ignored whether you ignore this user (blocked users count as blocked, not ignored)
function astral.discord.ignored(id) end
---@param channel astral.ChannelId
---@return boolean muted whether the channel, or the server it belongs to, is muted right now
function astral.discord.muted(channel) end
---@param channel astral.ChannelId
---@return astral.ReadState? state how far you have read the channel, as Discord last stored it; nil when it has none
function astral.discord.read_state(channel) end

astral.storage = {}
---@alias astral.StorageValue string|number|boolean|table
---@param key string
---@param fallback? astral.StorageValue
---@return astral.StorageValue?
function astral.storage.get(key, fallback) end
---@param key string
---@param value? astral.StorageValue
function astral.storage.set(key, value) end
---@param key string
function astral.storage.remove(key) end
---@return string[]
function astral.storage.keys() end
---How many bytes this plugin's stored keys and values take, account storage included. API 0.30.0.
---@return integer
function astral.storage.usage() end
---How many bytes they may take. API 0.30.0.
---@return integer
function astral.storage.limit() end
astral.storage.account = {}
---Reads a key stored for the signed-in account only, so each account keeps its own value. Errors before the first account signs in. API 0.5.0.
---@param key string
---@param fallback? astral.StorageValue
---@return astral.StorageValue?
function astral.storage.account.get(key, fallback) end
---Stores a value for the signed-in account only; it counts toward the plugin's storage limit. API 0.5.0.
---@param key string
---@param value? astral.StorageValue
function astral.storage.account.set(key, value) end
---@param key string
function astral.storage.account.remove(key) end
---The keys stored for the signed-in account. `astral.storage.keys()` never lists them. API 0.5.0.
---@return string[]
function astral.storage.account.keys() end

astral.net = {}
---What a request answers. `json` is made from `body` when it is first read, whatever its size (API 0.25.0; earlier only up to 64 KiB).
---@class astral.Response
---@field status integer 0 when no answer arrived
---@field ok boolean
---@field url string
---@field headers table<string, string> lower-case names
---@field body string
---@field body_base64? string the bytes of a body that isn't text
---@field json? any the body as Lua values; nil when it isn't JSON
---@field protocol? string how it arrived: "h3" or "http/1.1"
---@field error? string why it failed, in words for a log
---@field failure? astral.Failure what kind of failure it was, also for an answer such as 403 or 500; nil when the request worked; API 0.31.0
---@class astral.RequestOptions
---@field url string
---@field method? "GET"|"HEAD"|"POST"|"PATCH"|"PUT"|"DELETE" defaults to GET
---@field headers? table<string, string>
---@field body? string
---@field body_base64? string
---@field form? table
---@field timeout_ms? integer 1000 to 30000, 15000 unless given
---Calls an https URL. `options.body` is text up to 256 KiB; `options.body_base64` sends up to 1 MiB of binary data instead (API 0.1.27). `options.form = { fields, file = { field, handle, name, type } }` POSTs or PUTs a multipart form streamed from a file picked with `handle`, with `timeout_ms` up to 10 minutes (API 0.2.0). Needs `network`.
---@param options astral.RequestOptions
---@param callback fun(response: astral.Response)
---@return integer request
function astral.net.request(options, callback) end
---Adds `query` to an address, with every name and value made safe for one: `astral.net.url("https://example.com/search", { q = "a & b", tag = { "x", "y" } })` is `https://example.com/search?q=a%20%26%20b&tag=x&tag=y`. The names come in alphabetical order, and what the address already has stays. `url.encode(text)` makes a single text safe. API 0.28.0.
---@param address string
---@param query table<string, string|number|boolean|(string|number|boolean)[]>
---@return string
function astral.net.url(address, query) end
---@class astral.PagesOptions
---@field request fun(cursor: any): table the request for a page; `cursor` is `first` for the first one
---@field next fun(response: astral.Response, cursor: any): any the cursor of the page after this one, or nil on the last
---@field page fun(response: astral.Response, cursor: any): boolean? gets each page; false stops
---@field done? fun(problem: "failed"|"repeated"|"limit"|nil) runs once at the end, without a problem when every page came
---@field first? any
---@field most? integer pages to read at most, 100 unless given
---@field discord? boolean sends the requests with `astral.discord.request`
---@field send? fun(request: table, callback: fun(response: astral.Response)) sends the requests another way
---Reads a list that comes in pages, one after the other. A server that asks to wait is asked again later, and a cursor that comes back twice ends the list. `cancel` stops it without calling `done`. API 0.30.0.
---@param options astral.PagesOptions
---@return { cancel: fun() }
function astral.net.pages(options) end
---@class astral.StreamEvent
---@field event string the event name, `message` when the server names none
---@field data string the event's data lines joined with newlines
---@field id string the last event id the server sent
---Opens an https server-sent event stream with the same options as `request`. `callback` gets each event, then the final response as `request` gives it (`status`, `ok`, `headers`, `error`). Streams end after 16 MiB or 10 minutes; `cancel` stops one. API 0.2.0. Needs `network`.
---@param options table
---@param callback fun(message: astral.StreamEvent|table)
---@return integer request
function astral.net.stream(options, callback) end
---@class astral.DiscordRequest
---@field id string pass to release or respond after returning astral.net.HOLD
---@field method string
---@field url string
---@field path string
---@field headers table<string, string> lower-case names; the token and cookies are never included
---@field body string
---@class astral.DiscordResponse
---@field status integer
---@field headers table<string, string>
---@field body string from `min_api_version` 0.35.0 on made when it is first read, only while the hook runs
---@field json? any the body as Lua values, made when it is first read, only while the hook runs; what the hook changes in it goes on to the next plugin and to Discord (API 0.35.0)
---@class astral.Intercept
---@field route? astral.Route|string instead of `path` and `method`: one of `astral.Route`, or a text such as `"GET /guilds/{guild_id}/roles"`. The parts in braces are on the request, as in `request.channel_id` (API 0.34.0)
---@field path? string a Lua pattern matched against the request path
---@field method? string
---@field request? fun(request: astral.DiscordRequest): table|string|nil nil sends it on; a table changes method, url, headers or body; a table with status answers locally; astral.net.HOLD waits. It may use `astral.await` and `astral.sleep`: the request waits until it returns (API 0.37.0)
---@field response? fun(request: astral.DiscordRequest, response: astral.DiscordResponse): table|nil a table changes status, headers or body; body_base64 gives a binary body (API 0.1.39)
---@field failed? fun(request: astral.DiscordRequest, reason: string) runs instead of `response` when Discord never answered, for example offline (API 0.33.0)
---@field expired? fun(request: astral.DiscordRequest, reason: string): table|string|nil runs when nobody answered a held request for 10 minutes and it is about to be sent; return as from `request`, and astral.net.HOLD waits 10 more minutes (API 0.35.0)
---@field required? boolean keeps a request unsent when `request` fails, until the user sends it anyway or turns the plugin off (API 0.18.0)
---Watches and changes Discord's own requests to its API.
---@param intercept astral.Intercept
---@return astral.Registration registration takes the hooks away again (API 0.35.0)
function astral.net.intercept(intercept) end
---Sends a held request on, optionally changed.
---@param id string
---@param changes? table
function astral.net.release(id, changes) end
---Answers a held request locally instead of sending it.
---@param id string
---@param response table status, headers and body, or body_base64 for a binary body (API 0.1.39)
function astral.net.respond(id, response) end
---@type string
astral.net.HOLD = "hold"

---@class astral.SocketEvent
---@field event "open" | "message" | "close" | "error"
---@field data? string the message text, base64 for binary messages, the close reason or the error
---@field binary? boolean true for a binary message
---@field code? integer the close code
---Opens a WebSocket to a `wss://` URL (`ws://` only to localhost) and calls `callback` with each event; after `close` or `error` it is not called again. At most 4 sockets per plugin; they close when the plugin stops. Needs `network`; API 0.2.0.
---@param url string
---@param callback fun(event: astral.SocketEvent)
---@return integer socket
function astral.net.socket(url, callback) end
---Queues a message of up to 1 MiB on an open socket, as binary when `binary` is true; false when the socket is closed.
---@param socket integer
---@param data string
---@param binary? boolean
---@return boolean
function astral.net.send(socket, data, binary) end
---Closes a socket with code 1000; its callback then receives `close`.
---@param socket integer
---@return boolean
function astral.net.close(socket) end
function astral.net.cancel(request) end

astral.room = {}

---@class astral.RoomEvent
---@field event "open" | "joined" | "left" | "message" | "close"
---@field invite? string on `open`: what others pass as `invite` to come into this room
---@field me? string on `open`: your own random name in the room
---@field members? string[] on `open`: the names of everyone in the room, yours included
---@field member? string on `joined` and `left`: whose name it is about
---@field from? string on `message`: who sent it
---@field data? string on `message`: the text
---@field reason? "declined" | "full" | "left" | "unavailable" | "closed" on `close`
---Asks the user the first time, then opens the live room `name` that phones with this plugin and the same invite share. Without `invite` it is a new room; give the `invite` from its `open` event to the people who may join. After `close` the callback is not called again. A room holds 16 members, a plugin 2 rooms; they close when the plugin stops. Members have random names that change with every visit. Messages are sealed on the phone: astral's server passes them on without reading or keeping them. Needs `rooms`; API 0.28.0.
---@param name string
---@param callback fun(event: astral.RoomEvent)
---@param invite? string
---@return integer room
function astral.room.join(name, callback, invite) end
---Sends up to 8 KB of text to everyone else in the room. False while the room is not open, or after 80 messages in 10 seconds. Text from messages or the account is refused. API 0.28.0.
---@param room integer
---@param text string
---@return boolean
function astral.room.send(room, text) end
---The random names of everyone in the room, yours included. API 0.28.0.
---@param room integer
---@return string[]
function astral.room.members(room) end
---Leaves a room; its callback then receives `close`. API 0.28.0.
---@param room integer
---@return boolean
function astral.room.leave(room) end

---@param name string
---@return any
function require(name) end

astral.permissions = {}
---@param ... astral.Permission
---@return integer
function astral.permissions.combine(...) end
---@param granted integer?
---@param ... astral.Permission
---@return boolean
function astral.permissions.any(granted, ...) end
---@param granted integer?
---@param ... astral.Permission
---@return boolean
function astral.permissions.all(granted, ...) end

---@class astral.DistinctColorOptions
---@field preferred? table<string, integer> the colour each id would like, as 0xAARRGGBB; the closest free one is given
---@field saturation? number 0 to 100 for ids without a preferred colour, 100 by default
---@field lightness? number 0 to 100 for ids without a preferred colour, 70 by default
---@field size? number how large the marks or letters are in points, 16 by default; small ones need colours further apart
---@field group? string colours are kept per group, so another group starts afresh

---Colours for things seen together. API 0.37.0.
astral.colors = {}
---Gives everybody in `ids` a colour that people can tell from the others'. An id keeps the colour it once got, until the addon stops. About a dozen colours are clearly different, so more ids than that get the most different ones left. API 0.37.0.
---@param ids string[] who is seen together, at most 200
---@param options? astral.DistinctColorOptions
---@return table<string, integer> colors by id, as 0xAARRGGBB
function astral.colors.distinct(ids, options) end

---Names for buttons, rows and elements that carry what they stand for. `astral.names.make("open", 3)` names a button, and `astral.names.read(action, "open")` in the press handler gives 3 back. API 0.31.0.
astral.names = {}
---A name of this kind that holds the parts. A part is a text or a whole number, and any text is safe, colons included. API 0.31.0.
---@param kind string letters, digits, dots, dashes and underscores
---@param ... string|integer
---@return string
function astral.names.make(kind, ...) end
---The parts of a name of this kind, each as it was given; true for a name without parts, and nil for another kind. API 0.31.0.
---@param name string?
---@param kind string
---@return any ...
function astral.names.read(name, kind) end
---The kind of a name. API 0.31.0.
---@param name string?
---@return string?
function astral.names.kind(name) end

---Reads and changes numbers that hold several yes or no answers, such as a message's `flags` with `astral.MessageFlag` or a member's with `astral.MemberFlag`. API 0.30.0.
astral.flags = {}
---@param ... integer
---@return integer
function astral.flags.combine(...) end
---Whether at least one of the flags is set: `astral.flags.any(message.flags, astral.MessageFlag.IsVoiceMessage)`. A missing number has none. API 0.30.0.
---@param bits integer?
---@param ... integer
---@return boolean
function astral.flags.any(bits, ...) end
---Whether all of the flags are set. API 0.30.0.
---@param bits integer?
---@param ... integer
---@return boolean
function astral.flags.all(bits, ...) end
---The number with the flags set too. Flags astral doesn't know stay as they are. API 0.30.0.
---@param bits integer?
---@param ... integer
---@return integer
function astral.flags.with(bits, ...) end
---The number without the flags. Flags astral doesn't know stay as they are. API 0.30.0.
---@param bits integer?
---@param ... integer
---@return integer
function astral.flags.without(bits, ...) end

---@class astral.LruCache
---@field capacity integer
local LruCache = {}
---The value for `key`, marking it most recently used.
---@param key any
---@return any
function LruCache:get(key) end
---The value for `key` without changing its order.
---@param key any
---@return any
function LruCache:peek(key) end
---@param key any
---@return boolean
function LruCache:has(key) end
---Stores `value`, evicting the least recently used entry past capacity; `nil` deletes.
---@param key any
---@param value any
function LruCache:set(key, value) end
---@param key any
function LruCache:delete(key) end
---@return integer
function LruCache:size() end
function LruCache:clear() end

astral.cache = {}
---A map that keeps at most `capacity` entries, dropping the least recently used.
---@param capacity integer
---@return astral.LruCache
function astral.cache.lru(capacity) end
---@class astral.LookupOptions
---@field load fun(keys: any[], done: fun(found: table?, response: table?)) fetches the keys, then calls `done` once: `done({ [key] = value })` for an answer, where a key left out has nothing, or `done(nil, response)` for a failure to try again later
---@field ready? fun(keys: any[], rows: any[]) called when keys turned out to have something, with the rows that were waiting for them
---@field batch? integer keys per `load`; 1 by default
---@field gather_ms? integer how long to collect keys before a `load`; 50 with a batch over 1, else 0
---@field at_once? integer loads that may run together; 1 by default
---@field spacing_ms? integer pause after each load; 0 by default
---@field retry_ms? integer pause after the first failure, doubled for each one that follows, up to 10 minutes; 30000 by default. A `retry-after` header or `retry_after` in the response is used instead
---@field capacity? integer answers kept, the least recently used dropped first; 500 by default
---@field keep_ms? integer how old an answer may get before it is fetched again; the old one is given meanwhile. Kept until the plugin stops by default
---@class astral.Lookup
local Lookup = {}
---The value for `key`, `false` when it is known to have none, or nil while it is not known, which also asks for it. `row`, such as a message id, is handed to `ready` once there is a value.
---@param key any
---@param row? any
---@return any
function Lookup:get(key, row) end
---What is known about `key`, without asking for it.
---@param key any
---@return any
function Lookup:peek(key) end
---Asks for `key` and calls `callback(value)` once: with the answer, or with nil after a failure or `timeout_ms`. Returns false, and never calls it, when there is nothing to wait for: the answer is known, or the server failed a moment ago.
---@param key any
---@param callback fun(value: any)
---@param timeout_ms? integer
---@return boolean waiting
function Lookup:wait(key, callback, timeout_ms) end
---Stores an answer learned some other way; nil forgets the key.
---@param key any
---@param value any
function Lookup:set(key, value) end
---Looks things up on a server: keys asked for together share a request, no key is asked for twice, failures are tried again after a pause, and the answers are remembered. API 0.18.0.
---@param options astral.LookupOptions
---@return astral.Lookup
function astral.cache.lookup(options) end

astral.list = {}
---@generic T, R
---@param items T[]
---@param transform fun(item: T, index: integer): R
---@return R[]
function astral.list.map(items, transform) end
---@generic T
---@param items T[]
---@param keep fun(item: T, index: integer): boolean
---@return T[]
function astral.list.filter(items, keep) end
---@generic T
---@param items T[]
---@param matches fun(item: T, index: integer): boolean
---@return T?, integer?
function astral.list.find(items, matches) end
---@generic T
---@param items T[]
---@param wanted T
---@return boolean
function astral.list.contains(items, wanted) end
---@generic T
---@param items T[]
---@param item T
---@return T[]
function astral.list.push_unique(items, item) end

astral.code = {}
---@class astral.HighlightResult
---@field found boolean whether the language has a grammar
---@field language string
---@field foreground integer
---@field background integer
---@field light boolean
---@field lines {[1]: string, [2]: integer, [3]: integer}[][]
---@param code string
---@param language? string fence language or file extension
---@param theme? string VS Code theme JSON
---@return astral.HighlightResult
function astral.code.highlight(code, language, theme) end

astral.device = {}
---Whether the phone is set to silent: the ring/silent switch or Silent Mode on iOS, vibrate or do-not-disturb ringer modes on Android. Plugins that play sounds check it first. Needs `audio`, API 0.1.53.
---@return boolean
function astral.device.silent_mode() end
