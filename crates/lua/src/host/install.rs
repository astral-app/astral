use core::ffi::{c_int, c_void};
use std::sync::OnceLock;

use astral_pluto_capi::SharedCode;

use crate::api::{self as lua, CFunction, LuaState};
use crate::handle::Lua;
use crate::host::api::{self as api, guarded};
use crate::host::client;
use crate::host::graphemes;
use crate::host::http;
use crate::host::images;
use crate::host::regex;
use crate::host::started;
use crate::host::ui;
use crate::host::{self as host, Plugin};
use crate::host::{keys, phoenix};
pub use crate::support::base64::{decode_base64, encode_base64};
use crate::support::bridge::bytes;

const PRELUDE_SOURCE: &str = include_str!("../prelude.lua");

static PRELUDE: OnceLock<Option<SharedCode>> = OnceLock::new();

unsafe extern "C" fn collect_chunk(
    _: *mut LuaState,
    data: *const c_void,
    size: usize,
    into: *mut c_void,
) -> c_int {
    let into = unsafe { &mut *into.cast::<Vec<u8>>() };

    if !data.is_null() && size > 0 {
        into.extend_from_slice(bytes(data.cast(), size));
    }

    0
}

fn compile_prelude() -> Vec<u8> {
    let state = unsafe { lua::luaL_newstate() };

    if state.is_null() {
        return Vec::new();
    }

    let mut bytecode = Vec::new();

    let loaded = unsafe {
        lua::luaL_loadbufferx(
            state,
            PRELUDE_SOURCE.as_ptr().cast(),
            PRELUDE_SOURCE.len(),
            c"=astral".as_ptr(),
            c"t".as_ptr(),
        )
    };

    if loaded == lua::OK {
        unsafe {
            lua::lua_dump(
                state,
                collect_chunk,
                (&mut bytecode as *mut Vec<u8>).cast(),
                1,
            )
        };
    }

    unsafe { lua::lua_close(state) };

    bytecode
}

pub(crate) fn prelude() -> Option<&'static SharedCode> {
    PRELUDE
        .get_or_init(|| SharedCode::load(&compile_prelude()).ok())
        .as_ref()
}

macro_rules! entries {
    ($($name:ident => $body:path),* $(,)?) => {
        $(
            unsafe extern "C" fn $name(state: *mut LuaState) -> c_int {
                unsafe { guarded(state, $body) }
            }
        )*
    };
}

entries! {
    base64_encode => api::base64_encode,
    base64_decode => api::base64_decode,
    crypto_sha256 => super::crypto::sha256_hash,
    crypto_hmac_sha256 => super::crypto::hmac_sha256,
    crypto_random_bytes => super::crypto::random_bytes,
    crypto_uuid => super::crypto::uuid,
    crypto_equal => super::crypto::equal,
    text_graphemes => graphemes::graphemes,
    text_length => graphemes::length,
    text_truncate => graphemes::truncate,
    client_app_icons => client::app_icons,
    client_set_app_icon => client::set_app_icon,
    client_set_cutout => client::set_cutout,
    client_network_recording => client::network_recording,
    client_set_network_recording => client::set_network_recording,
    client_network_requests => client::network_requests,
    client_clear_network => client::clear_network,
    client_storage => client::storage,
    phoenix_call => phoenix::call,
    phoenix_methods => phoenix::methods,
    protobuf_set_bool_path => api::protobuf_set_bool_path,
    images_prefetch => images::prefetch,
    images_pin => images::pin,
    images_unpin => images::unpin,
    images_cached => images::cached,
    images_from_png => images::from_png,
    keys_register => keys::register,
    keys_unregister => keys::unregister,
    log => ui::log,
    platform_supports => ui::platform_supports,
    mark_task => ui::mark_task,
    enter_task => started::enter_task,
    leave_task => started::leave_task,
    lazy_field => ui::lazy_field,
    closest => super::suggestions::closest,
    lazy_all => ui::lazy_all,
    register_lazy => ui::register_lazy,
    translate => ui::translate,
    translate_discord => ui::translate_discord,
    shown_string => ui::shown_string,
    shown_ending => ui::shown_ending,
    i18n_number => ui::format_number,
    i18n_date => ui::format_date,
    ui_theme => super::theme::theme,
    net_socket => super::sockets::open,
    events_tap => super::taps::tap,
    ai_available => super::ai::available,
    intents_register => super::intents::register,
    intents_unregister => super::intents::unregister,
    motion_start => super::motion::start,
    motion_stop => super::motion::stop,
    background_continue => super::background_work::continue_work,
    background_progress => super::background_work::progress,
    camera_capture => super::capture::photo,
    microphone_record => super::capture::record,
    microphone_stop => super::capture::stop_recording,
    ai_generate => super::ai::generate,
    vision_text => super::ai::vision_text,
    speech_available => super::ai::speech_available,
    speech_transcribe => super::ai::speech_transcribe,
    events_untap => super::taps::untap,
    haptics_pattern => super::haptics::pattern,
    voice_state => super::voice::state,
    voice_members => super::voice::members,
    voice_speaking => super::voice::speaking,
    voice_media => super::voice::media_state,
    worker_run => super::worker::run,
    net_send => super::sockets::send,
    net_close => super::sockets::close_socket,
    settings_switch => ui::settings_switch,
    settings_button => ui::settings_button,
    ui_composer_button => ui::ui_composer_button,
    ui_composer_in_pill => ui::ui_composer_in_pill,
    ui_composer_dock_size => ui::ui_composer_dock_size,
    ui_arrangement => ui::ui_arrangement,
    ui_arrange => ui::ui_arrange,
    settings_notice => ui::settings_notice,
    settings_choice => ui::settings_choice,
    settings_number => ui::settings_number,
    settings_text => ui::settings_text,
    settings_get => ui::settings_get,
    settings_set => ui::settings_set,
    time_after => ui::time_after,
    time_every => ui::time_every,
    time_cancel => ui::time_cancel,
    time_idle => ui::idle,
    decorate => ui::decorate,
    relabel => ui::relabel,
    motion => ui::motion,
    animate => ui::animate,
    drag => ui::drag,
    show_alert => ui::show_alert,
    confirm => ui::confirm,
    open_sheet => ui::open_sheet,
    update_sheet => ui::update_sheet,
    close_sheet => ui::close_sheet,
    show_toast => ui::show_toast,
    update_toast => ui::update_toast,
    close_toast => ui::close_toast,
    press_node => ui::press_node,
    web_inject => ui::web_inject,
    last_press => ui::last_press,
    view_node => ui::view_node,
    last_message => ui::last_message,
    media_under => ui::media_under,
    image_rewrite => ui::register_image_rewrite,
    text_transform => ui::register_text_transform,
    composer => ui::register_composer_decorator,
    message_background => ui::register_message_background,
    node_patch => ui::register_node_patch,
    listen_to_nodes => ui::listen_to_nodes,
    stop_listening_to_nodes => ui::stop_listening_to_nodes,
    hide_nodes => ui::hide_nodes,
    show_nodes => ui::show_nodes,
    node_insert => ui::register_node_insert,
    region_add => super::regions::add,
    region_update => super::regions::update,
    region_remove => super::regions::remove,
    profile_tab => ui::register_profile_tab,
    web_auth => ui::web_auth,
    cancel_web_auth => ui::cancel_web_auth,
    app_background => ui::app_background,
    style_text => ui::style_text,
    style_sheets => ui::style_sheets,
    message_action => ui::message_action,
    menu_action => ui::menu_action,
    pick_file => ui::pick_file,
    cancel_file_pick => ui::cancel_file_pick,
    release_picked_file => ui::release_picked_file,
    subscribe => ui::subscribe_event,
    bus_on => super::bus::subscribe,
    bus_off => super::bus::unsubscribe,
    bus_emit => super::bus::emit,
    plugins_expose => super::plugin_apis::expose,
    data_share => super::shared_data::share,
    data_get => super::shared_data::get,
    data_copy => super::shared_data::copy,
    plugins_use => super::plugin_apis::use_api,
    unsubscribe => ui::unsubscribe_event,
    gateway_dispatch => ui::dispatch_gateway_event,
    gateway_dispatch_many => ui::dispatch_gateway_events,
    gateway_resend => ui::resend_gateway_presence,
    gateway_send => ui::send_gateway_frame,
    register_command => ui::register_command,
    unregister_command => ui::unregister_command,
    execute_command => ui::execute_command,
    list_commands => ui::list_commands,
    pick_date => ui::pick_date,
    edit_media => ui::edit_media,
    share_file => ui::share_file,
    render_image => ui::render_image,
    convert_image => ui::convert_image,
    image_pixels => ui::image_pixels,
    outgoing_transform => ui::register_outgoing_transform,
    set_message_text => ui::set_message_text,
    get_message_text => ui::get_message_text,
    send_local => ui::send_local_message,
    edit_local => ui::edit_local_message,
    delete_local => ui::delete_local_message,
    media_save => ui::register_media_save_handler,
    picked_media => ui::picked_media,
    picked_video_url => ui::picked_video_url,
    offer_pick => ui::offer_pick,
    network_request => ui::network_request,
    network_cancel => ui::cancel_network_request,
    network_stream => ui::network_stream,
    intercept => http::register_intercept,
    release_held => http::release_held,
    respond_held => http::respond_held,
    discord_request => ui::discord_request,
    override_setting => ui::override_setting,
    clear_setting => ui::clear_setting,
    require => ui::require,
    regex_new => regex::new,
    regex_match => regex::match_text,
    regex_search => regex::search,
    regex_replace => regex::replace,
    regex_substitute => regex::substitute_text,
}

fn function(lua: &mut Lua, plugin: *mut Plugin, name: &str, body: CFunction) {
    lua.push_host_function(plugin, body);
    lua.set_field(-2, name);
}

fn group(lua: &mut Lua, plugin: *mut Plugin, name: &str, entries: &[(&str, CFunction)]) {
    lua.new_table();

    for (field, body) in entries {
        function(lua, plugin, field, *body);
    }

    lua.set_field(-2, name);
}

const PERMISSIONS: [(&str, i64); 14] = [
    ("KICK_MEMBERS", 1 << 1),
    ("BAN_MEMBERS", 1 << 2),
    ("ADMINISTRATOR", 1 << 3),
    ("MANAGE_CHANNELS", 1 << 4),
    ("MANAGE_GUILD", 1 << 5),
    ("MANAGE_MESSAGES", 1 << 13),
    ("EMBED_LINKS", 1 << 14),
    ("MUTE_MEMBERS", 1 << 22),
    ("DEAFEN_MEMBERS", 1 << 23),
    ("MOVE_MEMBERS", 1 << 24),
    ("MANAGE_ROLES", 1 << 28),
    ("MANAGE_WEBHOOKS", 1 << 29),
    ("MANAGE_THREADS", 1 << 34),
    ("MODERATE_MEMBERS", 1 << 40),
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
    function(lua, plugin, "log", log);
    function(lua, plugin, "platform_supports", platform_supports);
    function(lua, plugin, "mark_task", mark_task);
    function(lua, plugin, "enter_task", enter_task);
    function(lua, plugin, "leave_task", leave_task);
    function(lua, plugin, "lazy_field", lazy_field);
    function(lua, plugin, "closest", closest);
    function(lua, plugin, "shown_string", shown_string);
    function(lua, plugin, "shown_ending", shown_ending);
    function(lua, plugin, "lazy_all", lazy_all);
    function(lua, plugin, "register_lazy", register_lazy);
    lua.push_str(&identity.identifier);
    lua.set_field(-2, "id");
    lua.push_str(&crate::host::older::api_version().to_string());
    lua.set_field(-2, "api");
    group(lua, plugin, "haptics", &[("pattern", haptics_pattern)]);
    group(
        lua,
        plugin,
        "voice",
        &[
            ("state", voice_state),
            ("members", voice_members),
            ("speaking", voice_speaking),
            ("media", voice_media),
        ],
    );
    group(lua, plugin, "worker", &[("run", worker_run)]);
    group(
        lua,
        plugin,
        "settings",
        &[
            ("switch", settings_switch),
            ("button", settings_button),
            ("notice", settings_notice),
            ("choice", settings_choice),
            ("number", settings_number),
            ("text", settings_text),
            ("get", settings_get),
            ("set", settings_set),
        ],
    );
    lua.new_table();
    function(lua, plugin, "t", translate);
    function(lua, plugin, "discord", translate_discord);
    function(lua, plugin, "number", i18n_number);
    function(lua, plugin, "date", i18n_date);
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
            ("speak", api::astral_lua_audio_speak),
            ("play", api::astral_lua_audio_play),
            ("stop", api::astral_lua_audio_stop),
            ("stream", api::astral_lua_audio_stream),
        ],
    );
    group(
        lua,
        plugin,
        "time",
        &[
            ("now_ms", api::astral_lua_time_now_ms),
            ("after", time_after),
            ("every", time_every),
            ("cancel", time_cancel),
            ("idle", time_idle),
            ("iso", api::astral_lua_time_iso),
        ],
    );
    group(
        lua,
        plugin,
        "base64",
        &[("encode", base64_encode), ("decode", base64_decode)],
    );
    group(
        lua,
        plugin,
        "crypto",
        &[
            ("sha256", crypto_sha256),
            ("hmac_sha256", crypto_hmac_sha256),
            ("random_bytes", crypto_random_bytes),
            ("uuid", crypto_uuid),
            ("equal", crypto_equal),
        ],
    );
    group(
        lua,
        plugin,
        "device",
        &[("silent_mode", api::astral_lua_device_silent_mode)],
    );
    group(
        lua,
        plugin,
        "text",
        &[
            ("graphemes", text_graphemes),
            ("length", text_length),
            ("truncate", text_truncate),
        ],
    );
    group(
        lua,
        plugin,
        "secrets",
        &[
            ("get", api::astral_lua_secrets_get),
            ("set", api::astral_lua_secrets_set),
            ("delete", api::astral_lua_secrets_delete),
        ],
    );
    group(
        lua,
        plugin,
        "images",
        &[
            ("prefetch", images_prefetch),
            ("pin", images_pin),
            ("unpin", images_unpin),
            ("cached", images_cached),
            ("from_png", images_from_png),
        ],
    );
    group(
        lua,
        plugin,
        "protobuf",
        &[("set_bool_path", protobuf_set_bool_path)],
    );
    group(
        lua,
        plugin,
        "ui",
        &[
            ("decorate", decorate),
            ("relabel", relabel),
            ("motion", motion),
            ("animate", animate),
            ("drag", drag),
            ("alert", show_alert),
            ("confirm", confirm),
            ("pick_date", pick_date),
            ("sheet", open_sheet),
            ("sheet_update", update_sheet),
            ("sheet_close", close_sheet),
            ("toast_show", show_toast),
            ("toast_update", update_toast),
            ("toast_close", close_toast),
            ("tooltip", api::astral_lua_ui_tooltip),
            ("copy", api::astral_lua_ui_copy),
            ("copy_image", api::astral_lua_ui_copy_image),
            ("paste", api::astral_lua_ui_paste),
            ("open", api::astral_lua_ui_open),
            ("open_channel", api::astral_lua_ui_open_channel),
            ("open_settings", api::astral_lua_ui_open_settings),
            ("scroll_to", api::astral_lua_ui_scroll_to),
            ("focus_composer", api::astral_lua_ui_focus_composer),
            ("dismiss", api::astral_lua_ui_dismiss),
            ("picture_in_picture", api::astral_lua_ui_picture_in_picture),
            ("press", press_node),
            ("last_press", last_press),
            ("node", view_node),
            ("last_message", last_message),
            ("media_under", media_under),
            ("insert_text", api::astral_lua_ui_insert_text),
            ("refresh", api::astral_lua_ui_refresh),
            ("composer_text", api::astral_lua_ui_composer_text),
            ("register_composer_button", ui_composer_button),
            ("composer_in_pill", ui_composer_in_pill),
            ("composer_dock_size", ui_composer_dock_size),
            ("arrangement", ui_arrangement),
            ("arrange", ui_arrange),
            ("can_send_staged", api::astral_lua_ui_can_send_staged),
            ("composer_replying", api::astral_lua_ui_composer_replying),
            ("image_rewrite", image_rewrite),
            ("text_transform", text_transform),
            ("notify", api::astral_lua_ui_notify),
            ("composer", composer),
            ("message_background", message_background),
            ("patch", node_patch),
            ("on", listen_to_nodes),
            ("off", stop_listening_to_nodes),
            ("hide", hide_nodes),
            ("show", show_nodes),
            ("insert", node_insert),
            ("region_mount", region_add),
            ("region_update", region_update),
            ("region_remove", region_remove),
            ("profile_tab", profile_tab),
            ("haptic", api::astral_lua_ui_haptic),
            ("announce", api::astral_lua_ui_announce),
            ("keep_awake", api::astral_lua_ui_keep_awake),
            ("privacy_screen", api::astral_lua_ui_privacy_screen),
            ("share", api::astral_lua_ui_share),
            ("share_file", share_file),
            ("text_width", api::astral_lua_ui_text_width),
            ("screen", api::astral_lua_ui_screen),
            ("web_auth", web_auth),
            ("cancel_web_auth", cancel_web_auth),
            ("app_background", app_background),
            ("style_text", style_text),
            ("style_sheets", style_sheets),
            ("message_action", message_action),
            ("menu_action", menu_action),
            ("theme", ui_theme),
        ],
    );
    group(
        lua,
        plugin,
        "files",
        &[
            ("pick", pick_file),
            ("cancel", cancel_file_pick),
            ("release", release_picked_file),
            ("write", api::astral_lua_files_write),
            ("read", api::astral_lua_files_read),
            ("remove", api::astral_lua_files_remove),
            ("list", api::astral_lua_files_list),
            ("info", api::astral_lua_files_info),
            ("usage", api::astral_lua_files_usage),
        ],
    );
    group(
        lua,
        plugin,
        "db",
        &[
            ("query", api::astral_lua_db_query),
            ("exec", api::astral_lua_db_exec),
        ],
    );
    group(
        lua,
        plugin,
        "events",
        &[
            ("on", subscribe),
            ("off", unsubscribe),
            ("tap", events_tap),
            ("untap", events_untap),
        ],
    );
    group(
        lua,
        plugin,
        "ai",
        &[("available", ai_available), ("generate", ai_generate)],
    );
    group(lua, plugin, "vision", &[("text", vision_text)]);
    group(
        lua,
        plugin,
        "motion",
        &[("start", motion_start), ("stop", motion_stop)],
    );
    group(lua, plugin, "camera", &[("capture", camera_capture)]);
    group(
        lua,
        plugin,
        "microphone",
        &[("record", microphone_record), ("stop", microphone_stop)],
    );
    group(
        lua,
        plugin,
        "intents",
        &[
            ("register", intents_register),
            ("unregister", intents_unregister),
        ],
    );
    group(
        lua,
        plugin,
        "speech",
        &[
            ("available", speech_available),
            ("transcribe", speech_transcribe),
        ],
    );
    group(
        lua,
        plugin,
        "bus",
        &[("on", bus_on), ("off", bus_off), ("emit", bus_emit)],
    );
    group(
        lua,
        plugin,
        "plugins",
        &[("expose", plugins_expose), ("use", plugins_use)],
    );
    group(
        lua,
        plugin,
        "data",
        &[
            ("share", data_share),
            ("get", data_get),
            ("copy", data_copy),
        ],
    );
    group(
        lua,
        plugin,
        "gateway",
        &[
            ("dispatch", gateway_dispatch),
            ("dispatch_many", gateway_dispatch_many),
            ("resend_presence", gateway_resend),
            ("send", gateway_send),
        ],
    );
    group(
        lua,
        plugin,
        "commands",
        &[
            ("register", register_command),
            ("unregister", unregister_command),
            ("execute", execute_command),
            ("list", list_commands),
        ],
    );
    group(
        lua,
        plugin,
        "image",
        &[
            ("render", render_image),
            ("measure", api::astral_lua_image_measure),
            ("convert", convert_image),
            ("pixels", image_pixels),
        ],
    );
    group(lua, plugin, "web", &[("inject", web_inject)]);
    group(
        lua,
        plugin,
        "background",
        &[
            ("keep_alive", api::astral_lua_background_keep_alive),
            ("continue", background_continue),
            ("progress", background_progress),
            ("hold", api::astral_lua_background_hold),
            ("release", api::astral_lua_background_release),
            (
                "push_registered",
                api::astral_lua_background_push_registered,
            ),
        ],
    );
    group(
        lua,
        plugin,
        "diagnostics",
        &[
            ("environment", api::astral_lua_diagnostics_environment),
            ("archive", api::astral_lua_diagnostics_archive),
            ("pack", api::astral_lua_diagnostics_pack),
        ],
    );
    group(
        lua,
        plugin,
        "client",
        &[
            ("app_icons", client_app_icons),
            ("set_app_icon", client_set_app_icon),
            ("set_cutout", client_set_cutout),
            ("network_recording", client_network_recording),
            ("set_network_recording", client_set_network_recording),
            ("network_requests", client_network_requests),
            ("clear_network", client_clear_network),
            ("storage", client_storage),
        ],
    );
    group(
        lua,
        plugin,
        "phoenix",
        &[("call", phoenix_call), ("methods", phoenix_methods)],
    );
    group(
        lua,
        plugin,
        "keys",
        &[("register", keys_register), ("unregister", keys_unregister)],
    );
    group(
        lua,
        plugin,
        "code",
        &[("highlight", api::astral_lua_code_highlight)],
    );
    group(
        lua,
        plugin,
        "json",
        &[
            ("decode", api::astral_lua_json_decode),
            ("encode", api::astral_lua_json_encode),
            ("array", api::astral_lua_json_array),
        ],
    );
    group(
        lua,
        plugin,
        "toml",
        &[
            ("decode", api::astral_lua_toml_decode),
            ("encode", api::astral_lua_toml_encode),
        ],
    );
    group(
        lua,
        plugin,
        "messages",
        &[
            ("transform", outgoing_transform),
            ("search", api::astral_lua_messages_search),
            ("set_text", set_message_text),
            ("get_text", get_message_text),
            ("send_local", send_local),
            ("edit_local", edit_local),
            ("delete_local", delete_local),
        ],
    );
    group(
        lua,
        plugin,
        "media",
        &[
            ("on_save", media_save),
            ("picked", picked_media),
            ("picked_url", picked_video_url),
            ("offer_pick", offer_pick),
            ("set_audio_rate", api::astral_lua_media_set_audio_rate),
            ("edit", edit_media),
        ],
    );
    lua.new_table();
    function(lua, plugin, "request", network_request);
    function(lua, plugin, "stream", network_stream);
    function(lua, plugin, "intercept", intercept);
    function(lua, plugin, "release", release_held);
    function(lua, plugin, "respond", respond_held);
    lua.push_str(http::HOLD_REQUEST);
    lua.set_field(-2, "HOLD");
    function(lua, plugin, "cancel", network_cancel);
    function(lua, plugin, "socket", net_socket);
    function(lua, plugin, "send", net_send);
    function(lua, plugin, "close", net_close);
    lua.set_field(-2, "net");
    lua.new_table();
    function(lua, plugin, "get", api::astral_lua_storage_get);
    function(lua, plugin, "set", api::astral_lua_storage_set);
    function(lua, plugin, "remove", api::astral_lua_storage_remove);
    function(lua, plugin, "keys", api::astral_lua_storage_keys);
    group(
        lua,
        plugin,
        "account",
        &[
            ("get", api::astral_lua_account_storage_get),
            ("set", api::astral_lua_account_storage_set),
            ("remove", api::astral_lua_account_storage_remove),
            ("keys", api::astral_lua_account_storage_keys),
        ],
    );
    lua.set_field(-2, "storage");
    lua.new_table();

    for (name, body) in [
        ("guild", api::astral_lua_discord_guild as CFunction),
        ("guilds", api::astral_lua_discord_guilds),
        ("emoji", api::astral_lua_discord_emoji),
        ("sticker", api::astral_lua_discord_sticker),
        ("emoji_named", api::astral_lua_discord_emoji_named),
        ("me", api::astral_lua_discord_me),
        ("member", api::astral_lua_discord_member),
        ("channel_guild", api::astral_lua_discord_channel_guild),
        ("permissions", api::astral_lua_discord_permissions),
        ("message", api::astral_lua_discord_message),
        ("raw_message", api::astral_lua_discord_raw_message),
        ("request", discord_request),
        ("override_setting", override_setting),
        ("clear_setting", clear_setting),
        ("user", api::astral_lua_discord_user),
        ("nickname", api::astral_lua_discord_nickname),
        ("relationship", api::astral_lua_discord_relationship),
        ("ignored", api::astral_lua_discord_ignored),
        ("muted", api::astral_lua_discord_muted),
        ("read_state", api::astral_lua_discord_read_state),
        ("stored", api::astral_lua_discord_stored),
        ("stored_scan", api::astral_lua_discord_stored_scan),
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
    lua.set_global(c"print");
    lua.set_global(c"astral");
    install_regex(lua, plugin);
}

fn install_regex(lua: &mut Lua, plugin: *mut Plugin) {
    lua.new_table();

    for (name, body) in [
        ("new", regex_new as CFunction),
        ("match", regex_match),
        ("search", regex_search),
        ("replace", regex_replace),
        ("substitute", regex_substitute),
    ] {
        function(lua, plugin, name, body);
    }

    lua.push_value(-1);
    lua.set_field(-2, "__index");
    lua.push_value(-1);
    lua.set_field(lua::REGISTRYINDEX, regex::REGISTRY_KEY);
    lua.set_global(c"regex");
}

pub(crate) fn install_require(lua: &mut Lua, plugin: *mut Plugin) {
    lua.new_table();
    lua.set_field(lua::REGISTRYINDEX, "astral.loaded");
    lua.push_host_function(plugin, require);
    lua.set_global(c"require");

    let _ = host::no_reference();
}
