use std::sync::OnceLock;

use astral_pluto_vm::SharedCode;

use crate::api::{self as lua, HostFunction, Mode};
use crate::handle::{Lua, OwnedLua};
use crate::host::api;
use crate::host::calendar;
use crate::host::client;
use crate::host::controls;
use crate::host::graphemes;
use crate::host::http;
use crate::host::images;
use crate::host::markdown;
use crate::host::regex;
use crate::host::started;
use crate::host::ui;
use crate::host::{self as host, Plugin};
use crate::host::{keys, phoenix};
pub use crate::support::base64::{decode_base64, encode_base64};

const PRELUDE_SOURCE: &str = include_str!("../prelude.lua");

static PRELUDE: OnceLock<Option<SharedCode>> = OnceLock::new();

fn compile_prelude() -> Vec<u8> {
    let mut lua = OwnedLua::new();

    if !lua.load(PRELUDE_SOURCE.as_bytes(), "=astral", Mode::Text) {
        return Vec::new();
    }

    lua.dump(true).unwrap_or_default()
}

pub(crate) fn prelude() -> Option<&'static SharedCode> {
    PRELUDE
        .get_or_init(|| SharedCode::load(&compile_prelude()).ok())
        .as_ref()
}

fn function(lua: &mut Lua, plugin: *mut Plugin, name: &str, body: HostFunction) {
    lua.push_host_function(plugin, body);
    lua.set_field(-2, name);
}

fn group(lua: &mut Lua, plugin: *mut Plugin, name: &str, entries: &[(&str, HostFunction)]) {
    lua.new_table();

    for (field, body) in entries {
        function(lua, plugin, field, *body);
    }

    lua.set_field(-2, name);
}

const PERMISSIONS: [(&str, i64); 51] = [
    ("CREATE_INSTANT_INVITE", 1 << 0),
    ("KICK_MEMBERS", 1 << 1),
    ("BAN_MEMBERS", 1 << 2),
    ("ADMINISTRATOR", 1 << 3),
    ("MANAGE_CHANNELS", 1 << 4),
    ("MANAGE_GUILD", 1 << 5),
    ("ADD_REACTIONS", 1 << 6),
    ("VIEW_AUDIT_LOG", 1 << 7),
    ("PRIORITY_SPEAKER", 1 << 8),
    ("STREAM", 1 << 9),
    ("VIEW_CHANNEL", 1 << 10),
    ("SEND_MESSAGES", 1 << 11),
    ("SEND_TTS_MESSAGES", 1 << 12),
    ("MANAGE_MESSAGES", 1 << 13),
    ("EMBED_LINKS", 1 << 14),
    ("ATTACH_FILES", 1 << 15),
    ("READ_MESSAGE_HISTORY", 1 << 16),
    ("MENTION_EVERYONE", 1 << 17),
    ("USE_EXTERNAL_EMOJIS", 1 << 18),
    ("VIEW_GUILD_INSIGHTS", 1 << 19),
    ("CONNECT", 1 << 20),
    ("SPEAK", 1 << 21),
    ("MUTE_MEMBERS", 1 << 22),
    ("DEAFEN_MEMBERS", 1 << 23),
    ("MOVE_MEMBERS", 1 << 24),
    ("USE_VAD", 1 << 25),
    ("CHANGE_NICKNAME", 1 << 26),
    ("MANAGE_NICKNAMES", 1 << 27),
    ("MANAGE_ROLES", 1 << 28),
    ("MANAGE_WEBHOOKS", 1 << 29),
    ("MANAGE_GUILD_EXPRESSIONS", 1 << 30),
    ("USE_APPLICATION_COMMANDS", 1 << 31),
    ("REQUEST_TO_SPEAK", 1 << 32),
    ("MANAGE_EVENTS", 1 << 33),
    ("MANAGE_THREADS", 1 << 34),
    ("CREATE_PUBLIC_THREADS", 1 << 35),
    ("CREATE_PRIVATE_THREADS", 1 << 36),
    ("USE_EXTERNAL_STICKERS", 1 << 37),
    ("SEND_MESSAGES_IN_THREADS", 1 << 38),
    ("USE_EMBEDDED_ACTIVITIES", 1 << 39),
    ("MODERATE_MEMBERS", 1 << 40),
    ("VIEW_CREATOR_MONETIZATION_ANALYTICS", 1 << 41),
    ("USE_SOUNDBOARD", 1 << 42),
    ("CREATE_GUILD_EXPRESSIONS", 1 << 43),
    ("CREATE_EVENTS", 1 << 44),
    ("USE_EXTERNAL_SOUNDS", 1 << 45),
    ("SEND_VOICE_MESSAGES", 1 << 46),
    ("SEND_POLLS", 1 << 49),
    ("USE_EXTERNAL_APPS", 1 << 50),
    ("PIN_MESSAGES", 1 << 51),
    ("BYPASS_SLOWMODE", 1 << 52),
];

/// What a plugin's API tables hold about the plugin itself, copied out so that they can be
/// built away from the host's lock.
pub(crate) struct Identity {
    pub identifier: String,
    pub locale: String,
    pub languages: Vec<String>,
}

impl Identity {
    pub(crate) fn of(plugin: &Plugin) -> Self {
        Self {
            identifier: plugin.identifier().to_owned(),
            locale: plugin.package.locale.clone(),
            languages: super::host().config.preferred_languages.clone(),
        }
    }
}

fn push_languages(lua: &mut Lua, languages: &[String]) {
    lua.create_table(i32::try_from(languages.len()).unwrap_or(0), 0);

    for (position, language) in languages.iter().enumerate() {
        lua.push_str(language);
        lua.raw_set_index(-2, position as crate::api::Integer + 1);
    }
}

/// Builds the `astral` table the prelude starts from. `plugin` is only stored for later calls,
/// never read.
pub(crate) fn install_api(lua: &mut Lua, plugin: *mut Plugin, identity: &Identity) {
    lua.new_table();
    function(lua, plugin, "log", ui::log);
    function(lua, plugin, "error_kind", super::failures::error_kind);
    function(lua, plugin, "platform_supports", ui::platform_supports);
    function(lua, plugin, "mark_task", ui::mark_task);
    function(lua, plugin, "enter_task", started::enter_task);
    function(lua, plugin, "leave_task", started::leave_task);
    function(lua, plugin, "lazy_field", ui::lazy_field);
    function(lua, plugin, "encode_like", api::encode_json_like);
    function(lua, plugin, "add_layer", super::message_layers::add);
    function(lua, plugin, "live_follow", super::live::follow);
    function(lua, plugin, "live_count", super::live::count);
    function(lua, plugin, "live_rows", super::live::rows);
    function(lua, plugin, "live_remove", super::live::remove);
    function(
        lua,
        plugin,
        "redraw_layers",
        super::message_layers::redraw_messages,
    );
    function(lua, plugin, "remove_layer", super::message_layers::remove);
    function(lua, plugin, "needs_discord_api", ui::needs_discord_api);
    function(
        lua,
        plugin,
        "remove_registration",
        super::registrations::remove,
    );
    function(
        lua,
        plugin,
        "remove_registration",
        super::registrations::remove,
    );
    function(
        lua,
        plugin,
        "preview_send",
        super::message_preview::register,
    );
    function(
        lua,
        plugin,
        "read_synced_settings",
        super::synced_settings::read_synced_settings,
    );
    function(
        lua,
        plugin,
        "change_synced_settings",
        super::synced_settings::change_synced_settings,
    );
    function(lua, plugin, "drawn_node", ui::drawn_node);
    function(lua, plugin, "fail_held", super::http::fail_held);
    function(lua, plugin, "hooks_every_send", api::hooks_every_send);
    function(lua, plugin, "refusal_text", api::refusal_text);
    function(lua, plugin, "closest", super::suggestions::closest);
    function(lua, plugin, "shown_string", ui::shown_string);
    function(lua, plugin, "shown_ending", ui::shown_ending);
    function(lua, plugin, "lazy_all", ui::lazy_all);
    function(lua, plugin, "register_lazy", ui::register_lazy);
    function(lua, plugin, "answer_json", super::shared_answer::json);
    function(lua, plugin, "answer_body", super::shared_answer::body);
    function(
        lua,
        plugin,
        "register_answer",
        super::shared_answer::register,
    );
    lua.push_str(&identity.identifier);
    lua.set_field(-2, "id");
    lua.push_str(&crate::host::older::api_version().to_string());
    lua.set_field(-2, "api");
    group(
        lua,
        plugin,
        "haptics",
        &[("pattern", super::haptics::pattern)],
    );
    group(
        lua,
        plugin,
        "voice",
        &[
            ("state", super::voice::state),
            ("members", super::voice::members),
            ("speaking", super::voice::speaking),
            ("media", super::voice::media_state),
        ],
    );
    group(lua, plugin, "worker", &[("run", super::worker::run)]);
    group(
        lua,
        plugin,
        "settings",
        &[
            ("switch", ui::settings_switch),
            ("button", ui::settings_button),
            ("notice", ui::settings_notice),
            ("choice", ui::settings_choice),
            ("number", ui::settings_number),
            ("text", ui::settings_text),
            ("get", ui::settings_get),
            ("set", ui::settings_set),
        ],
    );
    lua.new_table();
    function(lua, plugin, "t", ui::translate);
    function(lua, plugin, "discord", ui::translate_discord);
    function(lua, plugin, "number", ui::format_number);
    function(lua, plugin, "date", ui::format_date);
    function(lua, plugin, "fold", ui::fold_text);
    function(lua, plugin, "compare", ui::compare_text);
    lua.push_str(&identity.locale);
    lua.set_field(-2, "locale");
    push_languages(lua, &identity.languages);
    lua.set_field(-2, "languages");
    lua.set_field(-2, "i18n");
    group(
        lua,
        plugin,
        "audio",
        &[
            ("speak", api::audio_speak),
            ("play", api::audio_play),
            ("notes", super::notes::play),
            ("prepare", super::notes::prepare),
            ("stop", api::audio_stop),
            ("stream", api::audio_stream),
        ],
    );
    group(
        lua,
        plugin,
        "score",
        &[("play", super::score::play), ("stop", super::score::stop)],
    );
    group(
        lua,
        plugin,
        "time",
        &[
            ("now_ms", api::time_now),
            ("after", ui::time_after),
            ("every", ui::time_every),
            ("cancel", ui::time_cancel),
            ("idle", ui::idle),
            ("iso", api::time_iso),
            ("parse", calendar::time_parse),
            ("parts", calendar::time_parts),
            ("from_parts", calendar::time_from_parts),
            ("add", calendar::time_add),
            ("start_of", calendar::time_start_of),
            ("days_between", calendar::time_days_between),
            ("zone", calendar::time_zone),
            ("zones", calendar::time_zones),
        ],
    );
    group(
        lua,
        plugin,
        "base64",
        &[
            ("encode", api::base64_encode),
            ("decode", api::base64_decode),
        ],
    );
    group(
        lua,
        plugin,
        "crypto",
        &[
            ("sha256", super::crypto::sha256_hash),
            ("hmac_sha256", super::crypto::hmac_sha256),
            ("random_bytes", super::crypto::random_bytes),
            ("uuid", super::crypto::uuid),
            ("equal", super::crypto::equal),
        ],
    );
    group(
        lua,
        plugin,
        "device",
        &[("silent_mode", api::device_silent_mode)],
    );
    group(
        lua,
        plugin,
        "text",
        &[
            ("graphemes", graphemes::graphemes),
            ("isolate", graphemes::isolate),
            ("length", graphemes::length),
            ("lower", graphemes::lower),
            ("markdown", markdown::markdown),
            ("truncate", graphemes::truncate),
            ("upper", graphemes::upper),
        ],
    );
    group(
        lua,
        plugin,
        "secrets",
        &[
            ("get", api::secrets_get),
            ("set", api::secrets_set),
            ("delete", api::secrets_delete),
        ],
    );
    group(
        lua,
        plugin,
        "images",
        &[
            ("prefetch", images::prefetch),
            ("pin", images::pin),
            ("unpin", images::unpin),
            ("cached", images::cached),
            ("from_png", images::from_png),
        ],
    );
    group(
        lua,
        plugin,
        "protobuf",
        &[("set_bool_path", api::protobuf_set_bool_path)],
    );
    group(
        lua,
        plugin,
        "ui",
        &[
            ("decorate", ui::decorate),
            ("relabel", ui::relabel),
            ("motion", ui::motion),
            ("animate", ui::animate),
            ("drag", ui::drag),
            ("alert", ui::show_alert),
            ("confirm", ui::confirm),
            ("pick_date", ui::pick_date),
            ("add_to_calendar", ui::add_to_calendar),
            ("sheet", ui::open_sheet),
            ("sheet_update", ui::update_sheet),
            ("sheet_close", ui::close_sheet),
            ("toast_show", ui::show_toast),
            ("toast_update", ui::update_toast),
            ("toast_close", ui::close_toast),
            ("tooltip", api::ui_tooltip),
            ("copy", api::ui_copy),
            ("copy_image", api::ui_copy_image),
            ("paste", api::ui_paste),
            ("open", api::ui_open),
            ("open_channel", api::ui_open_channel),
            ("open_settings", api::ui_open_settings),
            ("scroll_to", api::ui_scroll_to),
            ("focus_composer", api::ui_focus_composer),
            ("dismiss", api::ui_dismiss),
            ("picture_in_picture", api::ui_picture_in_picture),
            ("press", ui::press_node),
            ("send_event", ui::send_event),
            ("last_press", ui::last_press),
            ("node", ui::view_node),
            ("last_message", ui::last_message),
            ("media_under", ui::media_under),
            ("insert_text", api::ui_insert_text),
            ("refresh", api::ui_refresh),
            ("refresh_when_loaded", api::ui_refresh_when_loaded),
            ("composer_text", api::ui_composer_text),
            ("composer_channel", api::ui_composer_channel),
            ("register_composer_button", ui::ui_composer_button),
            ("composer_in_pill", ui::ui_composer_in_pill),
            ("composer_dock_size", ui::ui_composer_dock_size),
            ("arrangement", ui::ui_arrangement),
            ("arrange", ui::ui_arrange),
            ("can_send_staged", api::ui_can_send_staged),
            ("composer_replying", api::ui_composer_replying),
            ("image_rewrite", ui::register_image_rewrite),
            ("text_transform", ui::register_text_transform),
            ("notify", api::ui_notify),
            ("dismiss_notifications", api::ui_dismiss_notifications),
            ("composer", ui::register_composer_decorator),
            ("message_background", ui::register_message_background),
            ("patch", ui::register_node_patch),
            ("on", ui::listen_to_nodes),
            ("off", ui::stop_listening_to_nodes),
            ("hide", ui::hide_nodes),
            ("show", ui::show_nodes),
            ("insert", ui::register_node_insert),
            ("order_rows", super::row_order::order_rows),
            ("row_keys", super::row_order::row_keys),
            ("region_mount", super::regions::add),
            ("region_node", super::regions::node),
            ("region_update", super::regions::update),
            ("region_remove", super::regions::remove),
            ("profile_tab", ui::register_profile_tab),
            ("haptic", api::ui_haptic),
            ("announce", api::ui_announce),
            ("keep_awake", api::ui_keep_awake),
            ("privacy_screen", api::ui_privacy_screen),
            ("share", api::ui_share),
            ("share_file", ui::share_file),
            ("text_width", api::ui_text_width),
            ("screen", api::ui_screen),
            ("web_auth", ui::web_auth),
            ("cancel_web_auth", ui::cancel_web_auth),
            ("app_background", ui::app_background),
            ("style_text", ui::style_text),
            ("style_sheets", ui::style_sheets),
            ("message_action", ui::message_action),
            ("menu_action", ui::menu_action),
            ("theme", super::theme::theme),
        ],
    );
    group(
        lua,
        plugin,
        "files",
        &[
            ("pick", ui::pick_file),
            ("cancel", ui::cancel_file_pick),
            ("release", ui::release_picked_file),
            ("read_upload", ui::read_upload),
            ("write", api::files_write),
            ("read", api::files_read),
            ("remove", api::files_remove),
            ("list", api::files_list),
            ("info", api::files_info),
            ("usage", api::files_usage),
        ],
    );
    group(
        lua,
        plugin,
        "db",
        &[("query", api::db_query), ("exec", api::db_exec)],
    );
    group(
        lua,
        plugin,
        "events",
        &[
            ("on", ui::subscribe_event),
            ("off", ui::unsubscribe_event),
            ("tap", super::taps::tap),
            ("untap", super::taps::untap),
        ],
    );
    group(
        lua,
        plugin,
        "ai",
        &[
            ("available", super::ai::available),
            ("generate", super::ai::generate),
        ],
    );
    group(lua, plugin, "vision", &[("text", super::ai::vision_text)]);
    group(
        lua,
        plugin,
        "motion",
        &[
            ("start", super::motion::start),
            ("stop", super::motion::stop),
        ],
    );
    group(lua, plugin, "camera", &[("capture", super::capture::photo)]);
    group(
        lua,
        plugin,
        "microphone",
        &[
            ("record", super::capture::record),
            ("stop", super::capture::stop_recording),
        ],
    );
    group(
        lua,
        plugin,
        "intents",
        &[
            ("register", super::intents::register),
            ("unregister", super::intents::unregister),
        ],
    );
    group(
        lua,
        plugin,
        "speech",
        &[
            ("available", super::ai::speech_available),
            ("transcribe", super::ai::speech_transcribe),
        ],
    );
    group(
        lua,
        plugin,
        "room",
        &[
            ("join", super::rooms::join),
            ("send", super::rooms::send),
            ("members", super::rooms::members),
            ("leave", super::rooms::leave),
        ],
    );
    group(
        lua,
        plugin,
        "bus",
        &[
            ("on", super::bus::subscribe),
            ("off", super::bus::unsubscribe),
            ("emit", super::bus::emit),
        ],
    );
    group(
        lua,
        plugin,
        "plugins",
        &[
            ("expose", super::plugin_apis::expose),
            ("use", super::plugin_apis::use_api),
        ],
    );
    group(
        lua,
        plugin,
        "data",
        &[
            ("share", super::shared_data::share),
            ("get", super::shared_data::get),
            ("copy", super::shared_data::copy),
        ],
    );
    group(
        lua,
        plugin,
        "gateway",
        &[
            ("dispatch", ui::dispatch_gateway_event),
            ("dispatch_many", ui::dispatch_gateway_events),
            ("resend_presence", ui::resend_gateway_presence),
            ("send", ui::send_gateway_frame),
        ],
    );
    group(
        lua,
        plugin,
        "commands",
        &[
            ("register", ui::register_command),
            ("unregister", ui::unregister_command),
            ("execute", ui::execute_command),
            ("list", ui::list_commands),
        ],
    );
    group(
        lua,
        plugin,
        "image",
        &[
            ("render", ui::render_image),
            ("measure", api::image_measure),
            ("convert", ui::convert_image),
            ("pixels", ui::image_pixels),
        ],
    );
    group(
        lua,
        plugin,
        "colors",
        &[("distinct", super::colors::distinct)],
    );
    group(lua, plugin, "web", &[("inject", ui::web_inject)]);
    group(
        lua,
        plugin,
        "background",
        &[
            ("keep_alive", api::background_keep_alive),
            ("hold", api::background_hold),
            ("release", api::background_release),
            ("push_registered", api::background_push_registered),
            ("continue", super::background_work::continue_work),
            ("progress", super::background_work::progress),
        ],
    );
    group(
        lua,
        plugin,
        "diagnostics",
        &[
            ("environment", api::diagnostics_environment),
            ("archive", api::diagnostics_archive),
            ("pack", api::diagnostics_pack),
        ],
    );
    group(
        lua,
        plugin,
        "client",
        &[
            ("add_home_icon", client::add_home_icon),
            ("add_theme_picture", client::add_theme_picture),
            ("app_icons", client::app_icons),
            ("channel_name", client::channel_name),
            ("local_addons", client::local_addons),
            ("set_app_icon", client::set_app_icon),
            ("set_cutout", client::set_cutout),
            ("network_recording", client::network_recording),
            ("set_network_recording", client::set_network_recording),
            ("network_requests", client::network_requests),
            ("clear_network", client::clear_network),
            ("storage", client::storage),
        ],
    );
    group(
        lua,
        plugin,
        "phoenix",
        &[("call", phoenix::call), ("methods", phoenix::methods)],
    );
    group(
        lua,
        plugin,
        "keys",
        &[
            ("register", keys::register),
            ("unregister", keys::unregister),
        ],
    );
    group(lua, plugin, "code", &[("highlight", api::code_highlight)]);
    group(
        lua,
        plugin,
        "json",
        &[
            ("decode", api::decode_json),
            ("encode", api::encode_json),
            ("array", api::mark_json_array),
        ],
    );
    lua.get_field(-1, "json");
    lua.push_json_null();
    lua.set_field(-2, "null");
    lua.pop(1);
    group(
        lua,
        plugin,
        "toml",
        &[("decode", api::decode_toml), ("encode", api::encode_toml)],
    );
    group(
        lua,
        plugin,
        "messages",
        &[
            ("transform", ui::register_outgoing_transform),
            ("act", ui::act_on_message),
            ("search", api::messages_search),
            ("preview", super::message_preview::preview_message),
            ("set_text", ui::set_message_text),
            ("get_text", ui::get_message_text),
            ("send_local", ui::send_local_message),
            ("edit_local", ui::edit_local_message),
            ("delete_local", ui::delete_local_message),
            ("on_control", controls::register),
        ],
    );
    group(
        lua,
        plugin,
        "media",
        &[
            ("on_save", ui::register_media_save_handler),
            ("picked", ui::picked_media),
            ("picked_url", ui::picked_video_url),
            ("offer_pick", ui::offer_pick),
            ("set_audio_rate", api::media_set_audio_rate),
            ("edit", ui::edit_media),
        ],
    );
    lua.new_table();
    function(lua, plugin, "request", ui::network_request);
    function(lua, plugin, "stream", ui::network_stream);
    function(lua, plugin, "intercept", http::register_intercept);
    function(lua, plugin, "release", http::release_held);
    function(lua, plugin, "respond", http::respond_held);
    lua.push_str(http::HOLD_REQUEST);
    lua.set_field(-2, "HOLD");
    function(lua, plugin, "cancel", ui::cancel_network_request);
    function(lua, plugin, "socket", super::sockets::open);
    function(lua, plugin, "send", super::sockets::send);
    function(lua, plugin, "close", super::sockets::close_socket);
    lua.set_field(-2, "net");
    lua.new_table();
    function(lua, plugin, "get", api::storage_get);
    function(lua, plugin, "set", api::storage_set);
    function(lua, plugin, "remove", api::storage_remove);
    function(lua, plugin, "keys", api::storage_keys);
    function(lua, plugin, "usage", api::storage_used);
    function(lua, plugin, "limit", api::storage_limit);
    group(
        lua,
        plugin,
        "account",
        &[
            ("get", api::account_storage_get),
            ("set", api::account_storage_set),
            ("remove", api::account_storage_remove),
            ("keys", api::account_storage_keys),
        ],
    );
    lua.set_field(-2, "storage");
    lua.new_table();

    for (name, body) in [
        ("guild", api::discord_guild as HostFunction),
        ("guilds", api::discord_guilds),
        ("emoji", api::discord_emoji),
        ("sticker", api::discord_sticker),
        ("emoji_named", api::discord_emoji_named),
        ("me", api::discord_me),
        ("accounts", super::accounts::accounts),
        ("member", api::discord_member),
        ("channel_guild", api::discord_channel_guild),
        ("permissions", api::discord_permissions),
        ("message", api::discord_message),
        ("raw_message", api::discord_raw_message),
        ("request", ui::discord_request),
        ("override_setting", ui::override_setting),
        ("clear_setting", ui::clear_setting),
        ("user", api::discord_user),
        ("nickname", api::discord_nickname),
        ("relationship", api::discord_relationship),
        ("ignored", api::discord_ignored),
        ("muted", api::discord_muted),
        ("read_state", api::discord_read_state),
        ("stored", api::discord_stored),
        ("stored_scan", api::discord_stored_scan),
    ] {
        function(lua, plugin, name, body);
    }

    lua.new_table();

    for (name, value) in PERMISSIONS {
        lua.push_integer(value);
        lua.set_field(-2, name);
    }

    lua.set_field(-2, "permission");
    lua.set_field(-2, "discord");
    lua.push_enums();
    lua.set_field(-2, "enums");
    lua.push_str(crate::platform_constants::current());
    lua.set_field(-2, "platform");
    lua.get_field(-1, "log");
    lua.set_global("print");
    lua.set_global("astral");
    install_regex(lua, plugin);
}

fn install_regex(lua: &mut Lua, plugin: *mut Plugin) {
    lua.new_table();

    for (name, body) in [
        ("new", regex::new as HostFunction),
        ("match", regex::match_text),
        ("search", regex::search),
        ("replace", regex::replace),
        ("substitute", regex::substitute_text),
    ] {
        function(lua, plugin, name, body);
    }

    lua.push_value(-1);
    lua.set_field(-2, "__index");
    lua.push_value(-1);
    lua.set_field(lua::REGISTRYINDEX, regex::REGISTRY_KEY);
    lua.set_global("regex");
}

pub(crate) fn install_require(lua: &mut Lua, plugin: *mut Plugin) {
    lua.new_table();
    lua.set_field(lua::REGISTRYINDEX, "astral.loaded");
    lua.push_host_function(plugin, ui::require);
    lua.set_global("require");

    let _ = host::no_reference();
}
