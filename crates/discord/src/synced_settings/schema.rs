use super::Kind::{Fixed, Flag, Float, Id, Integer, Message, Snowflake, Text};
use super::{Entry, many, map, one, wrapped};

static VERSIONS: &[Entry] = &[
    one(1, "client_version", Integer),
    one(2, "server_version", Integer),
    one(3, "data_version", Integer),
];

static FAVORITE_GIF: &[Entry] = &[
    one(1, "format", Integer),
    one(2, "src", Text),
    one(3, "width", Integer),
    one(4, "height", Integer),
    one(5, "order", Integer),
    many(6, "category_ids", Text),
];

static GIF_CATEGORY: &[Entry] = &[
    one(1, "id", Text),
    one(2, "name", Text),
    one(3, "order", Integer),
];

static FAVORITE_GIFS: &[Entry] = &[
    map(1, "gifs", Text, Message(FAVORITE_GIF)),
    one(2, "hide_tooltip", Flag),
    many(3, "categories", Message(GIF_CATEGORY)),
];

static FAVORITE_STICKERS: &[Entry] = &[many(1, "sticker_ids", Snowflake)];

static FRECENCY_ITEM: &[Entry] = &[
    one(1, "total_uses", Integer),
    many(2, "recent_uses", Integer),
    one(3, "frecency", Integer),
    one(4, "score", Integer),
];

static STICKER_FRECENCY: &[Entry] = &[map(1, "stickers", Snowflake, Message(FRECENCY_ITEM))];

static FAVORITE_EMOJIS: &[Entry] = &[many(1, "emojis", Text)];

static EMOJI_FRECENCY: &[Entry] = &[map(1, "emojis", Text, Message(FRECENCY_ITEM))];

static APPLICATION_COMMAND_FRECENCY: &[Entry] =
    &[map(1, "application_commands", Text, Message(FRECENCY_ITEM))];

static FAVORITE_SOUNDS: &[Entry] = &[
    many(1, "sound_ids", Snowflake),
    many(2, "ordered_sound_ids", Snowflake),
];

static APPLICATION_FRECENCY: &[Entry] = &[map(1, "applications", Text, Message(FRECENCY_ITEM))];

static HEARD_SOUND_FRECENCY: &[Entry] = &[map(1, "heard_sounds", Text, Message(FRECENCY_ITEM))];

static PLAYED_SOUND_FRECENCY: &[Entry] = &[map(1, "played_sounds", Text, Message(FRECENCY_ITEM))];

static GUILD_AND_CHANNEL_FRECENCY: &[Entry] = &[map(
    1,
    "guild_and_channels",
    Snowflake,
    Message(FRECENCY_ITEM),
)];

static PINNED_EMOJI_PACKS: &[Entry] = &[many(1, "pack_ids", Snowflake)];

pub(super) static FRECENCY: &[Entry] = &[
    one(1, "versions", Message(VERSIONS)),
    one(2, "favorite_gifs", Message(FAVORITE_GIFS)),
    one(3, "favorite_stickers", Message(FAVORITE_STICKERS)),
    one(4, "sticker_frecency", Message(STICKER_FRECENCY)),
    one(5, "favorite_emojis", Message(FAVORITE_EMOJIS)),
    one(6, "emoji_frecency", Message(EMOJI_FRECENCY)),
    one(
        7,
        "application_command_frecency",
        Message(APPLICATION_COMMAND_FRECENCY),
    ),
    one(8, "favorite_soundboard_sounds", Message(FAVORITE_SOUNDS)),
    one(9, "application_frecency", Message(APPLICATION_FRECENCY)),
    one(10, "heard_sound_frecency", Message(HEARD_SOUND_FRECENCY)),
    one(11, "played_sound_frecency", Message(PLAYED_SOUND_FRECENCY)),
    one(
        12,
        "guild_and_channel_frecency",
        Message(GUILD_AND_CHANNEL_FRECENCY),
    ),
    one(13, "emoji_reaction_frecency", Message(EMOJI_FRECENCY)),
    one(14, "pinned_emoji_packs", Message(PINNED_EMOJI_PACKS)),
];

static INBOX: &[Entry] = &[
    one(1, "current_tab", Integer),
    one(2, "viewed_tutorial", Flag),
];

static CHANNEL_ICON_EMOJI: &[Entry] = &[
    wrapped(1, "id", Id),
    wrapped(2, "name", Text),
    wrapped(3, "color", Integer),
];

static NOTIFICATION_SOUND: &[Entry] = &[wrapped(1, "notification_sound_pack_id", Text)];

static CHANNEL: &[Entry] = &[
    one(1, "collapsed_in_inbox", Flag),
    one(2, "icon_emoji", Message(CHANNEL_ICON_EMOJI)),
    one(
        3,
        "custom_notification_sound_config",
        Message(NOTIFICATION_SOUND),
    ),
];

static CALL_SOUND: &[Entry] = &[one(1, "sound_id", Snowflake), one(2, "guild_id", Snowflake)];

static CHANNEL_LIST: &[Entry] = &[
    wrapped(1, "layout", Text),
    wrapped(2, "message_previews", Text),
];

static GUILD: &[Entry] = &[
    map(1, "channels", Snowflake, Message(CHANNEL)),
    one(2, "hub_progress", Integer),
    one(3, "guild_onboarding_progress", Integer),
    one(6, "join_sound", Message(CALL_SOUND)),
    one(
        7,
        "mobile_redesign_channel_list_settings",
        Message(CHANNEL_LIST),
    ),
    one(8, "disable_raid_alert_push", Flag),
    one(9, "disable_raid_alert_nag", Flag),
    one(
        10,
        "custom_notification_sound_config",
        Message(NOTIFICATION_SOUND),
    ),
    one(11, "leaderboards_disabled", Flag),
    one(13, "guild_theme_source_preference", Integer),
];

static GUILDS: &[Entry] = &[map(1, "guilds", Snowflake, Message(GUILD))];

static SOUNDBOARD: &[Entry] = &[one(1, "volume", Float)];

static VOICE_AND_VIDEO: &[Entry] = &[
    wrapped(5, "always_preview_video", Flag),
    wrapped(6, "afk_timeout", Integer),
    wrapped(7, "stream_notifications_enabled", Flag),
    wrapped(8, "native_phone_integration_enabled", Flag),
    one(9, "soundboard_settings", Message(SOUNDBOARD)),
    wrapped(10, "disable_stream_previews", Flag),
    wrapped(11, "soundmoji_volume", Float),
];

static DEFAULT_REACTION: &[Entry] = &[
    wrapped(1, "emoji_id", Id),
    wrapped(2, "emoji_name", Text),
    wrapped(3, "animated", Flag),
    wrapped(4, "disable_double_tap", Flag),
];

static TEXT_AND_IMAGES: &[Entry] = &[
    wrapped(1, "diversity_surrogate", Text),
    wrapped(2, "use_rich_chat_input", Flag),
    wrapped(3, "use_thread_sidebar", Flag),
    wrapped(4, "render_spoilers", Text),
    many(5, "emoji_picker_collapsed_sections", Text),
    many(6, "sticker_picker_collapsed_sections", Text),
    wrapped(7, "view_image_descriptions", Flag),
    wrapped(8, "show_command_suggestions", Flag),
    wrapped(9, "inline_attachment_media", Flag),
    wrapped(10, "inline_embed_media", Flag),
    wrapped(11, "gif_auto_play", Flag),
    wrapped(12, "render_embeds", Flag),
    wrapped(13, "render_reactions", Flag),
    wrapped(14, "animate_emoji", Flag),
    wrapped(15, "animate_stickers", Integer),
    wrapped(16, "enable_tts_command", Flag),
    wrapped(17, "message_display_compact", Flag),
    wrapped(21, "convert_emoticons", Flag),
    wrapped(22, "expression_suggestions_enabled", Flag),
    wrapped(24, "use_legacy_chat_input", Flag),
    many(25, "soundboard_picker_collapsed_sections", Text),
    wrapped(28, "include_stickers_in_autocomplete", Flag),
    wrapped(31, "include_soundmoji_in_autocomplete", Flag),
    one(33, "default_reaction_emoji", Message(DEFAULT_REACTION)),
    wrapped(34, "show_mention_suggestions", Flag),
    wrapped(36, "is_cross_dm_search_enabled", Flag),
    one(37, "search_provider", Integer),
    wrapped(38, "custom_search_url", Text),
    wrapped(39, "include_game_mentions_in_autocomplete", Flag),
    wrapped(40, "inline_emoji_suggestions_enabled", Flag),
    wrapped(41, "display_compact_avatars", Flag),
];

static NOTIFICATIONS: &[Entry] = &[
    wrapped(1, "show_in_app_notifications", Flag),
    wrapped(2, "notify_friends_on_go_live", Flag),
    one(3, "notification_center_acked_before_id", Snowflake),
    wrapped(4, "enable_burst_reaction_notifications", Flag),
    wrapped(5, "quiet_mode", Flag),
    one(6, "focus_mode_expires_at_ms", Fixed),
    one(7, "reaction_notifications", Integer),
    one(8, "game_activity_notifications", Integer),
    one(9, "custom_status_push_notifications", Integer),
    wrapped(10, "game_activity_exclude_steam_notifications", Flag),
    wrapped(11, "enable_voice_activity_notifications", Flag),
    wrapped(12, "enable_friend_online_notifications", Flag),
    wrapped(28, "contextual_mention_badge_colors", Flag),
];

static GAME_LIBRARY: &[Entry] = &[
    wrapped(1, "install_shortcut_desktop", Flag),
    wrapped(2, "install_shortcut_start_menu", Flag),
    wrapped(3, "disable_games_tab", Flag),
];

static CUSTOM_STATUS: &[Entry] = &[
    one(1, "text", Text),
    one(2, "emoji_id", Snowflake),
    one(3, "emoji_name", Text),
    one(4, "expires_at_ms", Fixed),
    one(5, "created_at_ms", Fixed),
    wrapped(6, "label", Text),
];

static STATUS: &[Entry] = &[
    wrapped(1, "status", Text),
    one(2, "custom_status", Message(CUSTOM_STATUS)),
    wrapped(3, "show_current_game", Flag),
    one(4, "status_expires_at_ms", Fixed),
    wrapped(5, "status_created_at_ms", Integer),
];

static LOCALIZATION: &[Entry] = &[
    wrapped(1, "locale", Text),
    wrapped(2, "timezone_offset", Integer),
    wrapped(3, "timezone_name", Text),
];

static USER_THEME: &[Entry] = &[
    many(1, "colors", Text),
    many(2, "gradient_color_stops", Float),
    one(3, "gradient_angle", Integer),
    one(4, "base_mix", Integer),
];

static CLIENT_THEME: &[Entry] = &[
    wrapped(2, "background_gradient_preset_id", Integer),
    one(4, "custom_user_theme_settings", Message(USER_THEME)),
];

static APPEARANCE: &[Entry] = &[
    one(1, "theme", Integer),
    one(2, "developer_mode", Flag),
    one(3, "client_theme_settings", Message(CLIENT_THEME)),
    one(4, "mobile_redesign_disabled", Flag),
    wrapped(6, "channel_list_layout", Text),
    wrapped(7, "message_previews", Text),
    wrapped(8, "search_result_exact_count_enabled", Flag),
    one(9, "timestamp_hour_cycle", Integer),
    wrapped(10, "happening_now_cards_disabled", Flag),
    one(11, "launch_pad_mode", Integer),
    one(12, "ui_density", Integer),
    one(13, "swipe_right_to_left_mode", Integer),
    one(14, "default_guild_theme_preference", Integer),
    one(15, "dark_sidebar", Flag),
];

static GUILD_FOLDER: &[Entry] = &[
    many(1, "guild_ids", Snowflake),
    wrapped(2, "id", Integer),
    wrapped(3, "name", Text),
    wrapped(4, "color", Integer),
];

static GUILD_FOLDERS: &[Entry] = &[
    many(1, "folders", Message(GUILD_FOLDER)),
    many(2, "guild_positions", Snowflake),
];

static FAVORITE_CHANNEL: &[Entry] = &[
    one(1, "nickname", Text),
    one(2, "type", Integer),
    one(3, "position", Integer),
    one(4, "parent_id", Snowflake),
    wrapped(5, "channel_type", Integer),
    one(6, "collapsed", Flag),
];

static FAVORITES: &[Entry] = &[
    map(1, "favorite_channels", Snowflake, Message(FAVORITE_CHANNEL)),
    one(2, "muted", Flag),
    wrapped(3, "guild_visible", Flag),
    one(4, "auto_add_joined_threads", Flag),
    wrapped(5, "prune_inactive_threads", Flag),
    one(6, "prune_inactive_threads_days", Integer),
    one(7, "prune_all_favorited_threads", Flag),
    one(8, "auto_add_joined_threads_per_guild", Flag),
];

static AUDIO_CONTEXT: &[Entry] = &[
    one(1, "muted", Flag),
    one(2, "volume", Float),
    one(3, "modified_at", Fixed),
    one(4, "soundboard_muted", Flag),
    one(5, "soundboard_muted_until_ms", Fixed),
];

static AUDIO: &[Entry] = &[
    map(1, "user", Snowflake, Message(AUDIO_CONTEXT)),
    map(2, "stream", Snowflake, Message(AUDIO_CONTEXT)),
];

pub(super) static PREFERENCES: &[Entry] = &[
    one(1, "versions", Message(VERSIONS)),
    one(2, "inbox", Message(INBOX)),
    one(3, "guilds", Message(GUILDS)),
    one(5, "voice_and_video", Message(VOICE_AND_VIDEO)),
    one(6, "text_and_images", Message(TEXT_AND_IMAGES)),
    one(7, "notifications", Message(NOTIFICATIONS)),
    one(10, "game_library", Message(GAME_LIBRARY)),
    one(11, "status", Message(STATUS)),
    one(12, "localization", Message(LOCALIZATION)),
    one(13, "appearance", Message(APPEARANCE)),
    one(14, "guild_folders", Message(GUILD_FOLDERS)),
    one(15, "favorites", Message(FAVORITES)),
    one(16, "audio_context_settings", Message(AUDIO)),
];
