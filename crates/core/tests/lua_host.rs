use crate::support;

use core::ffi::{CStr, c_char};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use astral_core::lua::api::Mode;
use astral_core::lua::handle::OwnedLua;
use astral_core::lua::host::http::{HttpRequest, HttpResponse};
use astral_core::lua::host::{self as lua_host, events, hooks, http, nodes, ui, worker};
use astral_core::support::enums::BackgroundWork;
use astral_core::support::sqlite_api::{self as sqlite, Database};

use astral_core::wire::abi::{
    AstralLabelContext, AstralNodePatch, AstralPatchTarget, LABEL_AUTHOR, LABEL_TIMESTAMP,
    PATCH_BACKGROUND, PATCH_HIDDEN, PATCH_PADDING, PATCH_RADIUS, PATCH_REVERSE, PATCH_SIZE_SCALE,
};

use astral_core::wire::decorate::{
    AstralDecorationContext, AstralMessageBackgroundContext, AstralMessageBackgroundStyle,
    AstralTag,
};

use astral_core::wire::insert::{
    AstralInsertNode, INSERT_CAPACITY, INSERT_FOLLOW_SURFACE, INSERT_FOLLOW_TEXT, INSERT_IMAGE,
    INSERT_INPUT, INSERT_MOTION, INSERT_NATIVE, INSERT_SLIDER, INSERT_TEXT,
};

use astral_core::wire::message_menu::AstralMenuEntry;
use serde_json::{Value, json};

use support::{
    developer_settings, eval, on, recorded, recorder, start_host, start_host_with_languages,
    stop_host, write,
};

const INSERT_VIEW: i32 = 2;
const INSERT_ROW: u32 = 1 << 8;
const FILE_LIMIT: usize = 1 << 20;
const COMPOSER_LIMIT: usize = 8193;
const HOLD_ATTEMPTS: usize = 200;
const HOLD_POLL: std::time::Duration = std::time::Duration::from_millis(10);

static TURN: Mutex<()> = Mutex::new(());

/// All tests of one process share the host, so only one of them may use it.
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn scenario(name: &str) -> (MutexGuard<'static, ()>, PathBuf) {
    let turn = turn();
    support::stop_host();
    support::reset_pages();
    astral_core::wire::children::wire_reset_child_lists();

    (turn, support::work(&format!("lua-host-{name}")))
}

fn plugin(root: &Path, folder: &str, manifest: &str, main: &str) {
    write(
        &root.join("plugins").join(folder).join("manifest.toml"),
        manifest,
    );
    write(&root.join("plugins").join(folder).join("main.lua"), main);
}

fn manifest(identifier: &str, permissions: &[&str]) -> String {
    let permissions: Vec<String> = permissions
        .iter()
        .map(|permission| format!("'{permission}'"))
        .collect();
    format!(
        "id = '{identifier}'\nname = '{identifier}'\nversion = '1.0'\nmain = 'main.lua'\npermissions = [{}]\n",
        permissions.join(", ")
    )
}

fn c_text(text: &[c_char]) -> String {
    unsafe { CStr::from_ptr(text.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn number(text: &str) -> u64 {
    text.parse()
        .unwrap_or_else(|_| panic!("not a request id: {text}"))
}

fn last<T: Clone>(record: &Arc<Mutex<Vec<T>>>) -> Option<T> {
    recorded(record).last().cloned()
}

fn push<T: Send + 'static>(record: &Arc<Mutex<Vec<T>>>, value: T) {
    record
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(value);
}

#[test]
fn network_requests() {
    let (_turn, work) = &scenario("network_requests");
    let root = work.join("network-host");
    plugin(
        &root,
        "network",
        &manifest(
            "astral.network-test",
            &["network", "storage", "discord.api"],
        ),
        "local request = astral.net.request({ url = 'https://example.com/api', method = 'patch', timeout_ms = 30000, headers = { accept = 'application/json' }, body = 'request body' }, function(response) astral.storage.set('response', response) end)\nastral.storage.set('initial', request)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.network-restricted", &["storage"]),
        "return true",
    );
    let (submitted, cancelled) = (recorder::<(u64, Value)>(), recorder::<u64>());
    let record = submitted.clone();
    on("networkRequest", move |arguments| {
        push(
            &record,
            (arguments[0].as_u64().unwrap_or(0), arguments[1].clone()),
        );
        Value::Null
    });
    let record = cancelled.clone();
    on("cancelNetworkRequest", move |arguments| {
        push(&record, arguments[0].as_u64().unwrap_or(0));
        Value::Null
    });
    let discord = recorder::<(u64, Value)>();
    let record = discord.clone();
    on("discordRequest", move |arguments| {
        push(
            &record,
            (arguments[0].as_u64().unwrap_or(0), arguments[1].clone()),
        );
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);
    let (first, options) = last(&submitted).expect("submitted");
    assert!(first > 0);
    assert_eq!(
        (options["method"].as_str(), options["timeout_ms"].as_i64()),
        (Some("PATCH"), Some(30_000))
    );
    assert_eq!(
        (
            options["body"].as_str(),
            options["headers"]["accept"].as_str()
        ),
        (Some("request body"), Some("application/json"))
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "return astral.storage.get('initial')"
        ),
        first.to_string()
    );
    lua_host::complete_network_request(
        first,
        &json!({"status": 201, "ok": true, "url": "https://example.com/api", "headers": {"content-type": "application/json"}, "body": r#"{"result":{"translatedText":"complete"}}"#}),
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "return astral.storage.get('response').json.result.translatedText"
        ),
        "complete"
    );
    let streamed = recorder::<(u64, Value)>();
    let record = streamed.clone();
    on("networkStream", move |arguments| {
        push(
            &record,
            (arguments[0].as_u64().unwrap_or(0), arguments[1].clone()),
        );
        Value::Null
    });
    let stream = number(&eval(
        "astral.network-test",
        "return astral.net.stream({ url = 'https://example.com/events' }, function(message) local seen = astral.storage.get('stream', '') astral.storage.set('stream', seen .. (message.event or ('done' .. message.status)) .. ':' .. (message.data or '') .. ';') end)",
    ));
    assert_eq!(
        last(&streamed).map(|(id, options)| (id, options["url"].clone())),
        Some((stream, json!("https://example.com/events")))
    );
    lua_host::network_stream_event(stream, &json!({"event": "delta", "data": "a", "id": "1"}));
    lua_host::network_stream_event(stream, &json!({"event": "message", "data": "b", "id": "2"}));
    lua_host::complete_network_request(stream, &json!({"status": 200, "ok": true, "body": ""}));
    lua_host::network_stream_event(stream, &json!({"event": "late", "data": "c", "id": "3"}));
    assert_eq!(
        eval("astral.network-test", "return astral.storage.get('stream')"),
        "delta:a;message:b;done200:;"
    );
    let invalid = number(&eval(
        "astral.network-test",
        "return astral.net.request({ url = 'https://example.com/invalid-json' }, function(response) astral.storage.set('invalid_json', response.json) end)",
    ));
    lua_host::complete_network_request(
        invalid,
        &json!({"status": 200, "ok": true, "body": "not json"}),
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "return astral.storage.get('invalid_json') == nil"
        ),
        "true"
    );
    let cancelled_request = number(&eval(
        "astral.network-test",
        "return astral.net.request({ url = 'https://example.com/cancel' }, function() astral.storage.set('cancelled_callback', true) end)",
    ));
    assert_eq!(
        eval(
            "astral.network-test",
            &format!("return astral.net.cancel({cancelled_request})")
        ),
        "true"
    );
    assert_eq!(last(&cancelled), Some(cancelled_request));
    lua_host::complete_network_request(
        cancelled_request,
        &json!({"status": 200, "ok": true, "body": "ignored"}),
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "return astral.storage.get('cancelled_callback') == nil"
        ),
        "true"
    );
    let before = recorded(&submitted).len();
    assert_eq!(
        eval(
            "astral.network-test",
            "local ok = pcall(function() astral.net.request({ url = 'http://example.com' }, function() end) end); return ok"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.network-restricted",
            "local ok = pcall(function() astral.net.request({ url = 'https://example.com' }, function() end) end); return ok"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local ok = pcall(function() astral.net.request({ url = 'https://discord.com/api/v9/users/@me' }, function() end) end); return ok"
        ),
        "false"
    );
    assert_eq!(recorded(&submitted).len(), before);
    let edit = number(&eval(
        "astral.network-test",
        "return astral.discord.request({ method = 'patch', path = '/channels/1/messages/2', body = { flags = 4 } }, function(response) astral.storage.set('edited', response.status) end)",
    ));
    let (sent, options) = last(&discord).expect("discord request");
    assert_eq!(sent, edit);
    assert_eq!(
        (
            options["method"].as_str(),
            options["path"].as_str(),
            options["body"].as_str()
        ),
        (
            Some("PATCH"),
            Some("/channels/1/messages/2"),
            Some(r#"{"flags":4}"#)
        )
    );
    lua_host::complete_network_request(edit, &json!({"status": 200, "ok": true, "body": "{}"}));
    assert_eq!(
        eval("astral.network-test", "return astral.storage.get('edited')"),
        "200"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local saved = astral.files.write('cache.bin', '\\0\\1abc') local back = astral.files.read('cache.bin') local listed = astral.files.list() local bad = pcall(astral.files.write, '../x', 'y') return tostring(saved) .. #back .. listed[1].name .. listed[1].size .. astral.files.usage().used .. tostring(bad)"
        ),
        "true5cache.bin55false"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local info = astral.files.info('cache.bin') return info.name .. info.size .. tostring(info.modified > 1700000000000) .. tostring(astral.files.info('missing.bin'))"
        ),
        "cache.bin5truenil"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local ok = pcall(function() astral.discord.request({ path = 'https://evil.example/x' }, function() end) end); return ok"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local login = pcall(astral.discord.request, { method = 'POST', path = '/auth/login', body = {} }, function() end) local password = pcall(astral.discord.request, { method = 'PATCH', path = '/users/@me', body = { password = 'x' } }, function() end) return tostring(login) .. tostring(password)"
        ),
        "falsefalse"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "local assets = pcall(astral.discord.request, { path = '/oauth2/applications/1234/assets' }, function() end) local token = pcall(astral.discord.request, { method = 'POST', path = '/oauth2/applications/1234/assets' }, function() end) local other = pcall(astral.discord.request, { path = '/oauth2/tokens' }, function() end) return tostring(assets) .. tostring(token) .. tostring(other)"
        ),
        "truefalsefalse"
    );
    assert_eq!(
        eval(
            "astral.network-test",
            "return tostring(astral.supports('time.idle')) .. tostring(astral.supports('astral.time.nope')) .. tostring(astral.supports('Event.MessageCreate')) .. tostring(astral.supports('Event.Nope')) .. tostring(astral.supports('discord.request')) .. tostring(astral.platform_supports)"
        ),
        "truefalsetruefalsetruenil"
    );
    let stopped = number(&eval(
        "astral.network-test",
        "return astral.net.request({ url = 'https://example.com/stop' }, function() astral.storage.set('stopped_callback', true) end)",
    ));
    stop_host();
    assert_eq!(last(&cancelled), Some(stopped));
    lua_host::complete_network_request(
        stopped,
        &json!({"status": 200, "ok": true, "body": "ignored"}),
    );
}

#[test]
fn plugin_renames() {
    let (_turn, work) = &scenario("plugin_renames");
    let root = work.join("plugin-renames");
    plugin(
        &root,
        "old",
        &manifest("astral.rename-old", &["storage"]),
        "astral.storage.set('history', { 'kept' })\n",
    );
    plugin(
        &root,
        "new",
        &manifest("astral.rename-new", &["storage"]),
        "",
    );
    let handle = support::developer_settings(&root);
    support::set_setting(
        handle,
        "plugins",
        "astral.rename-old.setting.color",
        json!("red"),
    );
    start_host(&root, handle, None);
    lua_host::copy_plugin_state("astral.rename-old", "astral.rename-new");
    assert_eq!(
        eval(
            "astral.rename-new",
            "return astral.storage.get('history')[1]"
        ),
        "kept"
    );
    assert_eq!(
        lua_host::stored("astral.rename-new.setting.color"),
        Some(json!("red"))
    );
    lua_host::forget_plugin_state("astral.rename-old");
    assert_eq!(lua_host::stored("astral.rename-old.setting.color"), None);
    assert_eq!(
        lua_host::stored("astral.rename-new.setting.color"),
        Some(json!("red"))
    );
    stop_host();
}

fn detailed_strike(text: &[u8]) -> Vec<u8> {
    let strike = astral_core::wire::properties::current().strike;
    let color = astral_core::wire::properties::current().color;
    let mut span = text_span(text, 2);
    span.extend_from_slice(&strike.to_ne_bytes());
    span.push(8);
    span.extend_from_slice(&1u32.to_ne_bytes());
    span.extend_from_slice(&color.to_ne_bytes());
    span.push(4);
    span.extend_from_slice(&0xFF11_2233_i64.to_ne_bytes());
    span
}

fn text_span(text: &[u8], entries: u32) -> Vec<u8> {
    let mut span = vec![8];
    span.extend_from_slice(&entries.to_ne_bytes());
    span.extend_from_slice(&astral_core::wire::properties::current().text.to_ne_bytes());
    span.push(6);
    span.extend_from_slice(&u32::try_from(text.len()).expect("a length").to_ne_bytes());
    span.extend_from_slice(text);
    span
}

fn span_list(spans: &[Vec<u8>]) -> Vec<u8> {
    let mut list = vec![7];
    list.extend_from_slice(&u32::try_from(spans.len()).expect("a count").to_ne_bytes());
    list.extend(spans.iter().flatten());
    list
}

fn transformed(spans: &[u8]) -> Option<Vec<u8>> {
    let mut bytes = core::ptr::null_mut();
    let mut length = 0;

    let changed = unsafe {
        astral_core::lua::host::spans::astral_lua_span_transform(
            300_000_000_000_000_001,
            spans.as_ptr(),
            spans.len(),
            &raw mut bytes,
            &raw mut length,
        )
    };

    (changed == 1).then(|| unsafe { core::slice::from_raw_parts(bytes, length) }.to_vec())
}

#[test]
fn crossed_out_text_follows_the_form_discord_uses() {
    let (_turn, work) = &scenario("crossed_out_text_follows_the_form_discord_uses");
    let root = work.join("strike-host");
    plugin(
        &root,
        "striker",
        &manifest("astral.striker", &["ui.text"]),
        "astral.ui.text_transform(function(spans)\n  if spans[1].text == 'plain' then return { { text = 'plain', strike = true } } end\n  if spans[1].text == 'clear' then return { { text = 'clear', strike = false } } end\n  if spans[1].strike ~= true then error('not crossed out') end\n  return spans\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let strike = astral_core::wire::properties::current().strike;
    let mut flagged = text_span(b"plain", 2);
    flagged.extend_from_slice(&strike.to_ne_bytes());
    flagged.push(2);
    let plain = span_list(&[text_span(b"plain", 1)]);
    assert_eq!(transformed(&plain), Some(span_list(&[flagged])));

    assert_eq!(transformed(&span_list(&[detailed_strike(b"old")])), None);
    assert_eq!(
        transformed(&plain),
        Some(span_list(&[detailed_strike(b"plain")]))
    );
    assert_eq!(
        transformed(&span_list(&[detailed_strike(b"clear")])),
        Some(span_list(&[text_span(b"clear", 1)]))
    );
    stop_host();
}

#[test]
fn outgoing_message_transforms() {
    let (_turn, work) = &scenario("outgoing_message_transforms");
    let root = work.join("message-transform-host");
    plugin(
        &root,
        "first",
        &manifest(
            "astral.transform-first",
            &["discord.messages.send", "storage"],
        ),
        "astral.messages.transform(function(content, context)\n  astral.storage.set('context', {channel = context.channel_id, operation = context.operation})\n  if context.channel_id == '100' then return content:gsub('foo', 'bar') end\nend)\n",
    );
    plugin(
        &root,
        "second",
        &manifest("astral.transform-second", &["discord.messages.send"]),
        "astral.messages.transform(function(content) return content .. '!' end)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.transform-restricted", &["storage"]),
        "local ok = pcall(function() astral.messages.transform(function(content) return content end) end)\nastral.storage.set('allowed', ok)\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(events::has_outgoing_message_transforms());
    assert_eq!(
        events::transform_outgoing_message("100", "create", "foo message").as_deref(),
        Some("bar message!")
    );
    assert_eq!(
        eval(
            "astral.transform-first",
            "return astral.storage.get('context').channel .. ':' .. astral.storage.get('context').operation"
        ),
        "100:create"
    );
    assert_eq!(
        events::transform_outgoing_message("200", "edit", "foo message").as_deref(),
        Some("foo message!")
    );
    assert_eq!(
        eval(
            "astral.transform-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    lua_host::set_enabled("astral.transform-first", false);
    assert_eq!(
        events::transform_outgoing_message("100", "create", "foo message").as_deref(),
        Some("foo message!")
    );
    stop_host();
    assert!(!events::has_outgoing_message_transforms());
}

#[test]
fn transform_conflicts() {
    let (_turn, work) = &scenario("transform_conflicts");
    let root = work.join("transform-conflict-host");
    plugin(
        &root,
        "a-change",
        &manifest("astral.transform-change", &["discord.messages.send"]),
        "astral.messages.transform(function(content) return (content:gsub('foo', 'bar')) end)\n",
    );
    plugin(
        &root,
        "b-undo",
        &manifest("astral.transform-undo", &["discord.messages.send"]),
        "astral.messages.transform(function(content) return (content:gsub('bar', 'foo')) end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        events::transform_outgoing_message("100", "create", "foo message").as_deref(),
        Some("foo message")
    );
    let listed = lua_host::plugin_list();
    let change = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|plugin| plugin["id"] == "astral.transform-change")
        .unwrap();
    assert_eq!(change["conflicts"][0]["id"], "astral.transform-undo");
    assert_eq!(change["conflicts"][0]["on"][0], "message.transform");
    stop_host();
}

fn resolved_media_save(url: &str) -> events::MediaSaveChoice {
    let (sender, receiver) = std::sync::mpsc::channel();
    events::resolve_media_save(
        events::MediaSave {
            url: url.to_owned(),
            kind: astral_core::lua::enums::MediaKind::default(),
            channel_id: String::new(),
            message_id: String::new(),
        },
        Box::new(move |choice| {
            let _ = sender.send(choice);
        }),
    );
    receiver
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or_default()
}

#[test]
fn media_save_albums() {
    let (_turn, work) = &scenario("media_save_albums");
    let root = work.join("media-save-host");
    plugin(
        &root,
        "a-replace",
        &manifest("astral.save-replace", &["media.save"]),
        "astral.media.on_save(function(save, reply) if save.url:find('swap') then reply('https://cdn.discordapp.com/b.png') else reply(nil) end end)\n",
    );
    plugin(
        &root,
        "b-album",
        &manifest("astral.save-album", &["media.save"]),
        "astral.media.on_save(function(save, reply) reply(nil, {album = ' Discord/Saves '}) end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let kept = resolved_media_save("https://cdn.discordapp.com/a.png");
    assert_eq!(kept.url, None);
    assert_eq!(kept.album.as_deref(), Some("Discord_Saves"));
    let swapped = resolved_media_save("https://cdn.discordapp.com/swap.png");
    assert_eq!(
        swapped.url.as_deref(),
        Some("https://cdn.discordapp.com/b.png")
    );
    assert_eq!(swapped.album.as_deref(), Some("Discord_Saves"));
    stop_host();
}

#[test]
fn composer_styles() {
    let (_turn, work) = &scenario("composer_styles");
    let root = work.join("composer-format-host");
    plugin(
        &root,
        "formatter",
        &manifest("astral.composer-test", &["ui.composer"]),
        "astral.ui.composer(function(text)\n  return {{start = 1, length = 2, style = 'bold'}, {start = 2, length = 1, style = 'italic'}, {start = 1, length = #text, style = 'spoiler'}, {start = 3, length = 1, style = 'underline'}, {start = 1, length = 1, style = 'unknown'}, {start = 3, length = 1, style = 'image', image = 'https://cdn.discordapp.com/emojis/1.png'}, {start = 3, length = 1, style = 'image', image = 'https://example.com/1.png'}}\nend)\nastral.events.on(astral.Event.StickerPick, function(pick) if astral.state.fail_sticker then error('picker fixture') end; astral.state.last_sticker = pick.channel_id .. ':' .. pick.sticker_id; return true end)\nastral.events.on(astral.Event.EmojiPick, function(pick) astral.state.last_emoji = pick.emoji_id or pick.emoji; return pick.emoji_id ~= nil end)\nastral.events.on(astral.Event.ComposerChange, function(change) astral.state.last_change = change.channel_id .. ':' .. change.text end)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.composer-restricted", &["storage"]),
        "local ok = pcall(function() astral.ui.composer(function() return {} end) end)\nastral.storage.set('allowed', ok)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let styles = events::composer_styles("éx".as_bytes());
    assert_eq!(
        styles,
        json!([
            {"start": 1, "length": 2, "from": 0, "to": 1, "style": "bold"},
            {"start": 1, "length": 3, "from": 0, "to": 2, "style": "spoiler"},
            {"start": 3, "length": 1, "from": 1, "to": 2, "style": "underline"},
            {"start": 3, "length": 1, "from": 1, "to": 2, "style": "image", "image": "https://cdn.discordapp.com/emojis/1.png"}
        ])
    );
    assert_eq!(
        events::composer_styles("x".repeat(COMPOSER_LIMIT).as_bytes()),
        json!([])
    );
    assert_eq!(
        eval(
            "astral.composer-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    astral_core::wire::ids::wire_set_current_channel(200_000_000_000_000_007);
    events::emit_composer_change("200000000000000007", ":sm");
    assert_eq!(
        eval("astral.composer-test", "return astral.state.last_change"),
        "200000000000000007::sm"
    );
    let sticker = "expression.sticker:200000000000000011";
    assert!(events::pick_expression(sticker));
    assert!(!events::pick_expression(
        "expression.sticker:not-a-snowflake"
    ));
    assert_eq!(
        eval("astral.composer-test", "return astral.state.last_sticker"),
        "200000000000000007:200000000000000011"
    );
    assert!(events::pick_expression(
        "expression.emoji:custom:200000000000000012"
    ));
    assert_eq!(
        eval("astral.composer-test", "return astral.state.last_emoji"),
        "200000000000000012"
    );
    assert!(!events::pick_expression(
        "expression.emoji:unicode:1f44d-1f3fd"
    ));
    assert_eq!(
        eval("astral.composer-test", "return astral.state.last_emoji"),
        "👍🏽"
    );
    assert!(!events::pick_expression("expression.emoji:unicode:zz"));
    eval("astral.composer-test", "astral.state.fail_sticker = true");
    assert!(events::pick_expression(sticker));
    assert!(!events::pick_expression(sticker));
    lua_host::set_enabled("astral.composer-test", false);
    assert_eq!(events::composer_styles("éx".as_bytes()), json!([]));
    assert!(!events::pick_expression(sticker));
    astral_core::wire::ids::wire_set_current_channel(0);
    stop_host();
}

#[test]
fn discord_sounds() {
    let (_turn, work) = &scenario("discord_sounds");
    let root = work.join("discord-sound-host");
    plugin(
        &root,
        "silencer",
        &manifest("astral.sound-test", &["audio"]),
        "astral.events.on(astral.Event.SoundPlay, function(sound)\n  astral.state.last_sound = sound.sound\n  if sound.sound == 'message1' then return false end\nend)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.sound-restricted", &["storage"]),
        "astral.storage.set('allowed', pcall(astral.events.on, 'sound.play', function() return false end))\n",
    );
    start_host_with_languages(&root, developer_settings(&root), &["de-AT", "en-US"]);
    assert_eq!(
        eval(
            "astral.sound-test",
            "return table.concat(astral.i18n.languages, ',')"
        ),
        "de-AT,en-US"
    );
    assert!(events::silence_sound("message1"));
    assert!(!events::silence_sound("call_ringing"));
    assert_eq!(
        eval("astral.sound-test", "return astral.state.last_sound"),
        "call_ringing"
    );
    assert_eq!(
        eval(
            "astral.sound-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    lua_host::set_enabled("astral.sound-test", false);
    assert!(!events::silence_sound("message1"));
    stop_host();
}

fn shares_held_until_start(share: astral_core::app::shares::Share) -> bool {
    let held = astral_core::app::shares::receive_or_hold(share);
    assert_eq!(
        eval("astral.share-test", "return astral.state.text"),
        "pass"
    );
    astral_core::app::shares::open_early();
    held
}

#[test]
fn received_shares() {
    let (_turn, work) = &scenario("received_shares");
    let root = work.join("share-host");
    plugin(
        &root,
        "receiver",
        &manifest("astral.share-test", &["share.receive"]),
        "astral.events.on(astral.Event.ShareReceive, function(share)\n  astral.state.text = share.text\n  astral.state.files = #share.files\n  astral.state.first = share.files[1] and share.files[1].name or ''\n  astral.state.inline = share.files[1] and share.files[1].data_base64 or ''\n  return share.text == 'claim'\nend)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.share-restricted", &["storage"]),
        "astral.storage.set('allowed', pcall(astral.events.on, 'share.receive', function() return true end))\n",
    );
    start_host(&root, developer_settings(&root), None);

    let file = |bytes: Option<Vec<u8>>| astral_core::app::shares::SharedFile {
        name: "note.txt".into(),
        kind: "text/plain".into(),
        size: bytes.as_ref().map_or(0, |bytes| bytes.len() as u64),
        bytes,
    };

    let share = |text: &str, files| astral_core::app::shares::Share {
        text: Some(text.into()),
        subject: None,
        files,
    };

    assert!(astral_core::app::shares::receive(&share(
        "claim",
        vec![file(Some(b"hi".to_vec()))]
    )));
    assert_eq!(eval("astral.share-test", "return astral.state.files"), "1");
    assert_eq!(
        eval("astral.share-test", "return astral.state.first"),
        "note.txt"
    );
    assert_eq!(
        eval("astral.share-test", "return astral.state.inline"),
        "aGk="
    );
    assert!(!astral_core::app::shares::receive(&share("pass", vec![])));
    assert_eq!(
        eval("astral.share-test", "return astral.state.text"),
        "pass"
    );

    assert!(shares_held_until_start(share("claim", vec![])));
    assert_eq!(
        eval("astral.share-test", "return astral.state.text"),
        "claim"
    );

    let empty = astral_core::app::shares::Share {
        text: None,
        subject: None,
        files: vec![],
    };

    assert!(!astral_core::app::shares::receive(&empty));
    assert_eq!(
        eval(
            "astral.share-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    stop_host();
}

#[test]
fn background_refreshes() {
    let (_turn, work) = &scenario("background_refreshes");
    let root = work.join("background-host");
    plugin(
        &root,
        "refresher",
        &manifest("astral.background-test", &["background"]),
        "astral.state.runs = 0\nastral.state.outside = astral.background.hold()\nastral.events.on(astral.Event.BackgroundRefresh, function()\n  astral.state.runs = astral.state.runs + 1\n  astral.state.token = astral.background.hold()\nend)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.background-restricted", &["storage"]),
        "astral.storage.set('allowed', pcall(astral.events.on, 'background.refresh', function() end))\n",
    );
    start_host(&root, developer_settings(&root), None);
    let (sender, receiver) = std::sync::mpsc::channel();
    astral_core::app::background::refresh(move || sender.send(()).unwrap_or_default());
    assert_eq!(
        eval("astral.background-test", "return astral.state.runs"),
        "1"
    );
    assert_eq!(
        eval("astral.background-test", "return astral.state.outside"),
        "nil"
    );
    assert!(
        receiver
            .recv_timeout(std::time::Duration::from_millis(300))
            .is_err()
    );
    assert_eq!(
        eval(
            "astral.background-restricted",
            "return (pcall(astral.background.hold))"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.background-test",
            "return astral.background.release(astral.state.token + 1)"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.background-test",
            "return astral.background.release(astral.state.token)"
        ),
        "true"
    );
    assert!(
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .is_ok()
    );
    assert_eq!(
        eval(
            "astral.background-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    stop_host();
}

#[test]
fn continued_jobs() {
    let (_turn, work) = &scenario("continued_jobs");
    let root = work.join("continued-host");
    let identifier = "astral.continued-test";
    plugin(
        &root,
        "worker",
        &manifest(identifier, &["background"]),
        "astral.state.seen = {}\nfunction begin(title)\n  return astral.background.continue(title, function(kind, token)\n    table.insert(astral.state.seen, kind .. ':' .. token)\n  end, function(token)\n    table.insert(astral.state.seen, 'stopped:' .. token)\n  end)\nend\nastral.state.first = begin('Uploading')\nastral.state.second = begin('Exporting')\nastral.state.third = begin('Refused')\n",
    );
    let calls = recorder::<(&'static str, Vec<Value>)>();

    for name in ["continueWork", "reportWork", "endWork"] {
        let record = calls.clone();
        on(name, move |arguments| {
            push(
                &record,
                (name, arguments.as_array().cloned().unwrap_or_default()),
            );
            json!(arguments[1] != "Refused")
        });
    }

    start_host(&root, developer_settings(&root), None);
    let state = |field: &str| number(&eval(identifier, &format!("return astral.state.{field}")));
    let seen = || eval(identifier, "return table.concat(astral.state.seen, ' ')");
    let (first, second, third) = (state("first"), state("second"), state("third"));

    for _ in 0..HOLD_ATTEMPTS {
        if !seen().is_empty() {
            break;
        }

        std::thread::sleep(HOLD_POLL);
    }

    assert_eq!(seen(), format!("none:{third}"));
    astral_core::app::background_work_started(first, BackgroundWork::Continued);
    astral_core::app::background_work_started(first, BackgroundWork::Short);
    assert_eq!(seen(), format!("none:{third} continued:{first}"));
    assert_eq!(
        eval(
            identifier,
            "return astral.background.progress(astral.state.first, 0.25, 'A quarter')"
        ),
        "true"
    );
    assert_eq!(
        last(&calls),
        Some((
            "reportWork",
            vec![
                json!(first),
                json!("Uploading"),
                json!(250),
                json!("A quarter")
            ]
        ))
    );
    assert_eq!(
        eval(
            identifier,
            "return astral.background.release(astral.state.first, false)"
        ),
        "true"
    );
    assert_eq!(
        last(&calls),
        Some(("endWork", vec![json!(first), json!(false)]))
    );
    assert_eq!(
        eval(
            identifier,
            "return astral.background.progress(astral.state.first, 1)"
        ),
        "false"
    );
    astral_core::app::background_work_stopped(second);
    assert_eq!(
        seen(),
        format!("none:{third} continued:{first} stopped:{second}")
    );
    stop_host();
    assert_eq!(
        last(&calls),
        Some(("endWork", vec![json!(third), json!(false)]))
    );
}

#[test]
fn picked_uploads() {
    let (_turn, work) = &scenario("picked_uploads");
    let root = work.join("picked-upload-host");
    plugin(
        &root,
        "uploader",
        &manifest("astral.upload-test", &["files.read", "network"]),
        "astral.state.request = astral.files.pick({ 'png' }, function(file, reason)\n  astral.state.file = file\n  astral.state.reason = reason\nend, { handle = true })\n",
    );
    plugin(
        &root,
        "stranger",
        &manifest("astral.upload-stranger", &["network"]),
        "return true",
    );
    let (picks, submitted) = (recorder::<u64>(), recorder::<Value>());
    let record = picks.clone();
    on("pickFile", move |arguments| {
        push(&record, arguments[0].as_u64().unwrap_or(0));
        json!(true)
    });
    let record = submitted.clone();
    on("networkRequest", move |arguments| {
        push(&record, arguments[1].clone());
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);
    let request = last(&picks).expect("picked");
    let contents = vec![7u8; (2 << 20) + 5];
    astral_core::app::complete_file_pick_from(request, "big.png", contents.as_slice());
    assert_eq!(
        eval(
            "astral.upload-test",
            "return astral.state.file.name .. ' ' .. astral.state.file.size .. ' ' .. tostring(astral.state.file.data)"
        ),
        format!("big.png {} nil", contents.len())
    );
    let handle = eval("astral.upload-test", "return astral.state.file.handle");
    assert!(handle.starts_with("picked-"));

    eval(
        "astral.upload-test",
        "astral.net.request({ method = 'POST', url = 'https://files.test/upload', timeout_ms = 600000, form = { fields = { reqtype = 'fileupload' }, file = { field = 'fileToUpload', handle = astral.state.file.handle, name = 'big.png', type = 'image/png' } } }, function() end)",
    );
    let options = last(&submitted).expect("submitted");
    let path = options["form"]["file"]["path"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert_eq!(
        std::fs::metadata(&path).map(|file| file.len()).ok(),
        Some(contents.len() as u64)
    );
    assert_eq!(options["timeout_ms"].as_i64(), Some(600_000));

    for (plugin, call) in [
        ("astral.upload-stranger", format!("astral.net.request({{ method = 'POST', url = 'https://files.test/upload', form = {{ file = {{ field = 'f', handle = '{handle}', name = 'a.png' }} }} }}, function() end)")),
        ("astral.upload-test", format!("astral.net.request({{ method = 'GET', url = 'https://files.test/upload', form = {{ file = {{ field = 'f', handle = '{handle}', name = 'a.png' }} }} }}, function() end)")),
        ("astral.upload-test", format!("astral.net.request({{ method = 'POST', url = 'https://files.test/upload', body = 'x', form = {{ file = {{ field = 'f', handle = '{handle}', name = 'a.png' }} }} }}, function() end)")),
        ("astral.upload-test", "astral.net.request({ method = 'POST', url = 'https://files.test/upload', timeout_ms = 600000, body = 'x' }, function() end)".to_owned()),
    ] {
        assert_eq!(
            eval(plugin, &format!("return (pcall(function() {call} end))")),
            "false",
            "{plugin}: {call}"
        );
    }

    assert_eq!(
        eval(
            "astral.upload-test",
            &format!("return astral.files.release('{handle}')")
        ),
        "true"
    );
    assert!(!Path::new(&path).exists());
    stop_host();
}

#[test]
fn live_markdown_instruction_budget() {
    let (_turn, work) = &scenario("live_markdown_instruction_budget");
    let root = work.join("live-markdown-budget-host");
    let source = support::repository().join("packages/addons/plugins/live-markdown");
    let destination = root.join("plugins/astral.live-markdown");

    for relative in ["manifest.toml", "main.lua", "lib/emoji.lua"] {
        let target = destination.join(relative);
        std::fs::create_dir_all(target.parent().expect("plugin file parent"))
            .expect("plugin folder");
        std::fs::copy(source.join(relative), target).expect("plugin source");
    }

    let discord = work.join("live-markdown-budget-discord");
    let account = discord.join("store/100000000000000001");
    std::fs::create_dir_all(&account).expect("Discord cache folder");
    let database = Database::open(
        &account.join("cache.sqlite").to_string_lossy(),
        sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE,
    )
    .expect("Discord cache database");
    assert!(database.execute("CREATE TABLE guilds (k TEXT PRIMARY KEY, v BLOB)"));

    for guild_index in 0..100 {
        let guild_id = (100_000_000_000_000_000u64 + guild_index).to_string();
        let emojis: Vec<_> = (0..200)
            .map(|emoji_index| {
                json!({
                    "id": (200_000_000_000_000_000u64 + guild_index * 200 + emoji_index).to_string(),
                    "name": format!("emoji_{guild_index}_{emoji_index}"),
                    "animated": false
                })
            })
            .collect();
        let value = json!({"properties": {"name": "Guild"}, "emojis": emojis}).to_string();
        let key = format!("{guild_id:0>20}");
        let mut statement = database.prepare(
            "INSERT INTO guilds (k, v) VALUES (?, ?)",
            &[key.as_bytes(), value.as_bytes()],
        );
        assert_eq!(statement.step(), sqlite::DONE);
    }

    drop(database);
    start_host(&root, developer_settings(&root), Some(&discord));
    let guilds = astral_core::discord::cache::guilds();
    assert_eq!(guilds.as_array().map(Vec::len), Some(100));
    assert_eq!(
        guilds[0],
        json!({"id": "100000000000000000", "name": "Guild"})
    );
    assert_eq!(events::composer_styles(b":zz:"), json!([]));
    let emoji_candidates = (0..64)
        .map(|index| format!(":unknown_{index}:"))
        .collect::<String>();
    let composer_text = format!(
        "{emoji_candidates}{}",
        "x".repeat(COMPOSER_LIMIT - 1 - emoji_candidates.len())
    );
    events::composer_styles(composer_text.as_bytes());
    let plugin_state = lua_host::plugins_json();
    let plugin = plugin_state
        .as_array()
        .and_then(|plugins| {
            plugins
                .iter()
                .find(|plugin| plugin["id"] == "astral.live-markdown")
        })
        .expect("live markdown plugin");
    assert!(plugin["running"].as_bool().unwrap_or(false));
    assert_eq!(plugin["error"], "");
    stop_host();
}

#[test]
fn a_busy_lock_costs_each_thread_one_wait() {
    let _turn = turn();
    lua_host::always_wait_for_addons(false);

    let waited = {
        let _held = lua_host::lock();

        std::thread::spawn(|| {
            let started = std::time::Instant::now();
            let refused = (0..500).filter(|_| lua_host::try_lock().is_none()).count();

            (refused, started.elapsed())
        })
        .join()
        .expect("the waiting thread")
    };

    assert_eq!(waited.0, 500);
    assert!(waited.1.as_millis() < 200, "{:?}", waited.1);
    assert!(
        std::thread::spawn(|| lua_host::try_lock().is_some())
            .join()
            .expect("a free lock")
    );
    lua_host::always_wait_for_addons(true);
}

fn protobuf_varint(output: &mut Vec<u8>, mut value: u64) {
    while value >= 128 {
        output.push((value as u8) | 128);
        value >>= 7;
    }

    output.push(value as u8);
}

fn protobuf_bytes(output: &mut Vec<u8>, field: u64, value: &[u8]) {
    protobuf_varint(output, field << 3 | 2);
    protobuf_varint(output, value.len() as u64);
    output.extend_from_slice(value);
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = Vec::with_capacity(input.len().div_ceil(3) * 4);

    for chunk in input.chunks(3) {
        let first = chunk[0];
        let second = chunk.get(1).copied().unwrap_or(0);
        let third = chunk.get(2).copied().unwrap_or(0);
        output.push(TABLE[(first >> 2) as usize]);
        output.push(TABLE[(((first & 3) << 4) | (second >> 4)) as usize]);
        output.push(if chunk.len() > 1 {
            TABLE[(((second & 15) << 2) | (third >> 6)) as usize]
        } else {
            b'='
        });
        output.push(if chunk.len() > 2 {
            TABLE[(third & 63) as usize]
        } else {
            b'='
        });
    }

    String::from_utf8(output).expect("base64 is utf-8")
}

#[test]
fn declutter_server_themes_instruction_budget() {
    let (_turn, work) = &scenario("declutter_server_themes_instruction_budget");
    let root = work.join("declutter-budget-host");
    let source = support::repository().join("packages/addons/plugins/declutter");
    let destination = root.join("plugins/astral.declutter");

    for relative in [
        "manifest.toml",
        "main.lua",
        "lib/preferences.lua",
        "lib/server-themes.lua",
    ] {
        let target = destination.join(relative);
        std::fs::create_dir_all(target.parent().expect("plugin file parent"))
            .expect("plugin folder");
        std::fs::copy(source.join(relative), target).expect("plugin source");
    }

    let requests = recorder::<(u64, Value)>();
    let record = requests.clone();
    on("discordRequest", move |arguments| {
        push(
            &record,
            (arguments[0].as_u64().unwrap_or(0), arguments[1].clone()),
        );
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);
    ui::set_switch("astral.declutter", "serverThemes", true);
    let (request_id, options) = last(&requests).expect("server settings request");
    assert_eq!(options["path"], "/users/@me/settings-proto/1");
    let mut guilds = Vec::new();

    for _ in 0..48 {
        let mut settings = Vec::new();

        for field in 1..=64 {
            protobuf_varint(&mut settings, field << 3);
            protobuf_varint(&mut settings, 1);
        }

        let mut entry = Vec::new();
        protobuf_bytes(&mut entry, 2, &settings);
        protobuf_bytes(&mut guilds, 1, &entry);
    }

    let mut personal_settings = Vec::new();
    protobuf_bytes(&mut personal_settings, 3, &guilds);
    let response_body = json!({"settings": base64_encode(&personal_settings)}).to_string();
    lua_host::complete_network_request(
        request_id,
        &json!({"status": 200, "ok": true, "body": response_body}),
    );
    let plugin = lua_host::plugins_json()
        .as_array()
        .and_then(|plugins| {
            plugins
                .iter()
                .find(|plugin| plugin["id"] == "astral.declutter")
        })
        .cloned()
        .expect("declutter plugin");
    assert!(plugin["running"].as_bool().unwrap_or(false), "{plugin}");
    assert_eq!(plugin["error"], "");
    stop_host();
}

fn echo_server() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind echo server");
    let port = listener.local_addr().expect("echo address").port();

    std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept");
        let mut socket = tungstenite::accept(stream).expect("handshake");

        while let Ok(message) = socket.read() {
            if let tungstenite::Message::Text(text) = message {
                let _ = socket.send(tungstenite::Message::text(format!("echo {text}")));
            }
        }
    });

    port
}

#[test]
fn plugin_api_compatibility() {
    let (_turn, work) = &scenario("plugin_api_compatibility");
    let root = work.join("plugin-api-host");
    let supported = format!(
        "{}min_api_version = '0.1.0'\n",
        manifest(
            "astral.api-supported",
            &[
                "messages.local",
                "storage",
                "network",
                "events.gateway",
                "ai",
                "intents",
                "sensors.motion",
                "camera",
                "microphone"
            ]
        )
    );
    let future = format!(
        "{}min_api_version = '0.99.0'\n",
        manifest("astral.api-future", &[])
    );
    plugin(
        &root,
        "supported",
        &supported,
        &(format!(
            "assert(astral.api == '{}' and astral.Shape.Bars == 'bars')\n",
            astral_core::lua::API_VERSION
        ) + "astral.on_stop = function() astral.gateway.dispatch('ASTRAL_CLEANUP', {}) end\nastral.ui.decorate(astral.Target.MessageAuthor, function() return astral.Pill('3 seconds', {colors = {0xFFF0B232, 0xFFF0B232, 0xFF949BA4}}):shaped(astral.Shape.Bars):on_press('latency') end, function() end)\n"),
    );
    plugin(&root, "future", &future, "return true");
    plugin(
        &root,
        "legacy",
        &manifest("astral.api-legacy", &[]),
        "return true",
    );
    let cleanup = recorder::<String>();
    let recorded_cleanup = cleanup.clone();
    on("dispatchGateway", move |arguments| {
        push(
            &recorded_cleanup,
            arguments[0].as_str().unwrap_or_default().to_owned(),
        );
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.api-supported",
            "local value = string.rep('a', 16384) return astral.base64.decode(astral.base64.encode(value)) == value"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local url = astral.net.url return url('https://a.b/c?d=1#top', { q = 'x & y', [2] = true, tag = { 'ä', 5 } }) .. ' ' .. url('https://a.b/', {}) .. ' ' .. url('https://a.b/?', { q = 1 })"
        ),
        "https://a.b/c?d=1&2=true&q=x%20%26%20y&tag=%C3%A4&tag=5#top https://a.b/ https://a.b/?q=1"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local parts = astral.time.parts(0, { utc = true }) return parts.year .. ' ' .. parts.weekday .. ' ' .. astral.time.parse('1970-01-02T00:00:00+00:00') .. ' ' .. astral.time.iso(-60000)"
        ),
        "1970 4 86400000 1969-12-31 23:59 UTC"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "return astral.crypto.sha256('abc') .. ' ' .. #astral.crypto.sha256('abc', 'raw') .. ' ' .. #astral.crypto.random_bytes(24) .. ' ' .. tostring(astral.crypto.equal(astral.crypto.hmac_sha256('k', 'm'), astral.crypto.hmac_sha256('k', 'm'))) .. ' ' .. #astral.crypto.uuid()"
        ),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad 32 24 true 36"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "astral.db.exec('CREATE TABLE IF NOT EXISTS notes (id INTEGER PRIMARY KEY, body TEXT, score REAL)') local changed = astral.db.exec('INSERT INTO notes (body, score) VALUES (?, ?), (?, ?)', {'first', 1.5, 'second', nil}) local rows = astral.db.query('SELECT body, score FROM notes WHERE id > ? ORDER BY id', {0}) local attach = pcall(astral.db.exec, \"ATTACH DATABASE 'other.db' AS other\") local grow = pcall(astral.db.exec, 'PRAGMA max_page_count = 1000000') local two = pcall(astral.db.exec, 'SELECT 1; SELECT 2') return changed .. ' ' .. #rows .. ' ' .. rows[1].body .. ' ' .. rows[1].score .. ' ' .. tostring(rows[2].score) .. ' ' .. tostring(attach) .. ' ' .. tostring(grow) .. ' ' .. tostring(two)"
        ),
        "2 2 first 1.5 nil false false false"
    );
    let port = echo_server();
    eval(
        "astral.api-supported",
        &format!(
            "socket_events = {{}} socket = astral.net.socket('ws://127.0.0.1:{port}/echo', function(event) table.insert(socket_events, event.event .. ':' .. tostring(event.data)) if event.event == 'open' then astral.net.send(socket, 'ping') elseif event.event == 'message' then astral.net.close(socket) end end) return socket"
        ),
    );
    let mut events = String::new();

    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        events = eval(
            "astral.api-supported",
            "return table.concat(socket_events, ',')",
        );

        if events.contains("close") {
            break;
        }
    }

    assert_eq!(events, "open:nil,message:echo ping,close:nil");
    astral_core::wire::host_names::install([
        ("Browser".to_owned(), 13),
        ("Browser.open".to_owned(), 96),
        ("Linking".to_owned(), 37),
        ("@thermalState".to_owned(), 300),
        ("@token".to_owned(), 301),
        ("level".to_owned(), 302),
    ]);
    the_phones_events_reach_taps();
    assert_eq!(
        eval(
            "astral.api-supported",
            "tapped = {} tap = astral.events.tap('Browser', fn(call) table.insert(tapped, call.module .. '.' .. call.method .. ' ' .. tostring(call.arguments[1])) end) return type(tap)",
        ),
        "number"
    );
    let frame = astral_core::wire::host_send::encode_call(
        13,
        96,
        &astral_core::wire::host_send::HostValue::List(vec![
            astral_core::wire::host_send::HostValue::Text("https://astral.llc".to_owned()),
        ]),
        &[],
    );
    let other = astral_core::wire::host_send::encode_call(
        37,
        1,
        &astral_core::wire::host_send::HostValue::Null,
        &[],
    );
    astral_core::wire::host_calls::claimed(&other);
    astral_core::wire::host_calls::claimed(&frame);
    let mut tapped = String::new();

    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        tapped = eval("astral.api-supported", "return table.concat(tapped, ',')");

        if !tapped.is_empty() {
            break;
        }
    }

    assert_eq!(tapped, "Browser.open https://astral.llc");
    assert_eq!(
        eval(
            "astral.api-supported",
            "local state = astral.ai.available() local ok, failure = pcall(astral.ai.generate, 'hi', nil, fn() end) return tostring(state.available) .. ' ' .. state.reason .. ' ' .. tostring(ok) .. ' ' .. tostring(failure:find('unsupported_system', 1, true) ~= nil)"
        ),
        "false unsupported_system false true"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local state = astral.speech.available('en-US') local vision = pcall(astral.vision.text, 'png', nil, fn() end) local format = select(2, pcall(astral.speech.transcribe, 'x', { format = 'ogg' }, fn() end)) return state.reason .. ' ' .. tostring(vision) .. ' ' .. tostring(format:find('m4a', 1, true) ~= nil)"
        ),
        "unsupported_system false true"
    );
    assert!(astral_core::app::links::open(
        "discord://-/astral/intent/astral.api-supported/early"
    ));
    assert_eq!(
        eval(
            "astral.api-supported",
            "ran = {} local link = astral.intents.register({ id = 'early', title = 'Early', run = fn(call) table.insert(ran, call.id) end }) astral.intents.register({ id = 'later', title = 'Later', icon = 'bolt', run = fn(call) table.insert(ran, call.id) end }) return link",
        ),
        "discord://-/astral/intent/astral.api-supported/early"
    );
    astral_core::app::links::open("discord://-/astral/intent/astral.api-supported/later");
    let mut ran = String::new();

    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        ran = eval(
            "astral.api-supported",
            "table.sort(ran) return table.concat(ran, ',')",
        );

        if ran == "early,later" {
            break;
        }
    }

    assert_eq!(ran, "early,later");
    assert_eq!(
        eval(
            "astral.api-supported",
            "local removed = astral.intents.unregister('later') local bad = pcall(astral.intents.register, { id = 'has space', title = 'x', run = fn() end }) return tostring(removed) .. tostring(bad)"
        ),
        "truefalse"
    );
    motion_reaches_plugins_at_their_own_rate();
    captures_reach_the_plugin_that_asked();
    assert_eq!(
        eval(
            "astral.api-supported",
            "return tostring(astral.events.untap(tap)) .. tostring(pcall(astral.events.tap, 'NoSuchModule', fn() end))"
        ),
        "truefalse"
    );
    assert!(
        eval(
            "astral.api-supported",
            "return tostring(pcall(astral.net.socket, 'ws://example.com', function() end))"
        ) == "false"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "return astral.text.length('a👍🏽🇯🇵é') .. #astral.text.graphemes('👨‍👩‍👧x') .. astral.text.truncate('hello world', 5) .. astral.text.truncate('hi', 5) .. astral.text.truncate('👍🏽👍🏽👍🏽', 2, '')"
        ),
        "42hell…hi👍🏽👍🏽"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "return astral.text.isolate('דנה') .. ' - 5'"
        ),
        "\u{2068}דנה\u{2069} - 5"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local text = '🙂 **é** <:wave:4>' local found = '' for _, run in ipairs(astral.text.markdown(text)) do found = found .. run.style .. ' ' .. text:sub(run.start, run.start + run.length - 1) .. (run.emoji and run.emoji.id or '') .. ';' end return found .. #astral.text.markdown('*a*' .. ('x'):rep(16384))"
        ),
        "marker **;bold é;marker **;emoji <:wave:4>4;0"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local before = rawget(_G, 'bigint') == nil local used = bigint ~= nil return tostring(before) .. tostring(used) .. tostring(rawget(_G, 'bigint') ~= nil) .. tostring(_G.nothing_here == nil)"
        ),
        "truetruetruetrue"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local pattern = regex.new([[/(\\w+)@(\\w+)/g]]) local found = pattern:match('a foo@bar') local from, to = pattern:search('a foo@bar') local broken = pcall(regex.new, '/(/') return found[1] .. found[2] .. from .. to .. pattern:substitute('a@b c@d', '$2$1') .. tostring(broken) .. base64.encode('hi') .. url.encode('a b') .. crypto.sha256('abc'):sub(1, 6)"
        ),
        "foobar39ba dcfalseaGk=a%20bba7816"
    );
    assert_eq!(
        eval(
            "astral.api-supported",
            "local text = string.rep('astral ', 20) return base58.encode('hi') .. base58.decode(base58.encode('hi')) .. string.levenshtein('kitten', 'sitting') .. math.sdiv(-7, 2) .. tostring(crypto.decompress(crypto.compress(text, 'gzip'), 'gzip') == text) .. debug.getinfo(1, 'l').currentline .. tostring(debug.sethook == nil and debug.getlocal == nil) .. tostring(debug.traceback('here'):find('stack traceback') ~= nil)"
        ),
        "8wrhi3-3true1truetrue"
    );
    let plugins = lua_host::plugins_json();

    let find = |identifier: &str| {
        plugins
            .as_array()
            .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == identifier))
            .unwrap_or_else(|| panic!("missing plugin {identifier}"))
    };

    assert_eq!(find("astral.api-supported")["running"], true);
    assert_eq!(find("astral.api-supported")["minApiVersion"], "0.1.0");
    assert_eq!(
        find("astral.api-supported")["apiVersion"],
        astral_core::lua::API_VERSION.to_string()
    );
    assert_eq!(find("astral.api-legacy")["running"], true);
    assert_eq!(find("astral.api-future")["running"], false);
    assert!(
        find("astral.api-future")["error"]
            .as_str()
            .unwrap_or_default()
            .contains("requires Astral API v0.99.0")
    );

    let context = AstralDecorationContext {
        prefix: c"message.author:".as_ptr(),
        message_id: 200_000_000_000_000_011,
        user_id: 200_000_000_000_000_003,
        channel_id: 200_000_000_000_000_007,
    };

    let mut tags = [AstralTag::zeroed(); 4];
    assert_eq!(decorated_by_worker(&context, &mut tags), 1);
    assert_eq!(tags[0].shape, 4);
    assert_eq!(tags[0].gradient_count, 3);
    assert_eq!(tags[0].gradient, [0xFFF0_B232, 0xFFF0_B232, 0xFF94_9BA4]);
    stop_host();
    assert_eq!(recorded(&cleanup).len(), 1);
    assert!(recorded(&cleanup)[0].contains("ASTRAL_CLEANUP"));
}

fn decorated_by_worker(context: &AstralDecorationContext, tags: &mut [AstralTag]) -> usize {
    let started = std::time::Instant::now();

    loop {
        let count = unsafe { nodes::astral_lua_decorate(context, tags.as_mut_ptr(), tags.len()) };

        if count > 0 || started.elapsed() > std::time::Duration::from_secs(2) {
            return count;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// A label that is worked out again stays on the screen until the new one is known.
#[test]
fn labels_stay_while_they_are_worked_out_again() {
    let (_turn, work) = &scenario("labels_stay_while_they_are_worked_out_again");
    let root = work.join("steady-labels-host");
    plugin(
        &root,
        "labels",
        &manifest("astral.steady-labels", &[]),
        "astral.ui.decorate(astral.Target.MessageAuthor, function() return astral.Pill('steady') end)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let context = AstralDecorationContext {
        prefix: c"message.author:".as_ptr(),
        message_id: 200_000_000_000_000_031,
        user_id: 200_000_000_000_000_003,
        channel_id: 200_000_000_000_000_007,
    };

    let mut tags = [AstralTag::zeroed(); 4];

    let mut drawn =
        || unsafe { nodes::astral_lua_decorate(&raw const context, tags.as_mut_ptr(), 4) };

    assert_eq!(
        decorated_by_worker(&context, &mut [AstralTag::zeroed(); 4]),
        1
    );

    for _ in 0..20 {
        nodes::forget_decorations();
        assert_eq!(drawn(), 1);
    }

    lua_host::set_enabled("astral.steady-labels", false);
    assert_eq!(drawn(), 0);
    stop_host();
}

#[test]
fn message_background() {
    let (_turn, work) = &scenario("message_background");
    let root = work.join("message-background-host");
    plugin(
        &root,
        "decorator",
        &manifest("astral.message-background-test", &["ui.message_background"]),
        "astral.ui.message_background(function(message)\n  if message.author_id == '100000000000000001' then return {color = 0x80445566, radius = 9.5} end\n  return {color = '#123456', radius = 33}\nend)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.message-background-restricted", &["storage"]),
        "local ok = pcall(function() astral.ui.message_background(function() return {} end) end)\nastral.storage.set('allowed', ok)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let mut context = AstralMessageBackgroundContext {
        message_id: 200_000_000_000_000_011,
        user_id: 100_000_000_000_000_001,
        channel_id: 200_000_000_000_000_007,
    };

    let mut style = AstralMessageBackgroundStyle::default();
    assert_eq!(
        unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) },
        1
    );
    assert_eq!((style.color, style.radius), (0x8044_5566, 9.5));
    context.user_id = 100_000_000_000_000_002;
    assert_eq!(
        unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) },
        0
    );
    assert_eq!(
        eval(
            "astral.message-background-restricted",
            "return astral.storage.get('allowed')"
        ),
        "false"
    );
    lua_host::set_enabled("astral.message-background-test", false);
    context.user_id = 100_000_000_000_000_001;
    assert_eq!(
        unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) },
        0
    );
    stop_host();
}

#[test]
fn message_backgrounds_are_reused_until_refresh() {
    let (_turn, work) = &scenario("message_backgrounds_are_reused_until_refresh");
    let root = work.join("background-reuse-host");
    plugin(
        &root,
        "counter",
        &manifest("astral.background-reuse", &["ui.message_background"]),
        "astral.state.calls = 0\nastral.ui.message_background(function()\n  astral.state.calls += 1\n  return {color = '#123456', radius = 4}\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let context = AstralMessageBackgroundContext {
        message_id: 200_000_000_000_000_021,
        user_id: 100_000_000_000_000_001,
        channel_id: 200_000_000_000_000_007,
    };

    let calls = || eval("astral.background-reuse", "return astral.state.calls");
    let mut style = AstralMessageBackgroundStyle::default();

    for _ in 0..3 {
        assert_eq!(
            unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) },
            1
        );
        assert_eq!(style.radius, 4.0);
    }

    assert_eq!(calls(), "1");
    nodes::forget_decorations();
    style = AstralMessageBackgroundStyle::default();
    assert_eq!(
        unsafe { nodes::astral_lua_message_background(&raw const context, &raw mut style) },
        1
    );
    assert_eq!((calls(), style.radius), ("2".to_owned(), 4.0));
    stop_host();
}

fn patch_target(
    identifier: &CStr,
    kind: &CStr,
    key: usize,
    message: u64,
    author: u64,
) -> AstralPatchTarget {
    AstralPatchTarget {
        identifier: identifier.as_ptr(),
        kind: kind.as_ptr(),
        key,
        message_id: message,
        author_id: author,
        channel_id: 0,
        parent: core::ptr::null(),
        node: 0,
        checked: -1,
        label: core::ptr::null(),
    }
}

fn patched(identifier: &CStr, kind: &CStr, author: u64) -> Option<AstralNodePatch> {
    let target = patch_target(identifier, kind, "demo.card:".len(), 0, author);
    let mut patch = AstralNodePatch::default();
    (unsafe { nodes::astral_lua_patch_node(&raw const target, &raw mut patch) } == 1)
        .then_some(patch)
}

#[test]
fn node_patch() {
    let (_turn, work) = &scenario("node_patch");
    let root = work.join("node-patch-host");
    plugin(
        &root,
        "patcher",
        &manifest("astral.node-patch-test", &["ui.patch"]),
        "astral.ui.patch({ id = 'demo.card:', type = 'view' }, function(node)\n  if node.key == 'hide' then return { hidden = true } end\n  if node.key == 'big' then return { size_scale = 1.5 } end\n  if node.key == 'huge' then return { size_scale = 9 } end\n  if node.key == 'flip' then return { reverse = true } end\n  if node.author_id == '100000000000000001' then return { text_color = 0xFF00FF00 } end\n  return { background = '#5865F2', radius = 6, padding = 4 }\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.node-patch-test",
            "return tostring(astral.ui.screen())"
        ),
        "nil"
    );
    eval(
        "astral.node-patch-test",
        "astral.ui.hide({ id = 'demo.gone:', type = 'view' }) astral.ui.hide({ id = 'demo.gone:', type = 'view' })",
    );
    assert_eq!(
        patched(c"demo.gone:1", c"view", 0)
            .expect("hidden by selector")
            .fields,
        PATCH_HIDDEN
    );
    assert!(patched(c"demo.gone:1", c"text", 0).is_none());
    assert_eq!(
        eval(
            "astral.node-patch-test",
            "return tostring(astral.ui.show({ id = 'demo.gone:', type = 'view' })) .. tostring(astral.ui.show({ id = 'demo.gone:', type = 'view' }))"
        ),
        "truefalse"
    );
    assert!(patched(c"demo.gone:1", c"view", 0).is_none());
    let card = patched(c"demo.card:42", c"view", 0).expect("card");
    assert_eq!(
        (card.background, card.radius, card.padding[3]),
        (0xFF58_65F2, 6.0, 4.0)
    );
    assert_eq!(card.fields, PATCH_BACKGROUND | PATCH_RADIUS | PATCH_PADDING);
    assert_eq!(
        patched(c"demo.card:hide", c"view", 0)
            .expect("hidden")
            .fields,
        PATCH_HIDDEN
    );
    let big = patched(c"demo.card:big", c"view", 0).expect("scaled");
    assert_eq!((big.fields, big.size_scale), (PATCH_SIZE_SCALE, 1.5));
    assert!(patched(c"demo.card:huge", c"view", 0).is_none());
    assert_eq!(
        patched(c"demo.card:flip", c"view", 0)
            .expect("reversed")
            .fields,
        PATCH_REVERSE
    );
    assert_eq!(
        patched(c"demo.card:7", c"view", 100_000_000_000_000_001)
            .expect("authored")
            .text_color,
        0xFF00_FF00
    );
    assert!(patched(c"demo.card:42", c"text", 0).is_none());
    assert!(patched(c"other:42", c"view", 0).is_none());
    stop_host();
}

#[test]
fn string_selectors() {
    let (_turn, work) = &scenario("string_selectors");
    let root = work.join("string-selector-host");
    plugin(
        &root,
        "selector",
        &manifest("astral.string-selector-test", &["ui.patch"]),
        r#"
astral.ui.hide({ label = "Quests", string = "QUESTS" })
astral.ui.hide({ label = "Shop", string = "GONE" })
astral.ui.hide({ string = "QUESTS", within = "menu" })
astral.ui.hide({ text_suffix = " Orbs", string = "BALANCE" })
astral.ui.hide({ text_suffix = " Things", string = "COUNT" })
"#,
    );
    let archive = work.join("strings.apk");
    std::fs::write(&archive, crate::discord_strings::german_archive()).unwrap();
    astral_core::discord::strings::set_source(astral_core::discord::strings::Source::Archive(
        archive,
    ));

    start_host_with_languages(&root, developer_settings(&root), &["de", "en-US"]);
    assert!(patched(c"label:Aufgaben\x1f", c"view", 0).is_some());
    assert!(patched(c"label:Quests\x1f", c"view", 0).is_none());
    assert!(patched(c"label:Shop\x1f", c"view", 0).is_some());
    assert!(patched(c"within:menu\x1dlabel:Aufgaben\x1f", c"view", 0).is_some());
    assert!(patched(c"text<:nleguK 5", c"text", 0).is_some());
    assert!(patched(c"text<:sgnihT 5", c"text", 0).is_some());
    stop_host();

    start_host_with_languages(&root, developer_settings(&root), &["en-US", "de"]);
    assert!(patched(c"label:Quests\x1f", c"view", 0).is_some());
    assert!(patched(c"label:Aufgaben\x1f", c"view", 0).is_none());
    assert!(patched(c"text<:sbrO 5", c"text", 0).is_some());
    stop_host();
}

#[test]
fn slow_draws_finish_after_the_frame() {
    let (_turn, work) = &scenario("slow_draws_finish_after_the_frame");
    let root = work.join("slow-draw-host");
    let identifier = "astral.slow-draw-test";
    plugin(
        &root,
        "slow",
        &manifest(identifier, &["ui.patch", "ui.text"]),
        r##"
runs = 0
rounds = 100
local text = ("slow"):rep(40)
local fn work()
    for _ = 1, rounds do text:find("^.-.-!") end
    runs += 1
end
astral.ui.patch({ id = "slow.card:", type = "view" }, fn(node)
    work()
    return { background = 0xFF000000 + tonumber(node.key), radius = radius or 6 }
end)
astral.ui.patch({ id = "quick.card:", type = "view" }, fn() return { radius = 3 } end)
astral.ui.patch({ id = "broken.card:", type = "view" }, fn()
    work()
    error("too late")
end)
"##,
    );
    let redraws = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = redraws.clone();
    on("refreshDecorations", move |_| {
        counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Value::Null
    });
    let redrawn = || redraws.load(std::sync::atomic::Ordering::SeqCst);
    start_host(&root, developer_settings(&root), None);

    let before = redrawn();
    let began = std::time::Instant::now();
    assert!(patched(c"slow.card:1", c"view", 0).is_none());
    assert!(began.elapsed() < std::time::Duration::from_millis(200));
    wait_for("a quick hook while a slow one goes on", || {
        patched(c"quick.card:1", c"view", 0).is_some_and(|patch| patch.radius == 3.0)
    });
    wait_for("the first call to finish", || redrawn() > before);

    let before = redrawn();
    let cards = [c"slow.card:1", c"slow.card:2", c"slow.card:3"];

    for card in cards {
        assert!(patched(card, c"view", 0).is_none());
    }

    wait_for("the other rows", || {
        redrawn() > before && cards.iter().all(|card| patched(card, c"view", 0).is_some())
    });
    let runs = eval(identifier, "return tostring(runs)");

    for (row, card) in cards.into_iter().enumerate() {
        let patch = patched(card, c"view", 0).expect("the late answer");
        assert_eq!(patch.background, 0xFF00_0001 + row as u32);
        assert_eq!(patch.radius, 6.0);
    }

    assert_eq!(runs, "4");
    assert!((before + 1..=before + cards.len()).contains(&redrawn()));
    assert_eq!(eval(identifier, "return tostring(runs)"), "4");

    eval(identifier, "radius = 9 astral.ui.refresh()");
    let radius = || patched(cards[0], c"view", 0).map(|patch| patch.radius);
    assert!(
        radius().is_some_and(|radius| radius == 6.0 || radius == 9.0),
        "a row keeps its last answer until the new one is there"
    );
    wait_for("the new answer", || radius() == Some(9.0));

    eval(identifier, "rounds = 1 astral.ui.refresh()");
    assert!(patched(cards[1], c"view", 0).is_some());

    eval(identifier, "rounds = 100");
    assert!(patched(c"broken.card:1", c"view", 0).is_none());
    wait_for("the late error to stop the plugin", || {
        patched(c"quick.card:1", c"view", 0).is_none()
    });
    stop_host();
}

#[test]
fn table_patch() {
    let (_turn, work) = &scenario("table_patch");
    let root = work.join("table-patch-host");
    plugin(
        &root,
        "ruler",
        &manifest("astral.table-patch-test", &["ui.patch"]),
        r##"
astral.ui.patch({ id = "demo.card:", type = "view" }, {
    when = {
        { setting = "tint", is = true, default = true },
        { fact = astral.Fact.Key, contains = "/avatars/" },
    },
    background = "#5865F2",
    radius = { setting = "corner", default = 8 },
})
astral.ui.patch({ id = "demo.text:" }, { text_scale = { setting = "scale", default = 100, times = 0.01 } })
astral.ui.patch({ id = "demo.gone:" }, { when = { { setting = "mode", is_not = "show" } }, hidden = true })
"##,
    );
    start_host(&root, developer_settings(&root), None);

    let set = |code: &str| eval("astral.table-patch-test", code);
    let card = || patched(c"demo.card:1/avatars/a", c"view", 0);
    let first = card().expect("both conditions hold");
    assert_eq!(first.fields, PATCH_BACKGROUND | PATCH_RADIUS);
    assert_eq!((first.background, first.radius), (0xFF58_65F2, 8.0));
    assert!(patched(c"demo.card:1/banners/a", c"view", 0).is_none());

    set("astral.settings.set('corner', '12')");
    assert_eq!(card().expect("text counts as a number").radius, 12.0);
    set("astral.settings.set('corner', 900)");
    assert_eq!(
        card().expect("the background stays").fields,
        PATCH_BACKGROUND
    );
    set("astral.settings.set('tint', false)");
    assert!(card().is_none());

    assert!(patched(c"demo.text:1", c"text", 0).is_none());
    set("astral.settings.set('scale', 150)");
    assert_eq!(
        patched(c"demo.text:1", c"text", 0)
            .expect("scaled")
            .text_scale,
        1.5
    );

    assert_eq!(
        patched(c"demo.gone:1", c"view", 0).expect("hidden").fields,
        PATCH_HIDDEN
    );
    set("astral.settings.set('mode', 'show')");
    assert!(patched(c"demo.gone:1", c"view", 0).is_none());

    for (code, reason) in [
        ("astral.ui.patch('demo.x:', {})", "changes nothing"),
        (
            "astral.ui.patch('demo.x:', { hidden = true, when = { { is = true } } })",
            "either a setting or a fact",
        ),
        (
            "astral.ui.patch('demo.x:', { hidden = true, when = { { fact = 'mood', is = true } } })",
            "no fact 'mood'",
        ),
        (
            "astral.ui.patch('demo.x:', { hidden = true, when = { { setting = 'a' } } })",
            "one of is, is_not or contains",
        ),
        (
            "astral.ui.style_text({ still = true, when = { { fact = 'reply_to_me', is = true } } })",
            "discord.messages",
        ),
    ] {
        let answer = set(&format!(
            "local ok, why = pcall(function() {code} end) return tostring(ok) .. ' ' .. tostring(why)"
        ));
        assert!(
            answer.starts_with("false") && answer.contains(reason),
            "{code}: {answer}"
        );
    }

    stop_host();
}

#[test]
fn node_insert_group() {
    let (_turn, work) = &scenario("node_insert_group");
    let root = work.join("node-insert-group-host");
    plugin(
        &root,
        "grouper",
        &manifest("astral.node-insert-group-test", &["ui.insert"]),
        "local frame = { row = true, fill = true, justify = 'end' }\nlocal style = { row = true, background = 'surface', radius = 22 }\nastral.ui.insert('message.content:', fn()\n  return { { type = 'view', width = 36, group = 'dock', group_style = style, group_frame = frame }, { type = 'view', width = 36, group = 'dock' } }\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000012",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_012,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 4);
    assert!(inserted[0].parent == -1 && inserted[0].fields & INSERT_FOLLOW_SURFACE == 0);
    assert!(inserted[1].parent == 0 && inserted[1].fields & INSERT_FOLLOW_SURFACE != 0);
    assert!(inserted[2].parent == 1 && inserted[3].parent == 1);
    stop_host();
}

fn inserted_count(identifier: &CStr, prefix: &str) -> i32 {
    let target = patch_target(identifier, c"view", prefix.len(), 0, 0);
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    }
}

#[test]
fn node_insert_anchor_choices() {
    let (_turn, work) = &scenario("node_insert_anchor_choices");
    let root = work.join("node-insert-anchor-host");
    plugin(
        &root,
        "anchored",
        &manifest("astral.node-insert-anchor-test", &["ui.insert"]),
        "astral.ui.insert({ { id = 'member.name:' }, { id = 'member:' } }, fn()
  return { type = 'text', text = 'tag' }
end)
",
    );
    start_host(&root, developer_settings(&root), None);

    assert_eq!(inserted_count(c"member:1", "member:"), 1);
    assert_eq!(inserted_count(c"member.name:1", "member.name:"), 1);
    assert_eq!(inserted_count(c"member:1", "member:"), 0);
    assert_eq!(inserted_count(c"member.name:2", "member.name:"), 1);
    stop_host();
}

#[test]
fn notebook_shapes() {
    let (_turn, work) = &scenario("notebook_shapes");
    let root = work.join("notebook-shapes-host");
    plugin(
        &root,
        "notebook",
        &manifest("astral.notebook-shapes-test", &[]),
        "return true",
    );
    start_host(&root, developer_settings(&root), None);

    let shapes = |code: &str| -> serde_json::Value {
        let answer = lua_host::eval_shapes("astral.notebook-shapes-test", code);
        serde_json::from_str(&answer).unwrap_or_else(|_| panic!("{answer}"))
    };

    let values =
        shapes("{ name = 'astral', list = { 1, 2, { deep = { deeper = true } } } }, 42, nil");
    assert_eq!(values.as_array().map(Vec::len), Some(3));
    assert_eq!(values[0]["type"], "table");
    let entries = values[0]["entries"].as_array().unwrap();
    let name = entries.iter().find(|entry| entry[0] == "name").unwrap();
    assert_eq!(name[1]["text"], "astral");
    let list = entries.iter().find(|entry| entry[0] == "list").unwrap();
    let third = &list[1]["entries"][2][1];
    assert_eq!(third["entries"][0][1]["type"], "table");
    assert!(third["entries"][0][1].get("entries").is_none());
    assert_eq!(
        values[1],
        serde_json::json!({ "type": "number", "text": "42" })
    );
    assert_eq!(values[2]["type"], "nil");

    let many = shapes("(function() local t = {} for i = 1, 100 do t[i] = i end return t end)()");
    assert_eq!(many[0]["entries"].as_array().map(Vec::len), Some(40));
    assert_eq!(many[0]["more"], 60);

    assert_eq!(shapes("local counted = 3"), serde_json::json!([]));
    let failed = lua_host::eval_shapes("astral.notebook-shapes-test", "error('boom')");
    assert!(
        failed.starts_with("error: ") && failed.contains("boom"),
        "{failed}"
    );
    stop_host();
}

#[test]
fn node_region() {
    let (_turn, work) = &scenario("node_region");
    let root = work.join("node-region-host");
    plugin(
        &root,
        "regioner",
        &manifest("astral.node-region-test", &["ui.insert"]),
        "astral.state.presses = 0\nastral.state.region = astral.ui.region('home.region:', { type = 'text', text = 'hi', action = 'go' }, { on_press = fn(action) astral.state.pressed = action astral.state.presses += 1 end })\n",
    );
    start_host(&root, developer_settings(&root), None);
    let eval_here = |code: &str| eval("astral.node-region-test", code);

    let regions = astral_core::wire::regions::registered();
    assert_eq!(regions.len(), 1);
    assert_eq!(regions[0].anchor, "home.region:");
    assert!(!regions[0].at_start);
    let tap = regions[0].tree["tap"]
        .as_str()
        .expect("the pressable node has a tap")
        .to_owned();
    assert!(tap.ends_with(":go:region"), "{tap}");
    assert!(nodes::press_inserted_node(&tap));
    assert_eq!(eval_here("return astral.state.pressed"), "go");
    assert!(astral_core::app::pressable::press(&tap));
    assert!(astral_core::app::pressable::press(&tap));
    assert_eq!(eval_here("return astral.state.presses"), "2");

    eval_here("astral.state.region:update({ type = 'text', text = 'bye' }) return ''");
    let updated = astral_core::wire::regions::registered();
    assert_eq!(updated[0].tree["text"], "bye");
    assert_eq!(updated[0].version, 2);

    eval_here("astral.state.region:remove() return ''");
    assert!(astral_core::wire::regions::registered().is_empty());
    stop_host();
}

#[test]
fn relabeled_timestamp() {
    let (_turn, work) = &scenario("relabeled_timestamp");
    let root = work.join("relabel-timestamp-host");
    plugin(
        &root,
        "relabel",
        &manifest("astral.relabel-timestamp-test", &[]),
        "astral.ui.relabel(astral.Target.MessageTimestamp, fn(node)\n  return node.kind .. ' ' .. node.message_id .. ' ' .. node.text\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let label = |kind| {
        let context = AstralLabelContext {
            kind,
            message_id: 200_000_000_000_000_015,
            channel_id: 0,
            target_id: 0,
        };

        let mut out = [0 as c_char; 128];

        let written = unsafe {
            hooks::astral_lua_relabel(
                &raw const context,
                c"12:30".as_ptr(),
                5,
                out.as_mut_ptr(),
                out.len(),
            )
        };

        (written >= 0).then(|| {
            unsafe { CStr::from_ptr(out.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        })
    };

    assert_eq!(
        label(LABEL_TIMESTAMP).as_deref(),
        Some("timestamp 200000000000000015 12:30")
    );
    assert_eq!(label(LABEL_AUTHOR), None);
    stop_host();
}

#[test]
fn node_insert_untyped() {
    let (_turn, work) = &scenario("node_insert_untyped");
    let root = work.join("node-insert-untyped-host");
    plugin(
        &root,
        "untyped",
        &manifest("astral.node-insert-untyped-test", &["ui.insert"]),
        "astral.ui.insert('message.content:', fn()\n  return { row = true, children = { { type = 'text', text = 'a' }, { type = 'lottie', uri = 'https://example.com/a.json', width = 20, height = 20 } } }\nend)\nastral.ui.insert('message.content:', fn()\n  return {}\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000012",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_012,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 3);
    assert!(inserted[0].parent == -1 && inserted[1].parent == 0 && inserted[2].parent == 0);
    stop_host();
}

#[test]
fn node_insert_animate() {
    let (_turn, work) = &scenario("node_insert_animate");
    let root = work.join("node-insert-animate-host");
    plugin(
        &root,
        "animate",
        &manifest("astral.node-insert-animate-test", &["ui.insert"]),
        "astral.ui.insert('message.content:', fn()\n  return { { type = 'text', text = 'a', animate = { opacity = 0, y = 12, scale = 0.5, duration = 450, curve = 'spring' } }, { type = 'view', animate = { scale = 0.9, loop = true } }, { type = 'text', text = 'still' } }\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000013",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_013,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 3);
    let entering = inserted[0].motion;
    assert_eq!(
        (
            entering.opacity,
            entering.y,
            entering.scale,
            entering.duration_ms
        ),
        (0.0, 12.0, 0.5, 450.0)
    );
    assert!(entering.spring && !entering.looping);
    assert!(inserted[1].motion.looping && inserted[1].motion.opacity == 1.0);
    assert_ne!(inserted[0].fields & INSERT_MOTION, 0);
    assert_eq!(inserted[2].fields & INSERT_MOTION, 0);
    stop_host();
}

#[test]
fn node_insert_press_with_a_value() {
    let (_turn, work) = &scenario("node_insert_press_with_a_value");
    const ADDON: &str = "astral.node-insert-value-test";
    let root = work.join("node-insert-value-host");
    plugin(
        &root,
        "valued",
        &manifest(ADDON, &["ui.insert"]),
        "astral.state.heard = ''\nastral.ui.insert('message.content:', fn()\n  return { type = 'text', text = 'send', action = astral.names.make('send', '709062739581992971') }\nend, fn(node, action)\n  astral.state.heard = astral.names.read(action, 'send')\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000014",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_014,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 1);
    assert!(nodes::press_inserted_node(&c_text(&inserted[0].tap)));
    assert_eq!(
        eval(ADDON, "return astral.state.heard"),
        "709062739581992971"
    );
    stop_host();
}

#[test]
fn node_insert_drag() {
    let (_turn, work) = &scenario("node_insert_drag");
    use astral_core::app::drags::{self, Touch};
    const ADDON: &str = "astral.node-insert-drag-test";
    let root = work.join("node-insert-drag-host");
    plugin(
        &root,
        "dragged",
        &manifest(ADDON, &["ui.insert"]),
        "astral.state.heard = ''\nastral.ui.insert('message.content:', fn()\n  return { { type = 'text', text = 'moves', action = 'open', long_action = 'menu', drag_action = 'move' }, { type = 'text', text = 'only', drag_action = 'move' }, { type = 'text', text = 'long', action = ('a'):rep(31), long_action = ('b'):rep(31), drag_action = ('c'):rep(31) } }\nend, fn(node, action, drag)\n  astral.state.heard ..= ' ' .. action .. (drag and ':' .. math.floor(drag.offset) .. (drag.across != 0 and $'/{math.floor(drag.across)}@{math.floor(drag.x)},{math.floor(drag.y)}' or '') .. (drag.done and '!' or '') or '')\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000014",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_014,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 3);
    let long = c_text(&inserted[2].tap);
    assert!(
        long.contains(&["a", "b", "c"].map(|name| name.repeat(31)).join("|")),
        "{long}"
    );
    let moves = c_text(&inserted[0].tap);
    let only = c_text(&inserted[1].tap);
    assert!(moves.contains(":open|menu|move:"), "{moves}");
    assert!(only.contains(":||move:"), "{only}");
    assert!(astral_core::app::pressable::holds_long_action(&only));

    let heard = |wanted: &str| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);

        loop {
            let heard = eval(ADDON, "return astral.state.heard");

            if heard == wanted || std::time::Instant::now() > deadline {
                assert_eq!(heard, wanted);
                eval(ADDON, "astral.state.heard = ''");
                return;
            }

            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };

    assert!(!drags::touched(Touch::Down), "nothing is held yet");
    assert!(!drags::touched(Touch::Moved([0.0, 10.0])));
    assert!(drags::hold(&moves));
    heard(" move:0");
    assert!(drags::touched(Touch::Moved([0.0, 100.0])));
    assert!(
        drags::touched(Touch::Moved([0.0, 101.0])),
        "too little to report"
    );
    assert!(drags::touched(Touch::Moved([0.0, 60.0])));
    heard(" move:-40");
    assert!(drags::touched(Touch::Up));
    heard(" move:-40!");
    assert!(!drags::touched(Touch::Moved([0.0, 60.0])));

    drags::touched(Touch::Down);
    assert!(drags::hold(&moves));
    assert!(drags::touched(Touch::Moved([0.0, 100.0])));
    assert!(drags::touched(Touch::Up));
    heard(" move:0 move:0! menu");

    drags::touched(Touch::Down);
    assert!(drags::hold(&moves));
    assert!(drags::touched(Touch::Cancelled));
    heard(" move:0 move:0!");

    drags::touched(Touch::Down);
    assert!(drags::hold(&moves));
    assert!(drags::touched(Touch::Moved([20.0, 100.0])));
    assert!(drags::touched(Touch::Moved([50.0, 90.0])));
    heard(" move:0 move:-10/30@50,90");
    assert!(drags::touched(Touch::Up));
    heard(" move:-10/30@50,90!");

    assert!(drags::hold(&moves), "the finger is already gone");
    heard(" menu");
    stop_host();
}

#[test]
fn node_insert_long_press() {
    let (_turn, work) = &scenario("node_insert_long_press");
    let root = work.join("node-insert-long-press-host");
    plugin(
        &root,
        "held",
        &manifest("astral.node-insert-long-press-test", &["ui.insert"]),
        "astral.ui.insert('message.content:', fn()\n  return { { type = 'text', text = 'both', action = 'open', long_action = 'menu' }, { type = 'text', text = 'held', long_action = 'copy' }, { type = 'text', text = 'tap', action = 'open' } }\nend, fn(node, action) astral.state.pressed = action end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000014",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_014,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!(count, 3);
    let both = c_text(&inserted[0].tap);
    let held = c_text(&inserted[1].tap);
    assert!(both.contains(":open|menu:200000000000000014"), "{both}");
    assert!(held.contains(":|copy:200000000000000014"), "{held}");

    let pressed = || {
        eval(
            "astral.node-insert-long-press-test",
            "return astral.state.pressed",
        )
    };

    assert!(nodes::press_inserted_node(&both));
    assert_eq!(pressed(), "open");
    assert!(nodes::long_press_inserted_node(&both));
    assert_eq!(pressed(), "menu");
    assert!(nodes::long_press_inserted_node(&held));
    assert_eq!(pressed(), "copy");
    assert!(nodes::press_inserted_node(&held));
    assert_eq!(pressed(), "copy");
    assert!(nodes::long_press_inserted_node(&c_text(&inserted[2].tap)));
    assert_eq!(pressed(), "copy");
    stop_host();
}

#[test]
fn menu_rows_name_the_row_they_follow() {
    let (_turn, work) = &scenario("menu_rows_name_the_row_they_follow");
    let root = work.join("menu-rows-host");
    plugin(
        &root,
        "menus",
        &manifest("astral.menu-rows-test", &["ui.message_actions"]),
        "astral.ui.menu_action('Below Pin', fn() end, { after = 'res://ic_mana_pin' })\nastral.ui.menu_action('Last', fn() end)\nastral.state.refused = tostring(select(2, pcall(astral.ui.menu_action, 'Lost', fn() end, { after = 'Pin' })))\nastral.state.elsewhere = tostring(select(2, pcall(astral.ui.message_action, 'Lost', fn() end, { after = 'res://ic_mana_pin' })))\n",
    );
    start_host(&root, developer_settings(&root), None);
    let mut entries: [AstralMenuEntry; 4] = unsafe { core::mem::zeroed() };

    assert_eq!(
        unsafe {
            nodes::astral_lua_popover_menu(
                c"channel:200000000000000001".as_ptr(),
                entries.as_mut_ptr(),
                entries.len(),
            )
        },
        2
    );
    assert_eq!(c_text(&entries[0].after), "res://ic_mana_pin");
    assert_eq!(c_text(&entries[1].after), "");
    assert!(eval("astral.menu-rows-test", "return astral.state.refused").contains("after must be"));
    assert!(
        eval("astral.menu-rows-test", "return astral.state.elsewhere")
            .contains("after only works with astral.ui.menu_action")
    );
    stop_host();
}

#[test]
fn node_insert_input() {
    let (_turn, work) = &scenario("node_insert_input");
    let root = work.join("node-insert-input-host");
    plugin(
        &root,
        "typed",
        &manifest("astral.node-insert-input-test", &["ui.insert"]),
        "astral.ui.insert('message.content:', fn()\n  return { { type = 'input', placeholder = 'Say something', action = 'send' }, { type = 'text', text = 'Send', action = 'send' } }\nend, fn(node, action, value) astral.state.pressed = action .. ':' .. tostring(value) end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000015",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_015,
        0,
    );

    let build = || {
        let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
        let mut at_start = 0;

        let count = unsafe {
            nodes::astral_lua_insert_nodes(
                &raw const target,
                inserted.as_mut_ptr(),
                INSERT_CAPACITY,
                &raw mut at_start,
            )
        };

        inserted.truncate(count as usize);
        inserted
    };

    let pressed = || {
        eval(
            "astral.node-insert-input-test",
            "return astral.state.pressed",
        )
    };

    let inserted = build();
    assert!(inserted[0].kind == INSERT_INPUT);
    assert_eq!(c_text(&inserted[0].placeholder), "Say something");
    let input = c_text(&inserted[0].tap);
    let button = c_text(&inserted[1].tap);
    assert!(input.starts_with("astral.type.") && input.contains(":send:200000000000000015"));
    assert!(nodes::type_in_inserted_node(&input, "hello"));
    assert_eq!(c_text(&build()[0].text), "hello");
    assert!(nodes::submit_inserted_node(&input));
    assert_eq!(pressed(), "send:hello");
    assert_eq!(c_text(&build()[0].text), "");
    assert!(nodes::type_in_inserted_node(&input, "again"));
    assert!(nodes::press_inserted_node(&button));
    assert_eq!(pressed(), "send:again");
    assert!(nodes::press_inserted_node(&button));
    assert_eq!(pressed(), "send:nil");
    assert!(!nodes::type_in_inserted_node("astral.tap.1:send:2", "x"));
    stop_host();
}

#[test]
fn node_insert() {
    let (_turn, work) = &scenario("node_insert");
    let root = work.join("node-insert-host");
    plugin(
        &root,
        "inserter",
        &manifest("astral.node-insert-test", &["ui.insert"]),
        "astral.ui.insert('message.content:', function(node)\n  return { type = 'view', row = true, absolute = true, background = '#202020', action = 'open', position = 'start',\n    children = { { type = 'text', text = 'Hi ' .. node.key, color = 0xFFFFFFFF, bold = true, action = 'child' },\n      { type = 'slider', value = 0.25, steps = 4, fill = true, action = 'volume' },\n      { type = 'native', kind = 'ring', width = 24, props = { thickness = 3, on = { 'press' } } },\n      { type = 'text', text = 'themed', color = 'text' }, { type = 'image', icon = 'res://ic_mana_star', color = 'text' } } }\nend, function(node, action, value) astral.state.pressed = action .. ':' .. node.message_id .. (value and (':' .. value) or '') end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(
        c"message.content:200000000000000011",
        c"view",
        "message.content:".len(),
        200_000_000_000_000_011,
        0,
    );
    let mut inserted = vec![AstralInsertNode::empty(); INSERT_CAPACITY];
    let mut at_start = 0;

    let count = unsafe {
        nodes::astral_lua_insert_nodes(
            &raw const target,
            inserted.as_mut_ptr(),
            INSERT_CAPACITY,
            &raw mut at_start,
        )
    };

    assert_eq!((count, at_start), (6, 1));
    assert!(
        inserted[4].kind == INSERT_TEXT
            && inserted[4].fields == INSERT_FOLLOW_TEXT
            && inserted[4].color == 0
    );
    assert!(
        inserted[5].kind == INSERT_IMAGE
            && inserted[5].fields == INSERT_FOLLOW_TEXT
            && inserted[5].color == 0
    );
    assert_eq!(inserted[1].fields & INSERT_FOLLOW_TEXT, 0);
    assert!(inserted[3].kind == INSERT_NATIVE && inserted[3].parent == 0);
    assert_eq!(c_text(&inserted[3].native_kind), "ring");
    let props: Value =
        serde_json::from_str(inserted[3].native_props.as_ref().expect("props").text())
            .expect("native props");
    assert_eq!(props, json!({"on": ["press"], "thickness": 3}));
    assert!(
        inserted[0].kind == INSERT_VIEW
            && inserted[0].parent == -1
            && inserted[0].fields & INSERT_ROW != 0
    );
    assert_eq!(inserted[0].background, 0xFF20_2020);
    assert!(inserted[1].kind == INSERT_TEXT && inserted[1].parent == 0);
    assert_eq!(c_text(&inserted[1].text), "Hi 200000000000000011");
    let tap = c_text(&inserted[0].tap);
    assert!(tap.starts_with("astral.tap.overflow.") && tap.contains(":open:200000000000000011"));
    let child_tap = c_text(&inserted[1].tap);
    assert!(child_tap.starts_with("astral.tap.overflow."));
    assert!(nodes::press_inserted_node(&child_tap));
    assert!(nodes::press_inserted_node(&tap));
    assert_eq!(
        eval("astral.node-insert-test", "return astral.state.pressed"),
        "open:200000000000000011"
    );
    assert!(inserted[2].kind == INSERT_SLIDER && inserted[2].parent == 0);
    assert_eq!((inserted[2].value, inserted[2].steps), (0.25, 4));
    let slider_tap = c_text(&inserted[2].tap);
    assert!(
        slider_tap.starts_with("astral.slide.")
            && slider_tap.contains(":volume:200000000000000011")
    );
    assert!(nodes::slide_inserted_node(&slider_tap, 0.75));
    assert_eq!(
        eval("astral.node-insert-test", "return astral.state.pressed"),
        "volume:200000000000000011:0.75"
    );
    assert!(!nodes::press_inserted_node("astral.tap.999999:open:1"));
    stop_host();
}

fn compiled_chunk(source: &str, chunk: &str) -> Vec<u8> {
    let mut lua = OwnedLua::new();
    assert!(lua.load(source.as_bytes(), chunk, Mode::Text));

    lua.dump(false).expect("bytecode")
}

#[test]
fn internal_plugins_stay_on() {
    let (_turn, work) = &scenario("internal_plugins_stay_on");
    let root = work.join("internal-host");
    std::fs::create_dir_all(root.join("plugins")).expect("plugins");
    plugin(
        &root,
        "pretender",
        &manifest("astral.pretender", &["internal", "diagnostics"]),
        "return true",
    );
    plugin(
        &root,
        "outsider",
        &manifest("astral.outsider", &["diagnostics"]),
        "return true",
    );
    plugin(
        &root,
        "clipper",
        &manifest(
            "astral.clipper",
            &["phoenix.Clipboard", "phoenix.StoreKit", "ui.clipboard"],
        ),
        "return true",
    );
    support::start_host_with(&root, developer_settings(&root), None, true);
    assert_eq!(
        eval(
            "astral.debug",
            "return astral.diagnostics.pack('{}'):sub(1, 29)"
        ),
        "ASTRAL_DEBUG_COMPRESSED:ast1:"
    );
    assert!(
        eval(
            "astral.pretender",
            "return select(2, pcall(astral.diagnostics.pack, '{}'))"
        )
        .contains("only available to astral's internal plugins")
    );
    assert!(
        eval(
            "astral.outsider",
            "return select(2, pcall(astral.diagnostics.archive))"
        )
        .contains("permission 'internal'")
    );
    assert_eq!(
        eval(
            "astral.debug",
            "return tostring(astral.phoenix.call('Clipboard', 'setString'))"
        ),
        "false"
    );
    assert_eq!(
        eval(
            "astral.debug",
            "return type(astral.phoenix.methods('Clipboard'))"
        ),
        "table"
    );
    assert!(
        eval(
            "astral.pretender",
            "return select(2, pcall(astral.phoenix.call, 'Clipboard', 'setString'))"
        )
        .contains("needs 'phoenix.Clipboard'")
    );
    assert_eq!(
        eval(
            "astral.clipper",
            "return tostring(astral.phoenix.call('Clipboard', 'setString'))"
        ),
        "false"
    );
    assert!(
        eval(
            "astral.clipper",
            "return select(2, pcall(astral.phoenix.call, 'StoreKit', 'products'))"
        )
        .contains("is withheld")
    );
    assert!(
        eval(
            "astral.clipper",
            "return select(2, pcall(astral.keys.register, {input = 'k', title = 'Find'}, print))"
        )
        .contains("unavailable")
    );
    lua_host::keys::set_supported(true);
    let built_in = lua_host::keys::commands().len();
    let id: u64 = eval(
        "astral.clipper",
        "PRESSED = 0 return astral.keys.register({input = 'K', modifiers = {'command', 'shift'}, title = 'Find'}, function() PRESSED = PRESSED + 1 end)",
    )
    .parse()
    .unwrap();
    let published = lua_host::keys::commands();
    assert_eq!(published.len(), built_in + 1);
    let added = published
        .iter()
        .find(|command| command.id == id)
        .expect("the added shortcut");
    assert_eq!(
        (added.input.as_str(), added.modifiers),
        ("k", lua_host::keys::COMMAND | lua_host::keys::SHIFT)
    );
    assert!(lua_host::keys::press(id));
    assert_eq!(eval("astral.clipper", "return PRESSED"), "1");
    assert!(
        eval(
            "astral.clipper",
            "return select(2, pcall(astral.keys.register, {input = 'kk', title = 'x'}, print))"
        )
        .contains("one character")
    );
    eval(
        "astral.clipper",
        &format!("astral.keys.unregister({id}) return true"),
    );
    assert_eq!(lua_host::keys::commands().len(), built_in);
    assert!(!lua_host::keys::press(id));
    lua_host::keys::set_supported(false);
    assert_eq!(
        eval(
            "astral.clipper",
            "return type(select(2, astral.phoenix.call('Clipboard', 'getString', nil, function() end)))"
        ),
        "string"
    );
    assert!(
        eval(
            "astral.outsider",
            "return astral.image.measure('astral', 11) > 0 and 'measured' or 'zero'"
        )
        .contains("measured")
    );
    let identifier = "astral.support-gate";
    let listed = lua_host::plugins_json();
    let gate = listed
        .as_array()
        .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == identifier))
        .cloned()
        .expect("internal plugin listed");
    assert_eq!(
        (gate["internal"].as_bool(), gate["signed"].as_bool()),
        (Some(true), Some(true))
    );
    assert_eq!(lua_host::plugin_json(identifier), Some(gate));
    assert_eq!(lua_host::plugin_json("astral.not-there"), None);
    assert!(
        root.join("internal")
            .join(identifier)
            .join("main.lua")
            .is_file()
    );
    lua_host::set_enabled(identifier, false);
    lua_host::remove(identifier);
    let still = lua_host::plugin_list();
    let entry = still
        .as_array()
        .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == identifier))
        .cloned()
        .expect("internal plugin kept");
    assert_eq!(
        (entry["enabled"].as_bool(), entry["running"].as_bool()),
        (Some(true), Some(true))
    );
    stop_host();
}

#[test]
fn bytecode_only_when_signed() {
    let (_turn, work) = &scenario("bytecode_only_when_signed");
    let root = work.join("bytecode-host");

    for name in ["signed", "unsigned"] {
        plugin(
            &root,
            name,
            &format!(
                "id = 'astral.bytecode-{name}'\nname = 'Bytecode'\nversion = '1.0'\nmain = 'main.lua'\n"
            ),
            "astral.state.from = 'source'\nastral.state.module = require('lib.helper')\n",
        );
        write(
            &root.join("plugins").join(name).join("lib/helper.lua"),
            "return 'source module'\n",
        );
    }

    std::fs::write(
        root.join("plugins/signed/main.luac"),
        compiled_chunk(
            "astral.state.from = 'bytecode'\nastral.state.module = require('lib.helper')\n",
            "=astral.bytecode-signed",
        ),
    )
    .expect("main");
    std::fs::write(
        root.join("plugins/signed/lib/helper.luac"),
        compiled_chunk(
            "return 'bytecode module'\n",
            "=astral.bytecode-signed/lib.helper",
        ),
    )
    .expect("helper");
    std::fs::write(
        root.join("plugins/unsigned/main.luac"),
        b"\x1bLua not really bytecode",
    )
    .expect("fake");
    on("verifySignature", |arguments| {
        json!(
            !arguments[0]
                .as_str()
                .unwrap_or_default()
                .contains("unsigned")
        )
    });
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.bytecode-signed",
            "return astral.state.from .. ':' .. astral.state.module"
        ),
        "bytecode:bytecode module"
    );
    assert_eq!(
        eval(
            "astral.bytecode-unsigned",
            "return astral.state.from .. ':' .. astral.state.module"
        ),
        "source:source module"
    );
    stop_host();
}

#[test]
fn signed_plugins_prepare_in_parallel() {
    let (_turn, work) = &scenario("signed_plugins_prepare_in_parallel");
    let root = work.join("prepared-host");

    for name in ["first", "second", "third", "stale"] {
        plugin(
            &root,
            name,
            &format!(
                "id = 'astral.prepared-{name}'\nname = 'Prepared'\nversion = '1.0'\nmain = 'main.lua'\n"
            ),
            "astral.state.from = 'source'\n",
        );

        let chunk = if name == "stale" {
            b"\x1bLua not really bytecode".to_vec()
        } else {
            compiled_chunk(
                &format!("astral.state.from = 'bytecode {name}'\n"),
                &format!("=astral.prepared-{name}"),
            )
        };

        std::fs::write(root.join("plugins").join(name).join("main.luac"), chunk).expect("main");
    }

    on("verifySignature", |_| json!(true));
    start_host(&root, developer_settings(&root), None);

    for name in ["first", "second", "third"] {
        assert_eq!(
            eval(
                &format!("astral.prepared-{name}"),
                "return astral.state.from"
            ),
            format!("bytecode {name}")
        );
    }

    assert_ne!(
        eval(
            "astral.prepared-stale",
            "return tostring(astral.state.from)"
        ),
        "bytecode stale"
    );
    stop_host();
}

#[test]
fn unsigned_plugins_type_check_api_calls() {
    let (_turn, work) = &scenario("type_checks");
    let root = work.join("type-check-host");

    for name in ["signed", "unsigned"] {
        plugin(
            &root,
            name,
            &format!(
                "id = 'astral.typed-{name}'\nname = 'Typed'\nversion = '1.0'\nmain = 'main.lua'\n"
            ),
            "",
        );
    }

    on("verifySignature", |arguments| {
        json!(
            !arguments[0]
                .as_str()
                .unwrap_or_default()
                .contains("unsigned")
        )
    });
    let lines = recorder::<String>();
    let logged = lines.clone();
    on("developerLog", move |arguments| {
        push(
            &logged,
            arguments[0].as_str().unwrap_or_default().to_owned(),
        );
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);
    let wrong = "pcall(astral.settings.get, 5) pcall(astral.settings.get, 5) astral.settings.get('fine') return 'done'";
    assert_eq!(eval("astral.typed-signed", wrong), "done");
    assert_eq!(eval("astral.typed-unsigned", wrong), "done");
    let warnings: Vec<String> = recorded(&lines)
        .into_iter()
        .filter(|line| line.contains("type check"))
        .collect();
    assert_eq!(
        warnings,
        [
            "astral.typed-unsigned type check: astral.settings.get: argument 1 'key' expects string, got number"
        ]
    );
    stop_host();
}

#[test]
fn misspelled_names_are_explained() {
    let (_turn, work) = &scenario("misspelled_names_are_explained");
    let root = work.join("suggestion-host");
    plugin(
        &root,
        "speller",
        &manifest("astral.speller", &["discord.message"]),
        "astral.settings.switch('enabled', 'Enabled', true)\n",
    );
    on("verifySignature", |_| json!(false));
    let lines = recorder::<String>();
    let logged = lines.clone();
    on("developerLog", move |arguments| {
        push(
            &logged,
            arguments[0].as_str().unwrap_or_default().to_owned(),
        );
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);

    let failure = |code: &str| {
        eval(
            "astral.speller",
            &format!("return select(2, pcall(function() {code} end))"),
        )
    };

    assert!(failure("return astral.Event.AppForegroun").contains("did you mean 'AppForeground'?"));
    assert!(!failure("return astral.Event.Hovercraft").contains("did you mean"));
    assert!(
        failure("astral.discord.message('1', '2')")
            .contains("it declares 'discord.message'; did you mean 'discord.messages'?")
    );
    assert_eq!(
        eval("astral.speller", "return tostring(astral.nothing == nil)"),
        "true"
    );
    eval(
        "astral.speller",
        "astral.settings.get('enable') astral.settings.get('enable') astral.settings.get('enabled') astral.settings.get('last_seen') return ''",
    );
    let found = recorded(&lines);
    let about = |text: &str| found.iter().filter(|line| line.contains(text)).count();
    assert_eq!(
        about("no setting is called 'enable'; did you mean 'enabled'?"),
        1
    );
    assert_eq!(about("no setting is called"), 1);
    assert_eq!(
        about("permission 'discord.message' does not exist; did you mean 'discord.messages'?"),
        1
    );
    stop_host();
}

#[test]
fn signed_bytecode_keeps_error_lines() {
    let (_turn, work) = &scenario("signed_bytecode_keeps_error_lines");
    let root = work.join("stripped-host");
    let main = "astral.state.ready = true\nfunction astral.state.boom()\n  local missing = nil\n  return missing.field\nend\nastral.state.helper = require('lib.helper')\n";
    let helper = "return function()\n  error('helper failed')\nend\n";
    plugin(
        &root,
        "stripped",
        "id = 'astral.stripped'\nname = 'Stripped'\nversion = '1.0'\nmain = 'main.lua'\n",
        main,
    );
    write(&root.join("plugins/stripped/lib/helper.lua"), helper);
    std::fs::write(
        root.join("plugins/stripped/main.luac"),
        compiled_chunk(main, "=astral.stripped"),
    )
    .expect("main");
    std::fs::write(
        root.join("plugins/stripped/lib/helper.luac"),
        compiled_chunk(helper, "=astral.stripped/lib.helper"),
    )
    .expect("helper");
    on("verifySignature", |_| json!(true));
    start_host(&root, developer_settings(&root), None);
    let indexed = eval("astral.stripped", "astral.state.boom()");
    assert!(
        indexed.contains("astral.stripped:4: attempt to index"),
        "{indexed}"
    );
    let raised = eval("astral.stripped", "astral.state.helper()");
    assert!(
        raised.contains("astral.stripped/lib.helper:2: helper failed"),
        "{raised}"
    );
    stop_host();
}

#[test]
fn settings_schema_draws_the_page() {
    let (_turn, work) = &scenario("settings_schema_draws_the_page");
    let root = work.join("schema-host");
    plugin(
        &root,
        "schema",
        &manifest("astral.schema", &[]),
        "astral.state.seen = tostring(astral.settings.values.replace) .. ':' .. tostring(astral.settings.get('style'))\nastral.settings.switch('own', 'Own switch', false)\n",
    );
    write(
        &root.join("plugins/schema/settings.toml"),
        "[[setting]]\nkey = 'replace'\ntype = 'switch'\ntitle = 'REPLACE'\ndefault = true\n\n[[setting]]\nkey = 'style'\ntype = 'choice'\ntitle = 'STYLE'\ndefault = 'R'\nchoices = [{ value = 'f', title = 'F' }, { value = 'R', title = 'R' }]\n",
    );
    write(
        &root.join("plugins/schema/i18n/en-US.toml"),
        "REPLACE = 'Replace times'\nSTYLE = 'Style'\nF = 'Full'\nR = 'Relative'\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(eval("astral.schema", "return astral.state.seen"), "true:R");
    let page = lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == "astral.schema")
        .map(ToString::to_string)
        .unwrap_or_default();
    assert!(
        page.contains("Replace times") && page.contains("Relative"),
        "{page}"
    );

    lua_host::reapply_settings_schema(
        "astral.schema",
        "[[setting]]\nkey = 'size'\ntype = 'number'\ntitle = 'Size now'\ndefault = 3\nmin = 1\nmax = 9\n\n[[setting]]\nkey = 'replace'\ntype = 'switch'\ntitle = 'REPLACE'\ndefault = true\n",
    )
    .expect("applied");
    assert_eq!(
        eval("astral.schema", "return astral.settings.get('size')"),
        "3"
    );
    let mut switches: Vec<(u64, String)> = lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == "astral.schema")
        .and_then(|plugin| plugin["switches"].as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|row| Some((row["order"].as_u64()?, row["key"].as_str()?.to_owned())))
        .collect();
    switches.sort();
    let rows: Vec<String> = switches.into_iter().map(|(_, key)| key).collect();
    assert_eq!(rows, ["size", "replace", "own"]);
    assert!(lua_host::reapply_settings_schema("astral.schema", "nothing = 1").is_err());
    stop_host();
}

#[test]
fn enums_build_on_first_use() {
    let (_turn, work) = &scenario("enums_build_on_first_use");
    let root = work.join("lazy-enum-host");
    plugin(
        &root,
        "lazy",
        &manifest("astral.lazy", &[]),
        "return true\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.lazy",
            "local before = rawget(astral, 'TextStyle') == nil local style = astral.TextStyle return tostring(before) .. ':' .. style.Bold .. ':' .. tostring(rawget(astral, 'TextStyle') == style) .. ':' .. tostring(astral.NotAnEnum)"
        ),
        "true:1:true:nil"
    );
    stop_host();
}

#[test]
fn platform_names_the_running_platform() {
    let (_turn, work) = &scenario("platform_names_the_running_platform");
    let root = work.join("platform-host");
    plugin(
        &root,
        "platform",
        &manifest("astral.platform", &[]),
        "astral.state.seen = astral.platform\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval("astral.platform", "return astral.state.seen"),
        astral_core::lua::platform_constants::current()
    );
    stop_host();
}

#[test]
fn a_crash_turns_off_only_the_blamed_plugin() {
    let (_turn, work) = &scenario("a_crash_turns_off_only_the_blamed_plugin");
    let root = work.join("crash-host");
    plugin(
        &root,
        "blamed",
        &manifest("astral.blamed", &["storage"]),
        "astral.state.loaded = true\n",
    );
    plugin(
        &root,
        "bystander",
        &manifest("astral.bystander", &["storage"]),
        "astral.state.loaded = true\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(astral_core::lua::host::turn_off_after_crash(
        "astral.blamed"
    ));
    assert!(!astral_core::lua::host::turn_off_after_crash(
        "astral.blamed"
    ));

    let enabled = |id: &str| {
        astral_core::lua::host::plugins_json()
            .as_array()
            .unwrap()
            .iter()
            .find(|plugin| plugin["id"] == id)
            .map(|plugin| plugin["enabled"].as_bool() == Some(true))
            .unwrap()
    };

    assert!(!enabled("astral.blamed"));
    assert!(enabled("astral.bystander"));
    stop_host();

    start_host(&root, developer_settings(&root), None);
    assert!(!enabled("astral.blamed"));
    assert!(astral_core::lua::host::turn_off_after_crash(
        "astral.not-loaded-yet"
    ));
    stop_host();

    let settings = developer_settings(&root);
    astral_core::lua::host::use_settings(settings);
    assert!(astral_core::lua::host::turn_off_after_crash(
        "astral.bystander"
    ));
    start_host(&root, settings, None);
    assert!(!enabled("astral.bystander"));
    stop_host();
}

#[test]
fn plugin_scopes_limit_where_events_arrive() {
    let (_turn, work) = &scenario("plugin_scopes_limit_where_events_arrive");
    use astral_core::lua::host::scopes::{self, Mode, Scope};
    let root = work.join("scope-host");
    plugin(
        &root,
        "scoped",
        &manifest("astral.scoped", &["ui.composer"]),
        "astral.state.seen = ''\nastral.events.on(astral.Event.ComposerChange, function(change) astral.state.seen = astral.state.seen .. change.channel_id .. ';' end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let seen = || eval("astral.scoped", "return astral.state.seen");

    scopes::set(
        "astral.scoped",
        Scope {
            mode: Mode::Only,
            guilds: Vec::new(),
            channels: vec!["111".into()],
        },
    );
    events::emit_composer_change("222", "a");
    events::emit_composer_change("111", "b");
    assert_eq!(seen(), "111;");

    scopes::set(
        "astral.scoped",
        Scope {
            mode: Mode::Except,
            guilds: Vec::new(),
            channels: vec!["111".into()],
        },
    );
    events::emit_composer_change("111", "c");
    events::emit_composer_change("222", "d");
    assert_eq!(seen(), "111;222;");
    stop_host();

    start_host(&root, developer_settings(&root), None);
    assert_eq!(scopes::get("astral.scoped").mode, Mode::Except);
    scopes::set("astral.scoped", Scope::default());
    events::emit_composer_change("111", "e");
    assert_eq!(seen(), "111;");
    stop_host();
}

const REFUSED_CALLS: usize = 8;
const DRAW_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);

#[test]
fn a_turned_off_permission_is_no_plugin_error() {
    let (_turn, work) = &scenario("a_turned_off_permission_is_no_plugin_error");
    let root = work.join("refused-host");
    plugin(
        &root,
        "refused",
        &manifest("astral.refused", &["storage", "events.messages"]),
        "astral.state.calls = 0\nastral.events.on('message.create', function() astral.state.calls += 1 astral.storage.set('a', 1) end)\n",
    );
    astral_core::lua::host::set_permission_revoked("astral.refused", "storage", true);
    start_host(&root, developer_settings(&root), None);

    for _ in 0..REFUSED_CALLS {
        assert!(
            process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000001","channel_id":"200000000000000002","author":{"id":"200000000000000003"},"mentions":[],"content":"hi"}}"#).is_none()
        );
    }

    assert_eq!(
        eval("astral.refused", "return astral.state.calls"),
        REFUSED_CALLS.to_string()
    );
    assert!(running("astral.refused"));
    stop_host();
}

fn draw_overview() {
    let overview = support::batch::Batch::overview();

    let mut buffer = astral_core::wire::out::AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            overview.0.as_ptr(),
            overview.0.len(),
            &raw mut buffer,
        );
        astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer);
    }
}

const NEAR_ROWS: i32 = 3;

#[test]
fn selectors_describe_what_is_near() {
    let (_turn, work) = &scenario("selectors_describe_what_is_near");
    let root = work.join("near-host");
    plugin(
        &root,
        "near",
        &manifest("astral.near", &["ui.insert", "ui.patch"]),
        r"
            local AVATAR = { source = 'https://cdn.discordapp.com/avatars/' }
            astral.state.inserted, astral.state.patched = 0, 0
            astral.ui.insert({ id = 'message.author:', nearest = AVATAR, path = '^' }, fn()
                astral.state.inserted += 1
                return { type = 'text', text = 'near' }
            end)
            astral.ui.patch({ id = 'message.author:', around = { AVATAR, { type = 'view' } } }, fn()
                astral.state.patched += 1
                return { opacity = 0.5 }
            end)
            astral.ui.insert({ id = 'message.author:', after = { type = 'player' } }, fn()
                error('no player is near')
            end)
        ",
    );
    start_host(&root, developer_settings(&root), None);
    astral_core::wire::insert::astral_wire_set_node_inserter(Some(nodes::astral_lua_insert_nodes));
    astral_core::wire::patch::astral_wire_set_node_patcher(Some(nodes::astral_lua_patch_node));
    draw(&support::batch::Batch::chat(NEAR_ROWS));
    assert_eq!(
        eval(
            "astral.near",
            "return astral.state.inserted .. ' ' .. astral.state.patched"
        ),
        format!("{NEAR_ROWS} {NEAR_ROWS}")
    );
    assert_eq!(
        eval(
            "astral.near",
            "return tostring(pcall(astral.ui.insert, { id = 'x', nearest = {} }, fn() end))"
        ),
        "false"
    );
    astral_core::wire::insert::astral_wire_set_node_inserter(None);
    astral_core::wire::patch::astral_wire_set_node_patcher(None);
    stop_host();
}

const DRAWN_AVATARS: i32 = 5;

fn draw(batch: &support::batch::Batch) {
    let mut buffer = astral_core::wire::out::AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            batch.0.as_ptr(),
            batch.0.len(),
            &raw mut buffer,
        );
        astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer);
    }
}

#[test]
fn refreshing_one_user_draws_only_their_rows() {
    let (_turn, work) = &scenario("refreshing_one_user_draws_only_their_rows");
    let root = work.join("scoped-refresh-host");
    plugin(
        &root,
        "rings",
        &manifest("astral.rings", &["ui.patch"]),
        "astral.settings.switch('big', 'Big', false)\nastral.state.drawn, astral.state.width = {}, 0\nastral.ui.patch({ source = 'https://cdn.discordapp.com/avatars/' }, fn(node) table.insert(astral.state.drawn, tostring(node.key)) astral.state.width += 1 return { border_width = 1, border_color = 0xFF000000 + astral.state.width } end)\n",
    );
    on("refreshDecorations", |_| {
        astral_core::app::refresh_decorations();
        Value::Null
    });
    on("refreshParts", |_| {
        astral_core::app::refresh_parts();
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);
    astral_core::wire::patch::astral_wire_set_node_patcher(Some(nodes::astral_lua_patch_node));
    draw(&support::batch::Batch::chat(DRAWN_AVATARS));

    let drawn_by = |call: &str| {
        eval(
            "astral.rings",
            &format!("astral.state.drawn = {{}} astral.ui.refresh({call})"),
        );
        let changed = !astral_core::app::pending_updates().is_empty();
        let drawn = eval(
            "astral.rings",
            "return table.concat(astral.state.drawn, ' ')",
        );

        (drawn, changed)
    };

    let everything = drawn_by("").0;
    assert_eq!(
        everything.split(' ').count(),
        usize::try_from(DRAWN_AVATARS).expect("count")
    );
    assert_eq!(
        drawn_by("{ user = '500000000000000002' }"),
        ("500000000000000002/a.png".to_owned(), true)
    );
    assert_eq!(
        drawn_by("{ user = '500000000000000099' }"),
        (String::new(), false)
    );
    eval("astral.rings", "astral.state.drawn = {}");
    ui::set_switch("astral.rings", "big", true);
    astral_core::app::pending_updates();
    assert_eq!(
        eval(
            "astral.rings",
            "return table.concat(astral.state.drawn, ' ')"
        )
        .len(),
        everything.len(),
        "a setting that changed draws everything without the addon asking"
    );
    eval("astral.rings", "astral.ui.refresh()");
    assert_eq!(
        drawn_by("{ user = '500000000000000002' }").0.len(),
        everything.len(),
        "a full refresh that waits stays full"
    );
    assert_eq!(drawn_by("{ other = 1 }").0.len(), everything.len());
    assert_eq!(
        drawn_by("{ element = 'https://cdn.discordapp.com/avatars/500000000000000003' }").0,
        "500000000000000003/a.png"
    );
    assert_eq!(drawn_by("{ element = 'composer' }"), (String::new(), false));
    assert_eq!(
        drawn_by(
            "{ element = { 'composer', 'https://cdn.discordapp.com/avatars/500000000000000003' } }"
        )
        .0,
        "500000000000000003/a.png"
    );
    assert_eq!(
        eval(
            "astral.rings",
            "return tostring(pcall(astral.ui.refresh, { element = { '' } }))"
        ),
        "false"
    );

    astral_core::wire::refresh_scope::record(true);
    drawn_by("");
    let asked = astral_core::wire::refresh_scope::take_asked();
    assert_eq!(
        asked.iter().filter(|part| part.changed).count(),
        everything.split(' ').count()
    );
    drawn_by("{ user = '500000000000000002' }");
    assert!(astral_core::wire::refresh_scope::take_asked().is_empty());
    astral_core::wire::refresh_scope::record(false);
    assert_eq!(
        eval(
            "astral.rings",
            "return tostring(pcall(astral.ui.refresh, { user = 'nobody' }))"
        ),
        "false"
    );
    astral_core::wire::patch::astral_wire_set_node_patcher(None);
    stop_host();
}

#[test]
fn a_failing_insert_never_blocks_the_draw() {
    let (_turn, work) = &scenario("a_failing_insert_never_blocks_the_draw");
    let root = work.join("failing-insert-host");

    let insert = |body: &str| {
        format!(
            "astral.state.calls = 0\nastral.ui.insert('settings.row.', fn() astral.state.calls += 1 {body} end)\n"
        )
    };

    plugin(
        &root,
        "broken",
        &manifest("astral.broken-insert", &["ui.insert"]),
        &insert("error('broken')"),
    );
    plugin(
        &root,
        "refused",
        &manifest("astral.refused-insert", &["ui.insert", "storage"]),
        &insert("astral.storage.set('a', 1)"),
    );
    astral_core::lua::host::set_permission_revoked("astral.refused-insert", "storage", true);
    start_host(&root, developer_settings(&root), None);
    astral_core::wire::insert::astral_wire_set_node_inserter(Some(nodes::astral_lua_insert_nodes));
    let (done, drawn) = std::sync::mpsc::channel();

    std::thread::spawn(move || {
        draw_overview();
        let _ = done.send(());
    });

    drawn
        .recv_timeout(DRAW_LIMIT)
        .expect("the draw finishes when a plugin fails in it");
    astral_core::wire::insert::astral_wire_set_node_inserter(None);
    eventually("the broken plugin stops", || {
        !running("astral.broken-insert")
    });
    assert!(running("astral.refused-insert"));
    assert_ne!(
        eval("astral.refused-insert", "return astral.state.calls"),
        "0"
    );
    stop_host();
}

#[test]
fn revoked_permissions_take_effect_on_restart() {
    let (_turn, work) = &scenario("revoked_permissions_take_effect_on_restart");
    let root = work.join("revoke-host");
    plugin(
        &root,
        "revoke",
        &manifest("astral.revoke", &["storage"]),
        "astral.state.loaded = true\n",
    );
    start_host(&root, developer_settings(&root), None);
    let stores = "return tostring(pcall(astral.storage.set, 'k', 1))";
    assert_eq!(eval("astral.revoke", stores), "true");

    astral_core::lua::host::set_permission_revoked("astral.revoke", "storage", true);
    astral_core::lua::host::set_enabled("astral.revoke", true);
    assert_eq!(eval("astral.revoke", stores), "false");
    assert_eq!(
        astral_core::lua::host::revoked_permissions("astral.revoke"),
        ["storage"]
    );

    astral_core::lua::host::set_permission_revoked("astral.revoke", "storage", false);
    astral_core::lua::host::set_enabled("astral.revoke", true);
    assert_eq!(eval("astral.revoke", stores), "true");
    stop_host();
}

type Shared<T> = Arc<Mutex<T>>;
type Sheets = Shared<Vec<(u64, Value)>>;

fn eventually(what: &str, ready: impl Fn() -> bool) {
    for _ in 0..300 {
        if ready() {
            return;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    panic!("{what}");
}

fn shown(sheets: &Sheets) -> u64 {
    sheets.lock().unwrap().last().map_or(0, |(sheet, _)| *sheet)
}

fn asking_host(root: &Path) -> (Sheets, Shared<Vec<u64>>) {
    let sheets: Sheets = Shared::default();
    let sent: Shared<Vec<u64>> = Shared::default();
    let opened = sheets.clone();
    on("openSheet", move |arguments| {
        opened.lock().unwrap().push((
            arguments[0].as_u64().unwrap_or_default(),
            arguments[1].clone(),
        ));
        json!(true)
    });
    on("closeSheet", |_| Value::Null);
    let requests = sent.clone();
    on("networkRequest", move |arguments| {
        requests
            .lock()
            .unwrap()
            .push(arguments[0].as_u64().unwrap_or_default());
        Value::Null
    });
    support::start_asking_host(root, developer_settings(root));

    (sheets, sent)
}

const SIGN_IN: &str = "return tostring(astral.discord.authorize('123', { 'identify', 'guilds' }, function(code, location, failure) astral.storage.set('code', code or failure) end, { state = 'a b', redirect_uri = 'https://app.example/callback' }))";

#[test]
fn signing_in_to_an_app_asks_first() {
    let (_turn, work) = &scenario("signing_in_to_an_app_asks_first");
    use astral_core::lua::host::sheet_event;

    let root = work.join("authorize-host");
    let id = "astral.sign-in";
    plugin(
        &root,
        "sign-in",
        &manifest(id, &["discord.api", "storage"]),
        "return true",
    );

    let (sheets, _) = asking_host(&root);
    let sent: Shared<Vec<(u64, Value)>> = Shared::default();
    let record = sent.clone();
    on("discordRequest", move |arguments| {
        record.lock().unwrap().push((
            arguments[0].as_u64().unwrap_or_default(),
            arguments[1].clone(),
        ));
        Value::Null
    });
    astral_core::lua::host::set_permission_always(id, "discord.api", true);

    let sign_in = || number(&eval(id, SIGN_IN));
    let code = || eval(id, "return tostring(astral.storage.get('code'))");
    let latest = || sent.lock().unwrap().last().cloned().expect("a request");

    sign_in();
    let (lookup, options) = latest();
    assert_eq!(options["method"], "GET");
    assert_eq!(
        options["path"],
        "/oauth2/authorize?client_id=123&response_type=code&scope=identify%20guilds&redirect_uri=https%3A%2F%2Fapp.example%2Fcallback&state=a%20b"
    );
    assert_eq!(
        eval(
            id,
            &format!("return tostring(pcall(function() {SIGN_IN} end))")
        ),
        "false"
    );
    lua_host::complete_network_request(
        lookup,
        &json!({"status": 200, "ok": true, "body": r#"{"application":{"name":"Example App"}}"#}),
    );
    eventually("the question opens", || sheets.lock().unwrap().len() == 1);
    let question = sheets.lock().unwrap()[0].1.to_string();

    for part in [
        "Example App",
        "See which servers you're in",
        "See your username",
        "app.example",
    ] {
        assert!(question.contains(part), "{part} in {question}");
    }

    assert_eq!(sent.lock().unwrap().len(), 1);
    sheet_event(shown(&sheets), "authorize.deny", "", false);
    eventually("no is an answer", || code() == "declined");
    assert_eq!(sent.lock().unwrap().len(), 1);

    let request = sign_in();
    lua_host::complete_network_request(latest().0, &json!({"status": 404, "ok": false}));
    eventually("asks again", || sheets.lock().unwrap().len() == 2);
    assert!(sheets.lock().unwrap()[1].1.to_string().contains("(123)"));
    sheet_event(shown(&sheets), "authorize.allow", "", false);
    eventually("the sign-in goes out", || latest().0 == request);
    assert_eq!(latest().1["method"], "POST");
    lua_host::complete_network_request(
        request,
        &json!({"status": 200, "ok": true, "body": r#"{"location":"https://app.example/callback?code=abc123&state=a%20b"}"#}),
    );
    assert_eq!(code(), "abc123");

    let again = sign_in();
    assert_eq!(latest().0, again);
    assert_eq!(sheets.lock().unwrap().len(), 2);

    eval(
        id,
        "astral.discord.authorize('123', { 'identify', 'guilds', 'email' }, function() end) return ''",
    );
    assert_eq!(latest().1["method"], "GET");
    lua_host::complete_network_request(latest().0, &json!({"status": 200, "ok": true}));
    eventually("more access asks again", || {
        sheets.lock().unwrap().len() == 3
    });

    for path in [
        "/oauth2/authorize?client_id=123&client_id=456&scope=identify",
        "/oauth2/authorize?client_id=123",
        "/oauth2/%61uthorize?client_id=123&scope=identify",
    ] {
        assert_eq!(
            eval(
                id,
                &format!(
                    "return tostring(pcall(astral.discord.request, {{ method = 'POST', path = '{path}' }}, function() end))"
                ),
            ),
            "false",
            "{path}"
        );
    }

    stop_host();
}

static NATIVE_FRAMES: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

unsafe fn keep_native_frame(bytes: *const u8, length: usize) -> core::ffi::c_int {
    NATIVE_FRAMES
        .lock()
        .unwrap()
        .push(unsafe { core::slice::from_raw_parts(bytes, length) }.to_vec());

    1
}

#[test]
fn native_calls_follow_the_same_rules() {
    let (_turn, work) = &scenario("native_calls_follow_the_same_rules");
    use astral_core::lua::host::sheet_event;
    use astral_core::wire::{host_names, host_send};

    let root = work.join("native-rules-host");
    let id = "astral.native-rules";
    let limits = "network_hosts = ['listed.example']\n";
    let declared = manifest(
        id,
        &[
            "phoenix.Networking",
            "phoenix.Storage",
            "phoenix.Contacts",
            "phoenix.Browser",
            "phoenix.Voice",
            "phoenix.Clipboard",
            "network",
            "microphone",
        ],
    );
    plugin(
        &root,
        "native-rules",
        &format!("{declared}{limits}"),
        "return true",
    );

    let (sheets, _) = asking_host(&root);
    host_names::install(
        [
            ("Networking", 1),
            ("Networking.request", 2),
            ("Storage", 3),
            ("Storage.get", 4),
            ("Contacts", 5),
            ("Contacts.read", 6),
            ("Browser", 7),
            ("Browser.open", 8),
            ("Voice", 9),
            ("Voice.recordStart", 10),
            ("Clipboard", 11),
            ("Clipboard.getString", 12),
            ("url", 13),
        ]
        .map(|(name, number)| (name.to_owned(), number)),
    );
    host_send::astral_host_calls_set_invoker(Some(keep_native_frame));
    NATIVE_FRAMES.lock().unwrap().clear();

    let refusal = |call: &str| {
        eval(
            id,
            &format!("return tostring(select(2, pcall(astral.phoenix.call, {call})))"),
        )
    };

    let frames = || NATIVE_FRAMES.lock().unwrap().len();

    for method in [
        "'Networking', 'request'",
        "'Storage', 'get'",
        "'Contacts', 'read'",
    ] {
        assert!(refusal(method).contains("is withheld"), "{method}");
    }

    for (call, reason) in [
        (
            "'Browser', 'open', { url = 'https://other.example/' }",
            "other.example is not listed in network_hosts",
        ),
        (
            "'Browser', 'open', { url = 'file:///var/mobile/x' }",
            "cannot name a file",
        ),
        ("'Clipboard', 'getString'", "'ui.clipboard' is not declared"),
    ] {
        assert!(refusal(call).contains(reason), "{call}");
    }

    assert_eq!(
        eval(
            id,
            "local names = {} for name in pairs(astral.phoenix.methods('.')) do table.insert(names, name) end table.sort(names) return table.concat(names, ' ')"
        ),
        "Browser.open Clipboard.getString Voice.recordStart"
    );
    assert!(sheets.lock().unwrap().is_empty());
    assert_eq!(
        refusal("'Browser', 'open', { url = 'https://listed.example/' }"),
        "true"
    );
    assert_eq!(refusal("'Voice', 'recordStart'"), "true");
    eventually("one question covers both calls", || {
        sheets.lock().unwrap().len() == 1
    });
    assert_eq!(frames(), 0);
    sheet_event(shown(&sheets), "permission.once", "", false);
    eventually("both calls go out", || frames() == 2);

    astral_core::lua::host::set_permission_revoked(id, "phoenix.Browser", true);
    assert!(
        refusal("'Browser', 'open', { url = 'https://listed.example/' }").contains("is turned off")
    );
    let listed = lua_host::plugins_json();
    let shown_permissions = listed
        .as_array()
        .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == id))
        .map(|plugin| plugin["permissions"].to_string())
        .unwrap_or_default();
    assert!(shown_permissions.contains("phoenix.Browser"));
    assert_eq!(frames(), 2);
    stop_host();

    let (sheets, _) = asking_host(&root);
    assert_eq!(refusal("'Voice', 'recordStart'"), "true");
    eventually("asks again after a restart", || {
        sheets.lock().unwrap().len() == 1
    });
    sheet_event(shown(&sheets), "permission.deny", "", false);
    eventually("a refused call never goes out", || {
        refusal("'Voice', 'recordStart'").contains("'microphone' is turned off")
    });
    assert_eq!(frames(), 2);
    host_send::astral_host_calls_set_invoker(None);
    stop_host();
}

#[test]
fn sensitive_permissions_ask_on_first_use() {
    let (_turn, work) = &scenario("sensitive_permissions_ask_on_first_use");
    use astral_core::lua::host::{always_permissions, sheet_event};

    let root = work.join("ask-host");
    let id = "astral.ask";
    plugin(
        &root,
        "ask",
        &manifest(id, &["network", "discord.messages.send", "ui.dialogs"]),
        "astral.state.answers = {}\nfn astral.state.go(path) return astral.net.request({ url = 'https://example.com/' .. path }, fn(r) table.insert(astral.state.answers, tostring(r.ok) .. ':' .. tostring(r.error)) end) end\nastral.messages.transform(fn(text) return text .. '!' end)\n",
    );

    let go = |path: &str| {
        eval(
            id,
            &format!("return tostring(astral.state.go('{path}') > 0)"),
        )
    };

    let answers = || eval(id, "return table.concat(astral.state.answers, ',')");
    let transform = || events::transform_outgoing_message("1", "create", "hi");

    let (sheets, sent) = asking_host(&root);
    assert_eq!(go("a"), "true");
    assert_eq!(go("b"), "true");
    assert_eq!(transform(), None);
    eventually("one sheet opens", || sheets.lock().unwrap().len() == 1);
    assert!(sent.lock().unwrap().is_empty());
    let undecided = astral_core::lua::host::permission_prompt::undecided_names;
    let asked = undecided(unsafe { &*astral_core::lua::host::find(id).unwrap() });
    assert_eq!(asked, ["discord.messages.send", "network"]);
    eval(id, "astral.net.cancel(astral.state.go('c')) return ''");

    sheet_event(shown(&sheets), "", "", true);
    eventually("dismissing refuses", || {
        answers() == "false:permission denied,false:permission denied"
    });
    assert_eq!(
        eval(id, "return tostring(pcall(astral.state.go, 'd'))"),
        "false"
    );
    assert_eq!(sheets.lock().unwrap().len(), 1);
    stop_host();

    let (sheets, sent) = asking_host(&root);
    go("a");
    eventually("asks again after a restart", || {
        sheets.lock().unwrap().len() == 1
    });
    sheet_event(shown(&sheets), "permission.once", "", false);
    eventually("once sends it", || sent.lock().unwrap().len() == 1);
    go("b");
    assert_eq!(sent.lock().unwrap().len(), 2);
    assert_eq!(transform().as_deref(), Some("hi!"));
    assert!(always_permissions(id).is_empty());
    stop_host();

    let (sheets, sent) = asking_host(&root);
    go("a");
    eventually("once does not persist", || {
        sheets.lock().unwrap().len() == 1
    });
    sheet_event(shown(&sheets), "permission.always", "", false);
    sheet_event(shown(&sheets), "", "", true);
    eventually("always sends it", || sent.lock().unwrap().len() == 1);
    stop_host();

    let (sheets, sent) = asking_host(&root);
    go("a");
    assert_eq!(sent.lock().unwrap().len(), 1);
    assert!(sheets.lock().unwrap().is_empty());
    astral_core::lua::host::set_permission_always(id, "network", false);
    go("b");
    eventually("asks for what is left", || {
        sheets.lock().unwrap().len() == 1
    });
    sheet_event(shown(&sheets), "permission.deny", "", false);
    eventually("deny persists", || {
        astral_core::lua::host::revoked_permissions(id) == ["network"]
    });
    assert_eq!(
        eval(id, "return tostring(pcall(astral.state.go, 'c'))"),
        "false"
    );
    stop_host();
}

#[test]
fn a_start_that_needs_a_permission_waits_for_the_answer() {
    let (_turn, work) = &scenario("a_start_that_needs_a_permission_waits_for_the_answer");
    let root = work.join("ask-start-host");
    let id = "astral.early";
    plugin(
        &root,
        "early",
        &manifest(id, &["gateway.send", "storage"]),
        "astral.storage.set('starts', (astral.storage.get('starts') or 0) + 1)\nastral.gateway.resend_presence()\nastral.state.ready = true\nif astral.storage.get('breaks') then error('broken') end\n",
    );
    let failures: Shared<Vec<Value>> = Shared::default();

    let started_host = || {
        let recorded = failures.clone();
        on("recordFailure", move |arguments| {
            recorded.lock().unwrap().push(arguments[2].clone());
            Value::Null
        });

        asking_host(&root).0
    };

    let starts = || {
        lua_host::api::stored(id)
            .into_iter()
            .find(|(key, _)| key == "starts")
            .map_or(0, |(_, value)| value.as_i64().unwrap_or_default())
    };

    let before = starts();

    let runs = |sheets: &Sheets, action: &str| {
        astral_core::lua::host::sheet_event(shown(sheets), action, "", action.is_empty());
    };

    let sheets = started_host();
    eventually("a start asks its question", || {
        sheets.lock().unwrap().len() == 1
    });
    assert_eq!(starts(), before + 1);
    runs(&sheets, "permission.once");
    eventually("the plugin starts once allowed", || starts() == before + 2);
    assert_eq!(eval(id, "return tostring(astral.state.ready)"), "true");
    assert!(failures.lock().unwrap().is_empty());
    stop_host();

    let sheets = started_host();
    eventually("it asks again", || sheets.lock().unwrap().len() == 1);
    runs(&sheets, "");
    eventually("a refusal is final", || starts() == before + 4);
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(starts(), before + 4);
    assert_eq!(sheets.lock().unwrap().len(), 1);
    assert!(failures.lock().unwrap().is_empty());
    stop_host();

    lua_host::api::storage().set(id, "breaks", &json!(true));
    let sheets = started_host();
    eventually("it asks a third time", || sheets.lock().unwrap().len() == 1);
    runs(&sheets, "permission.once");
    eventually("another error is reported", || {
        !failures.lock().unwrap().is_empty()
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert_eq!(starts(), before + 6);
    stop_host();
}

#[test]
fn one_answer_can_allow_every_plugin() {
    let (_turn, work) = &scenario("one_answer_can_allow_every_plugin");
    let root = work.join("ask-all-host");

    for name in ["first", "second", "third"] {
        plugin(
            &root,
            name,
            &manifest(&format!("astral.{name}"), &["network"]),
            &format!("astral.net.request({{ url = 'https://example.com/{name}' }}, fn() end)\n"),
        );
    }

    let (sheets, sent) = asking_host(&root);
    eventually("one sheet opens", || sheets.lock().unwrap().len() == 1);
    assert!(sent.lock().unwrap().is_empty());
    lua_host::sheet_event(shown(&sheets), "permission.always_all", "", false);
    eventually("every request is sent", || sent.lock().unwrap().len() == 3);
    assert_eq!(sheets.lock().unwrap().len(), 1);
    stop_host();
}

#[test]
fn voice_tracks_states_and_speaking() {
    let (_turn, work) = &scenario("voice_tracks_states_and_speaking");
    let root = work.join("voice-host");
    plugin(
        &root,
        "voice",
        &manifest("astral.voice-test", &["discord.voice"]),
        "astral.state.events = {}\nastral.events.on(astral.Event.VoiceState, fn(state) table.insert(astral.state.events, 'state:' .. state.user_id .. ':' .. tostring(state.channel_id)) end)\nastral.events.on(astral.Event.VoiceSpeaking, fn(change) table.insert(astral.state.events, 'speaking:' .. change.user_id .. ':' .. tostring(change.speaking)) end)\n",
    );
    plugin(
        &root,
        "no-voice",
        &manifest("astral.voice-denied", &[]),
        "astral.state.denied = not pcall(astral.voice.state)\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(events::needs_gateway_events());
    process(
        r#"{"op":0,"t":"INITIAL_GUILD","d":{"id":"1","voice_states":[{"user_id":"11","channel_id":"5","self_mute":true}]}}"#,
    );
    process(r#"{"op":0,"t":"READY","d":{"user":{"id":"10"},"guilds":[{"id":"2"}]}}"#);
    process(
        r#"{"op":0,"t":"VOICE_STATE_UPDATE","d":{"user_id":"10","channel_id":"5","guild_id":"1","self_deaf":true,"self_video":false}}"#,
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "local me = astral.voice.state() return me.channel_id .. ':' .. tostring(me.self_deaf) .. ':' .. tostring(me.self_mute)"
        ),
        "5:true:false"
    );
    astral_core::lua::host::voice_gateway::process_incoming(
        br#"{"op":5,"d":{"user_id":"11","ssrc":42,"speaking":1}}"#,
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "local names = {} for _, member in astral.voice.members() do names[#names + 1] = member.user_id .. (member.speaking and '+' or '') .. (member.me and '*' or '') end table.sort(names) return table.concat(names, ',') .. '|' .. table.concat(astral.voice.speaking(), ',')"
        ),
        "10*,11+|11"
    );
    astral_core::lua::host::voice_gateway::process_incoming(
        br#"{"op":4,"d":{"audio_codec":"opus","video_codec":"AV1","mode":"aead_aes256_gcm_rtpsize"}}"#,
    );
    astral_core::lua::host::voice_gateway::process_outgoing(
        br#"{"op":12,"d":{"audio_ssrc":1,"video_ssrc":2,"streams":[{"type":"video","rid":"100","active":true,"quality":100,"max_bitrate":2500000,"max_framerate":30,"max_resolution":{"type":"fixed","width":1280,"height":720}}]}}"#,
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "local media = astral.voice.media() local stream = media.streams[1] return media.audio_codec .. ':' .. media.video_codec .. ':' .. stream.rid .. ':' .. stream.width .. 'x' .. stream.height .. '@' .. stream.framerate .. ':' .. stream.bitrate"
        ),
        "opus:AV1:100:1280x720@30:2500000"
    );
    astral_core::lua::host::voice_gateway::process_incoming(
        br#"{"op":5,"d":{"ssrc":42,"speaking":0}}"#,
    );
    process(
        r#"{"op":0,"t":"VOICE_STATE_UPDATE","d":{"user_id":"10","channel_id":null,"guild_id":"1"}}"#,
    );
    assert_eq!(
        eval("astral.voice-test", "return tostring(astral.voice.state())"),
        "nil"
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "local media = astral.voice.media() return tostring(media.video_codec) .. ':' .. #media.streams"
        ),
        "nil:0"
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "return astral.Seam.UserPanel .. '|' .. astral.Seam.VoiceButtons"
        ),
        "you-bar-card|voice-panel-buttons"
    );
    assert_eq!(
        eval(
            "astral.voice-test",
            "return table.concat(astral.state.events, ',')"
        ),
        "state:10:5,speaking:11:true,speaking:11:false,state:10:nil"
    );
    assert_eq!(
        eval(
            "astral.voice-denied",
            "return tostring(astral.state.denied)"
        ),
        "true"
    );
    stop_host();
}

#[test]
fn ai_generation_takes_a_schema_and_tools() {
    let (_turn, work) = &scenario("ai_generation_takes_a_schema_and_tools");
    let root = work.join("ai-host");
    plugin(
        &root,
        "ai",
        &manifest("astral.ai-tools", &["ai", "storage"]),
        "astral.state.answers = {}\n",
    );
    let started = Arc::new(Mutex::new(Value::Null));
    let seen = started.clone();
    on(
        "aiAvailability",
        |_| json!({ "available": true, "reason": "available" }),
    );
    on("aiGenerate", move |arguments| {
        *seen.lock().expect("ai") = arguments.clone();
        Value::Bool(true)
    });
    start_host(&root, developer_settings(&root), None);
    let request = eval(
        "astral.ai-tools",
        "return astral.ai.generate('Weather?', { schema = { type = 'object', properties = { summary = { type = 'string' } }, required = { 'summary' } }, tools = { { name = 'forecast', description = 'Forecast for a city', parameters = { type = 'object', properties = { city = { type = 'string' } } }, call = fn(arguments) return { city = arguments.city, sky = 'clear' } end } } }, fn(result) astral.state.answers.result = result end)",
    );
    let request: u64 = request.parse().expect("request id");
    let arguments = started.lock().expect("ai").clone();
    let spec: Value = serde_json::from_str(arguments[4].as_str().unwrap_or("{}")).expect("spec");
    assert_eq!(spec["schema"]["required"], json!(["summary"]));
    assert_eq!(spec["tools"][0]["name"], "forecast");
    assert_eq!(
        spec["tools"][0]["parameters"]["properties"]["city"]["type"],
        "string"
    );
    let answer: Value = serde_json::from_str(&astral_core::app::ai_tool_call(
        request,
        "forecast",
        r#"{"city":"Vienna"}"#,
    ))
    .expect("tool answer");
    assert_eq!(answer, json!({ "city": "Vienna", "sky": "clear" }));
    assert!(astral_core::app::ai_tool_call(request, "missing", "{}").starts_with("error:"));
    astral_core::app::complete_ai_generation(
        request,
        &json!({ "text": "{\"summary\":\"clear\"}" }),
    );
    assert_eq!(
        eval("astral.ai-tools", "return astral.state.answers.result.text"),
        "{\"summary\":\"clear\"}"
    );
    assert!(astral_core::app::ai_tool_call(request, "forecast", "{}").starts_with("error:"));
    assert_eq!(
        eval(
            "astral.ai-tools",
            "local ok, failure = pcall(astral.ai.generate, 'x', { tools = { { name = 'bad name', description = 'd', call = fn() end } } }, fn() end) return tostring(ok) .. ' ' .. tostring(failure:find('letters, digits', 1, true) ~= nil)"
        ),
        "false true"
    );
    stop_host();
}

#[test]
fn translations_resolve_signed_string_ids() {
    let (_turn, work) = &scenario("translations_resolve_signed_string_ids");
    let root = work.join("string-ids-host");
    plugin(
        &root,
        "ids",
        &manifest("astral.ids", &[]),
        "astral.state.seen = astral.i18n.t(0) .. '|' .. astral.i18n.t(1, { name = 'astral' }) .. '|' .. astral.i18n.t('ZED')\n",
    );
    write(
        &root.join("plugins/ids/i18n/en-US.toml"),
        "ZED = 'Last'\nALPHA = 'First'\nGREET = 'Hi {name}'\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval("astral.ids", "return astral.state.seen"),
        "First|Hi astral|Last"
    );
    stop_host();
}

#[test]
fn translations_pick_plural_forms_and_format_numbers() {
    let (_turn, work) = &scenario("translations_pick_plural_forms_and_format_numbers");
    let root = work.join("plurals-host");
    plugin(
        &root,
        "plurals",
        &manifest("astral.plurals", &[]),
        "local t = astral.i18n.t\nastral.state.seen = t('FILES', { count = 1 }) .. '|' .. t('FILES', { count = 4 }) .. '|' .. t('FILES') .. '|' .. astral.i18n.number(1234.5, { fraction = 1 }) .. '|' .. tostring(astral.i18n.date(0) ~= nil) .. '|' .. tostring(astral.i18n.fold('ÉCOLE') == astral.i18n.fold('école')) .. '|' .. astral.i18n.compare('Äpfel', 'Zebra')\n",
    );
    write(
        &root.join("plugins/plurals/i18n/en-US.toml"),
        "[FILES]\none = '{count} file'\nother = '{count} files'\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval("astral.plurals", "return astral.state.seen"),
        "1 file|4 files|{count} files|1,234.5|true|true|-1"
    );
    stop_host();
}

#[test]
fn shared_modules() {
    let (_turn, work) = &scenario("shared_modules");
    let root = work.join("shared-host");
    plugin(
        &root,
        "library",
        "id = 'astral.library'\nname = 'Library'\nversion = '1.0'\nmain = 'main.lua'\nshared_modules = ['lib.greet']\n",
        "return true",
    );
    write(
        &root.join("plugins/library/lib/greet.lua"),
        "return function(name) return 'hi ' .. name end\n",
    );
    write(
        &root.join("plugins/library/lib/private.lua"),
        "return 'secret'\n",
    );
    plugin(
        &root,
        "consumer",
        &manifest("astral.consumer", &[]),
        "astral.state.greeting = require('@astral.library/lib.greet')('ada')\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval("astral.consumer", "return astral.state.greeting"),
        "hi ada"
    );
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(require, '@astral.library/lib.private'))"
        )
        .contains("does not share")
    );
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(require, '@astral.missing/lib.greet'))"
        )
        .contains("not installed")
    );
    stop_host();
}

fn running(identifier: &str) -> bool {
    lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .any(|plugin| plugin["id"] == identifier && plugin["running"] == true)
}

fn plugin_error(identifier: &str) -> String {
    lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .find(|plugin| plugin["id"] == identifier)
        .and_then(|plugin| plugin["error"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

#[test]
fn push_notifications_are_rewritten() {
    let (_turn, work) = &scenario("push_notifications_are_rewritten");
    use astral_core::lua::host::events::PushRewrite;

    let root = work.join("push-rewrite-host");
    plugin(
        &root,
        "push-rewriter",
        &manifest("astral.push-rewriter", &["ui.notifications"]),
        "astral.events.on('notification.push', function(push)\n  if push.body:find('spoiler', 1, true) then return false end\n  if push.title == 'loud' then return { title = 'quiet', body = push.body:upper() } end\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);

    assert!(matches!(
        astral_core::app::rewrite_push("plain", "nothing to change", ""),
        PushRewrite::Keep
    ));
    assert!(matches!(
        astral_core::app::rewrite_push("anyone", "a spoiler here", ""),
        PushRewrite::Drop
    ));

    match astral_core::app::rewrite_push("loud", "hello", "200000000000000007") {
        PushRewrite::Change { title, body } => {
            assert_eq!(title, "quiet");
            assert_eq!(body, "HELLO");
        }
        _ => panic!("the push was not rewritten"),
    }

    stop_host();
}

#[test]
fn settings_links_move_on_when_the_next_screen_is_there() {
    let (_turn, work) = &scenario("settings_links_move_on_when_the_next_screen_is_there");
    use astral_core::app::{links, press_outcome};
    use std::time::{Duration, Instant};

    const SCREENS: [&str; 3] = [
        "you_bar_profile_button",
        "you_tab_settings_button",
        "settings.row.account",
    ];

    const ARRIVES_AFTER: Duration = Duration::from_millis(120);
    const LIMIT: Duration = Duration::from_millis(1500);

    let root = work.join("settings-links-host");
    let screen = Arc::new(Mutex::new((0, Instant::now())));
    let shown = screen.clone();
    on("pressNode", move |arguments| {
        let locate = press_outcome::locating();
        let mut shown = shown.lock().unwrap();
        let there = shown.1.elapsed() >= ARRIVES_AFTER && arguments[0] == json!(SCREENS[shown.0]);

        if there && !locate {
            *shown = ((shown.0 + 1).min(SCREENS.len() - 1), Instant::now());
        }

        press_outcome::performed(there);
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);
    std::thread::sleep(ARRIVES_AFTER);
    let started = Instant::now();
    links::open_discord_settings("account");

    while screen.lock().unwrap().0 < SCREENS.len() - 1 && started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(5));
    }

    let took = started.elapsed();
    assert!(took < Duration::from_millis(900), "the walk took {took:?}");
    std::thread::sleep(ARRIVES_AFTER * 3);
    stop_host();
}

#[test]
fn settings_links_wait_for_a_busy_phone() {
    let (_turn, work) = &scenario("settings_links_wait_for_a_busy_phone");
    use astral_core::app::{links, press_outcome};
    use std::time::{Duration, Instant};

    const SCREENS: [&str; 3] = [
        "you_bar_profile_button",
        "you_tab_settings_button",
        "settings.row.account",
    ];

    const ANSWERS_AFTER: Duration = Duration::from_millis(200);
    const LIMIT: Duration = Duration::from_secs(20);

    let root = work.join("busy-settings-links-host");
    let screen = Arc::new(Mutex::new(0));
    let shown = screen.clone();
    let pressed = recorder::<Value>();
    let record = pressed.clone();
    on("pressNode", move |arguments| {
        let locate = press_outcome::locating();
        let wanted = arguments[0].clone();
        let shown = shown.clone();

        if !locate {
            push(&record, wanted.clone());
        }

        press_outcome::queued();
        std::thread::spawn(move || {
            std::thread::sleep(ANSWERS_AFTER);
            let mut shown = shown.lock().unwrap();
            let there = SCREENS
                .get(*shown)
                .is_some_and(|name| wanted == json!(name));

            if there && !locate {
                *shown += 1;
            }

            press_outcome::finished(there, None);
        });
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);
    let started = Instant::now();
    links::open_discord_settings("account");

    while *screen.lock().unwrap() < SCREENS.len() && started.elapsed() < LIMIT {
        std::thread::sleep(Duration::from_millis(5));
    }

    std::thread::sleep(ANSWERS_AFTER * 3);
    let pressed = recorded(&pressed);
    assert_eq!(*screen.lock().unwrap(), SCREENS.len(), "{pressed:?}");
    assert!(!pressed.contains(&json!("nav.back")), "{pressed:?}");
    stop_host();
}

#[test]
fn press_labels() {
    let (_turn, work) = &scenario("press_labels");
    let root = work.join("press-labels-host");
    plugin(
        &root,
        "presser",
        &manifest("astral.presser", &["ui.press"]),
        "return true",
    );
    let presses = recorder::<Value>();
    let record = presses.clone();
    on("pressNode", move |arguments| {
        push(&record, arguments.clone());
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    eval(
        "astral.presser",
        "astral.ui.press('navigation.messages', { after = 1, label = 'Favorites' })",
    );
    assert_eq!(
        last(&presses),
        Some(json!(["navigation.messages", false, 1.0, "Favorites"]))
    );
    eval(
        "astral.presser",
        "astral.ui.press('you_bar_profile_button')",
    );
    assert_eq!(
        last(&presses),
        Some(json!(["you_bar_profile_button", false, 0.0, ""]))
    );
    assert!(
        eval(
            "astral.presser",
            "return select(2, pcall(astral.ui.press, 'x', { label = string.rep('a', 129) }))"
        )
        .contains("label is up to 128 characters")
    );
    stop_host();
}

#[test]
fn account_switch() {
    let (_turn, work) = &scenario("account_switch");
    let root = work.join("account-switch-host");
    plugin(
        &root,
        "switcher",
        "id = 'astral.switcher'\nname = 'Switcher'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.lifecycle', 'storage']\n",
        "astral.state.switches = {}\nastral.events.on(astral.Event.AccountSwitch, function(event) astral.state.switches[#astral.state.switches + 1] = event.previous_user_id .. '>' .. event.user_id end)\n",
    );
    start_host(&root, developer_settings(&root), None);

    let ready = |user: &str| {
        format!(
            r#"{{"op":0,"t":"READY","s":1,"d":{{"user":{{"id":"{user}","username":"u{user}"}}}}}}"#
        )
    };

    assert!(
        eval(
            "astral.switcher",
            "return select(2, pcall(astral.storage.account.get, 'x'))"
        )
        .contains("no account has signed in yet")
    );
    process(&ready("100000000000000001"));
    assert_eq!(
        eval("astral.switcher", "return #astral.state.switches"),
        "0"
    );
    eval(
        "astral.switcher",
        "astral.storage.set('shared', 1) astral.storage.account.set('draft', 'first')",
    );
    process(&ready("100000000000000001"));
    assert_eq!(
        eval("astral.switcher", "return #astral.state.switches"),
        "0"
    );

    process(&ready("100000000000000002"));
    assert_eq!(
        eval("astral.switcher", "return astral.state.switches[1]"),
        "100000000000000001>100000000000000002"
    );
    assert_eq!(
        eval(
            "astral.switcher",
            "return tostring(astral.storage.account.get('draft'))"
        ),
        "nil"
    );
    assert_eq!(
        eval("astral.switcher", "return astral.storage.get('shared')"),
        "1"
    );
    eval(
        "astral.switcher",
        "astral.storage.account.set('draft', 'second')",
    );

    process(&ready("100000000000000001"));
    assert_eq!(
        eval(
            "astral.switcher",
            "return astral.storage.account.get('draft')"
        ),
        "first"
    );
    assert_eq!(
        eval(
            "astral.switcher",
            "return table.concat(astral.storage.account.keys(), ',')"
        ),
        "draft"
    );
    assert_eq!(
        eval(
            "astral.switcher",
            "return table.concat(astral.storage.keys(), ',')"
        ),
        "shared"
    );
    assert_eq!(
        eval("astral.switcher", "return #astral.state.switches"),
        "2"
    );
    stop_host();
}

#[test]
fn plugin_apis() {
    let (_turn, work) = &scenario("plugin_apis");
    let root = work.join("plugin-apis-host");
    plugin(
        &root,
        "formatter",
        "id = 'astral.formatter'\nname = 'Formatter'\nversion = '1.0'\nmain = 'main.lua'\nactivate_on = ['event:TYPING_START']\n[provides]\napi = 'format@1.2'\n",
        "astral.state.calls = 0\nastral.plugins.expose('format@1.2', {\n  shout = function(text, times) astral.state.calls += 1 return string.rep(text:upper(), times or 1) end,\n  describe = function(value) return { kind = type(value), size = #value } end,\n  broken = function() error('boom') end,\n})\n",
    );
    plugin(
        &root,
        "consumer",
        "id = 'astral.consumer'\nname = 'Consumer'\nversion = '1.0'\nmain = 'main.lua'\n[uses]\napi = ['format@1.1']\n",
        "astral.state.format = astral.plugins.use('format@1.1')\n",
    );
    plugin(
        &root,
        "orphan",
        "id = 'astral.orphan'\nname = 'Orphan'\nversion = '1.0'\nmain = 'main.lua'\n[uses]\napi = 'missing@1'\n",
        "",
    );
    start_host(&root, developer_settings(&root), None);

    assert!(running("astral.consumer"));
    assert!(running("astral.formatter"));
    assert_eq!(
        eval(
            "astral.consumer",
            "return astral.state.format.shout('hi', 2)"
        ),
        "HIHI"
    );
    assert_eq!(
        eval(
            "astral.consumer",
            "local d = astral.state.format.describe({1, 2, 3}) return d.kind .. d.size"
        ),
        "table3"
    );
    assert_eq!(
        eval(
            "astral.consumer",
            "local d = astral.state.format.describe({ { nested = { true } }, 2 }) return d.kind .. d.size"
        ),
        "table2"
    );
    assert_eq!(eval("astral.formatter", "return astral.state.calls"), "1");
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(astral.state.format.broken))"
        )
        .contains("format@1.2.broken failed in astral.formatter")
    );
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(astral.state.format.shout, function() end))"
        )
        .contains("not JSON-compatible")
    );
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(astral.plugins.use, 'other@1'))"
        )
        .contains("add [uses] api")
    );
    assert!(
        eval(
            "astral.formatter",
            "return select(2, pcall(astral.plugins.expose, 'format@2', {}))"
        )
        .contains("add [provides] api")
    );
    assert!(!running("astral.orphan"));
    assert!(plugin_error("astral.orphan").contains("needs a plugin that provides missing@1"));

    lua_host::set_enabled("astral.formatter", false);
    assert!(
        eval(
            "astral.consumer",
            "return select(2, pcall(astral.state.format.shout, 'x'))"
        )
        .contains("is not running")
    );
    stop_host();
}

#[test]
fn idle_start() {
    let (_turn, work) = &scenario("idle_start");
    let root = work.join("idle-host");
    plugin(
        &root,
        "later",
        "id = 'astral.later'\nname = 'Later'\nversion = '1.0'\nmain = 'main.lua'\nstart = 'idle'\n",
        "astral.state.started = true",
    );
    plugin(
        &root,
        "now",
        &manifest("astral.now", &[]),
        "astral.state.started = true",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(running("astral.now"));
    assert!(!running("astral.later"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);

    while !running("astral.later") && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }

    assert_eq!(eval("astral.later", "return astral.state.started"), "true");
    stop_host();
}

#[test]
fn an_addon_that_starts_after_its_files_were_replaced_uses_its_own_files() {
    const MANIFEST: &str = "id = 'astral.waits'\nname = 'Waits'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway']\nactivate_on = ['event:TYPING_START']\n";
    let (_turn, work) = &scenario("replaced_before_start");
    let root = work.join("replaced-host");
    let plugins = root.join("plugins");
    plugin(
        &root,
        "astral.waits",
        MANIFEST,
        "astral.state.text = require('lib.old').text",
    );
    std::fs::create_dir_all(plugins.join("astral.waits/lib")).unwrap();
    std::fs::write(
        plugins.join("astral.waits/lib/old.lua"),
        "return { text = 'old' }",
    )
    .unwrap();
    start_host(&root, developer_settings(&root), None);
    assert!(!running("astral.waits"));

    let staging = plugins.join(".astral.waits.installing");
    std::fs::create_dir_all(&staging).unwrap();
    std::fs::write(
        staging.join("manifest.toml"),
        MANIFEST.replace("1.0", "1.1"),
    )
    .unwrap();
    std::fs::write(staging.join("main.lua"), "astral.state.text = 'new'").unwrap();
    astral_core::plugins::rollback::replace_keeping_previous(&plugins, "astral.waits", &staging)
        .unwrap();
    process(r#"{"op":0,"t":"TYPING_START","s":1,"d":{"user_id":"3","channel_id":"2"}}"#);
    assert_eq!(eval("astral.waits", "return astral.state.text"), "old");

    lua_host::reload("astral.waits");
    process(r#"{"op":0,"t":"TYPING_START","s":2,"d":{"user_id":"3","channel_id":"2"}}"#);
    assert_eq!(eval("astral.waits", "return astral.state.text"), "new");
    stop_host();
}

#[test]
fn activate_on_gateway_event() {
    let (_turn, work) = &scenario("activate_on_gateway_event");
    let root = work.join("activate-on-host");
    plugin(
        &root,
        "typing",
        "id = 'astral.typing-watcher'\nname = 'Typing'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway']\nactivate_on = ['event:TYPING_START']\n",
        "astral.state.seen = {}\nastral.state.watch = astral.events.on('gateway', function(event) astral.state.seen[#astral.state.seen + 1] = event.type end, { types = { 'TYPING_START' } })\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(!running("astral.typing-watcher"));
    process(r#"{"op":0,"t":"MESSAGE_DELETE","s":1,"d":{"id":"1","channel_id":"2"}}"#);
    assert!(!running("astral.typing-watcher"));
    process(r#"{"op":0,"t":"TYPING_START","s":2,"d":{"user_id":"3","channel_id":"2"}}"#);
    assert!(running("astral.typing-watcher"));
    assert_eq!(
        eval(
            "astral.typing-watcher",
            "return #astral.state.seen .. astral.state.seen[1]"
        ),
        "1TYPING_START"
    );
    process(r#"{"op":0,"t":"PRESENCE_UPDATE","s":3,"d":{"user":{"id":"3"}}}"#);
    eval(
        "astral.typing-watcher",
        "astral.events.off(astral.state.watch) return ''",
    );
    let before = lua_host::times_locked();

    for number in 0..1000 {
        process(&format!(
            r#"{{"op":0,"t":"PRESENCE_UPDATE","s":{number},"d":{{"user":{{"id":"3"}}}}}}"#
        ));
    }

    assert_eq!(lua_host::times_locked(), before);
    lua_host::set_enabled("astral.typing-watcher", false);
    lua_host::set_enabled("astral.typing-watcher", true);
    assert!(!running("astral.typing-watcher"));
    process(r#"{"op":0,"t":"TYPING_START","s":4,"d":{"user_id":"3","channel_id":"2"}}"#);
    assert!(running("astral.typing-watcher"));
    stop_host();

    let root = work.join("activate-on-command-host");
    plugin(
        &root,
        "waker",
        "id = 'astral.command-waker'\nname = 'Waker'\nversion = '1.0'\ndescription = 'Wakes on demand'\nmain = 'main.lua'\npermissions = ['commands']\nactivate_on = ['command:/wake']\n",
        "astral.commands.register({name = 'wake', description = 'Wake', execute = function() return 'awake' end})\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(!running("astral.command-waker"));
    let listed = astral_core::lua::host::http::command_list();
    assert!(listed.as_array().into_iter().flatten().any(|command| command["name"] == "wake" && command["plugin"] == "astral.command-waker"));

    let context = astral_core::lua::host::http::CommandContext {
        channel_id: "100000000000000003".to_owned(),
        guild_id: None,
    };

    let reply = astral_core::lua::host::http::run_command("wake", &json!({}), &context);
    assert!(running("astral.command-waker"));
    assert!(
        matches!(reply, Some(astral_core::lua::host::http::CommandReply::Local(ref value)) if value["content"] == "awake")
    );
    stop_host();

    run_a_dormant_command_from_search(work);

    let root = work.join("activate-on-settings-host");
    plugin(
        &root,
        "settings-waker",
        "id = 'astral.settings-waker'\nname = 'Settings Waker'\nversion = '1.0'\nmain = 'main.lua'\nactivate_on = ['screen:settings']\n",
        "astral.state.started = true\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert!(!running("astral.settings-waker"));
    assert!(astral_core::lua::host::activate_for_screen(
        "astral.settings-waker",
        "settings"
    ));
    assert!(running("astral.settings-waker"));
    stop_host();
}

fn wait_for(what: &str, ready: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);

    while !ready() {
        assert!(std::time::Instant::now() < deadline, "waited for {what}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn captures_reach_the_plugin_that_asked() {
    use lua_host::capture::{Captured, MAX_BYTES};

    let asked = support::recorder::<Value>();

    for method in ["capturePhoto", "recordAudio", "stopRecording"] {
        let record = asked.clone();
        on(method, move |arguments| {
            push(&record, arguments.clone());
            json!(true)
        });
    }

    assert_eq!(
        eval(
            "astral.api-supported",
            "shots = {} photo_request = astral.camera.capture({ facing = 'front', max_size = 640 }, fn(photo, reason) shots[#shots + 1] = photo ? #photo.data .. photo.format .. photo.width .. 'x' .. photo.height : reason end) voice_request = astral.microphone.record({ seconds = 5 }, fn(clip, reason) shots[#shots + 1] = clip ? clip.format .. clip.duration_ms : reason end) return tostring(pcall(astral.camera.capture, { facing = 'side' }, fn() end)) .. tostring(pcall(astral.microphone.record, { seconds = 121 }, fn() end)) .. tostring(astral.microphone.stop(voice_request)) .. tostring(astral.microphone.stop(0))"
        ),
        "falsefalsetruefalse"
    );
    let calls = support::recorded(&asked);
    let photo = calls[0][0].as_u64().expect("a photo request");
    let voice = calls[1][0].as_u64().expect("a recording request");
    assert_eq!(calls[0], json!([photo, true, 640]));
    assert_eq!(calls[1], json!([voice, 5]));
    assert_eq!(calls[2], json!([voice]));

    let captured = |data, format, width, height, duration_ms| Captured {
        data,
        format,
        width,
        height,
        duration_ms,
    };

    let oversized = vec![0; MAX_BYTES + 1];
    astral_core::app::complete_capture(photo, Ok(captured(b"jpeg", "jpg", 640, 480, 0)));
    astral_core::app::complete_capture(photo, Err("late"));
    astral_core::app::complete_capture(voice, Ok(captured(&oversized, "m4a", 0, 0, 5000)));
    assert_eq!(
        eval("astral.api-supported", "return table.concat(shots, '|')"),
        "4jpg640x480|the capture exceeds 4 MiB"
    );
}

fn motion_reaches_plugins_at_their_own_rate() {
    const READINGS: u32 = 60;
    const GAP_MS: f64 = 1000.0 / 60.0;

    let rates = support::recorder::<i64>();
    let record = rates.clone();
    on("setMotion", move |arguments| {
        push(&record, arguments[0].as_i64().expect("a rate"));
        json!(true)
    });
    assert_eq!(
        eval(
            "astral.api-supported",
            "slow, fast = 0, 0 upright = nil slow_token = astral.motion.start(fn() slow = slow + 1 end, { rate = 10 }) fast_token = astral.motion.start(fn(sample) fast = fast + 1 upright = sample.pitch end, { rate = 60 }) return tostring(pcall(astral.motion.start, fn() end, { rate = 61 }))"
        ),
        "false"
    );
    assert_eq!(support::recorded(&rates), [10, 60]);

    for index in 0..READINGS {
        astral_core::app::motion_sample(lua_host::motion::Sample {
            at_ms: 1000.0 + f64::from(index) * GAP_MS,
            gravity: [0.0, -1.0, 0.0],
            ..Default::default()
        });
        let wanted = (index + 1).to_string();
        wait_for("a reading", || {
            eval("astral.api-supported", "return tostring(fast)") == wanted
                && !lua_host::motion::delivering()
        });
    }

    assert_eq!(
        eval(
            "astral.api-supported",
            "return string.format('%d %.2f', slow, upright)"
        ),
        "10 1.57"
    );
    astral_core::app::emit_event("app.background");
    astral_core::app::emit_event("app.foreground");
    assert_eq!(
        eval(
            "astral.api-supported",
            "return tostring(astral.motion.stop(fast_token)) .. tostring(astral.motion.stop(slow_token)) .. tostring(astral.motion.stop(slow_token))"
        ),
        "truetruefalse"
    );
    assert_eq!(support::recorded(&rates), [10, 60, 0, 60, 10, 0]);
}

fn shortcuts_open_the_search() {
    use astral_core::settings::pages::everywhere::{open_shortcut, publish_shortcuts};
    use lua_host::keys;

    let published = support::recorder::<String>();
    let record = published.clone();
    on("setIntents", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    publish_shortcuts();

    let listed: Value =
        serde_json::from_str(support::recorded(&published).last().expect("shortcuts"))
            .expect("json");
    assert_eq!(
        listed[0]["url"],
        "discord://-/astral/intent/astral/safe-start"
    );
    assert_eq!(listed[0]["suggested"], false);
    assert_eq!(listed[1]["url"], "discord://-/astral/intent/astral/search");
    assert_eq!(listed[1]["suggested"], true);
    assert!(open_shortcut("astral/search"));
    assert!(!open_shortcut("astral.example/search"));

    let command = keys::commands().remove(0);
    assert_eq!(command.input, "k");
    assert_eq!(command.modifiers, keys::COMMAND | keys::SHIFT);
    assert!(keys::press(command.id));
}

fn run_a_dormant_command_from_search(work: &Path) {
    use astral_core::app::{complete_confirm, questions};
    use astral_core::settings::pages::commands::start;

    let root = work.join("search-command-host");
    plugin(
        &root,
        "roller",
        "id = 'astral.roller'\nname = 'Roller'\nversion = '1.0'\ndescription = 'Rolls'\nmain = 'main.lua'\npermissions = ['commands']\nactivate_on = ['command:/roll']\n",
        "astral.commands.register({name = 'roll', description = 'Roll', options = {{name = 'sides', description = 'Sides', type = 'integer', required = true}}, execute = function(options, context) astral.state.sides = options.sides + 1 return {send = {content = 'rolled ' .. options.sides .. ' in ' .. context.channel_id}} end})\n",
    );
    start_host(&root, developer_settings(&root), None);
    let sent = support::recorder::<Value>();
    let record = sent.clone();
    on("discordRequest", move |arguments| {
        push(&record, arguments[1].clone());
        Value::Null
    });
    let prompts = support::recorder::<String>();
    let record = prompts.clone();
    support::on_page("editText", move |arguments, reply| {
        push(&record, text_at(arguments, 0));

        if let Some(reply) = reply {
            reply(Some("6".to_owned()));
        }

        Value::Null
    });
    draw(&support::batch::Batch::chat(1));
    support::configure_pages(core::ptr::null(), "0.0.1");
    assert!(!running("astral.roller"));

    let run = |accepted: bool| {
        eval("astral.roller", "astral.state.sides = nil");
        start("roll", 100_000_000_000_000_003);
        wait_for("the command", || {
            eval("astral.roller", "return astral.state.sides") == "7"
        });
        wait_for("the question", || questions::newest().is_some());
        assert!(support::recorded(&sent).is_empty());
        complete_confirm(questions::newest().expect("the question"), accepted);
    };

    shortcuts_open_the_search();
    start("roll", 0);
    assert!(!running("astral.roller"));
    assert!(astral_core::lua::host::http::started_command("roll").is_some());
    run(false);
    assert!(support::recorded(&sent).is_empty());
    run(true);
    assert_eq!(support::recorded(&prompts), ["/roll sides", "/roll sides"]);

    let requests = support::recorded(&sent);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0]["method"], "POST");
    assert_eq!(requests[0]["path"], "/channels/100000000000000003/messages");
    assert_eq!(
        requests[0]["body"],
        json!({ "content": "rolled 6 in 100000000000000003" }).to_string()
    );
    support::reset_pages();
    stop_host();
}

#[derive(Clone, Default)]
struct NativeUi {
    alert: (String, String),
    toast: (String, String),
    clipboard: String,
    copied_image: (String, String),
    authorized: u64,
    authorization: (String, String),
    picked: u64,
    extensions: Vec<String>,
    cancelled_picks: Vec<u64>,
    cancelled_auth: Vec<u64>,
    opened_sheet: u64,
    closed_sheet: u64,
    sheet: Value,
    updated_sheet: Value,
    confirm: u64,
    confirm_spec: Value,
}

fn text_at(arguments: &Value, index: usize) -> String {
    arguments[index].as_str().unwrap_or_default().to_owned()
}

fn id_at(arguments: &Value, index: usize) -> u64 {
    arguments[index].as_u64().unwrap_or(0)
}

fn native_ui_platform(state: &Arc<Mutex<NativeUi>>) {
    let with = |state: &Arc<Mutex<NativeUi>>, work: fn(&mut NativeUi, &Value) -> Value| {
        let state = state.clone();
        move |arguments: &Value| work(&mut state.lock().expect("ui"), arguments)
    };

    on(
        "showAlert",
        with(state, |ui, arguments| {
            ui.alert = (text_at(arguments, 0), text_at(arguments, 1));
            Value::Null
        }),
    );
    on(
        "showToast",
        with(state, |ui, arguments| {
            let spec = arguments.get(1).cloned().unwrap_or_default();

            let field = |key: &str| {
                spec.get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };

            ui.toast = (field("title"), field("content"));
            Value::Null
        }),
    );
    on(
        "webAuth",
        with(state, |ui, arguments| {
            if ui.authorized == 0 {
                ui.authorized = id_at(arguments, 0);
            }

            ui.authorization = (text_at(arguments, 1), text_at(arguments, 2));
            json!(true)
        }),
    );
    on(
        "cancelWebAuth",
        with(state, |ui, arguments| {
            ui.cancelled_auth.push(id_at(arguments, 0));
            Value::Null
        }),
    );
    on(
        "openSheet",
        with(state, |ui, arguments| {
            ui.opened_sheet = id_at(arguments, 0);
            ui.sheet = arguments[1].clone();
            json!(true)
        }),
    );
    on(
        "updateSheet",
        with(state, |ui, arguments| {
            ui.updated_sheet = arguments[1].clone();
            Value::Null
        }),
    );
    on(
        "closeSheet",
        with(state, |ui, arguments| {
            ui.closed_sheet = id_at(arguments, 0);
            Value::Null
        }),
    );
    on(
        "confirm",
        with(state, |ui, arguments| {
            ui.confirm = id_at(arguments, 0);
            ui.confirm_spec = arguments[1].clone();
            json!(true)
        }),
    );
    on(
        "writeClipboard",
        with(state, |ui, arguments| {
            ui.clipboard = text_at(arguments, 0);
            json!(true)
        }),
    );
    on(
        "writeClipboardImage",
        with(state, |ui, arguments| {
            ui.copied_image = (text_at(arguments, 0), text_at(arguments, 1));
            json!(true)
        }),
    );
    on(
        "pickFile",
        with(state, |ui, arguments| {
            ui.picked = id_at(arguments, 0);
            ui.extensions = arguments[1]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            json!(true)
        }),
    );
    on(
        "cancelFilePick",
        with(state, |ui, arguments| {
            ui.cancelled_picks.push(id_at(arguments, 0));
            Value::Null
        }),
    );
}

#[test]
fn file_picker_and_dialogs() {
    let (_turn, work) = &scenario("file_picker_and_dialogs");
    let root = work.join("native-ui-host");
    plugin(
        &root,
        "native-ui",
        &manifest(
            "astral.native-ui-test",
            &[
                "files.read",
                "ui.dialogs",
                "ui.clipboard",
                "ui.toasts",
                "ui.web_auth",
                "events.lifecycle",
                "storage",
            ],
        ),
        "astral.ui.alert('Ready', 'Choose a file')\nastral.ui.toast('Status', 'Ready')\nastral.ui.copy('exported rules')\nastral.storage.set('image_copied', astral.ui.copy_image('\\137PNG\\r\\n\\26\\npixels'))\nastral.storage.set('text_rejected', not pcall(astral.ui.copy_image, 'not an image'))\nlocal auth = astral.ui.web_auth('https://example.com/auth', 'https://example.com/callback', function(url, cookies, error)\n  astral.storage.set('authorization', {url = url, cookies = cookies, error = error})\nend)\nastral.storage.set('auth_request', auth)\nlocal request = astral.files.pick({'json', '.TOML', 'json'}, function(file, reason)\n  if file then astral.storage.set('file', {name = file.name, data = file.data})\n  else astral.storage.set('failure', reason) end\nend)\nastral.storage.set('request', request)\nlocal subscription = astral.events.on('app.foreground', function(event) astral.storage.set('event', event) end)\nastral.storage.set('subscription', subscription)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.native-ui-restricted", &["storage"]),
        "local alertOK = pcall(function() astral.ui.alert('No', 'permission') end)\nlocal toastOK = pcall(function() astral.ui.toast('No', 'permission') end)\nlocal authOK = pcall(function() astral.ui.web_auth('https://example.com/auth', 'https://example.com/callback', function() end) end)\nlocal pickerOK = pcall(function() astral.files.pick({'json'}, function() end) end)\nlocal copyOK = pcall(function() astral.ui.copy('private') end)\nlocal eventOK = pcall(function() astral.events.on('app.foreground', function() end) end)\nastral.storage.set('permissions', {alert = alertOK, toast = toastOK, auth = authOK, picker = pickerOK, copy = copyOK, event = eventOK})\n",
    );
    let state = Arc::new(Mutex::new(NativeUi::default()));
    native_ui_platform(&state);
    let ui = || state.lock().expect("ui").clone();
    start_host(&root, developer_settings(&root), None);
    assert_eq!(ui().alert, ("Ready".to_owned(), "Choose a file".to_owned()));
    assert_eq!(
        ui().copied_image,
        ("iVBORw0KGgpwaXhlbHM=".to_owned(), "image/png".to_owned())
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(astral.storage.get('image_copied'))"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(astral.storage.get('text_rejected'))"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(astral.ui.confirm({ title = 'Send?', image = 'https://cdn.example/s.png', confirm = 'Send' }, function(ok) astral.storage.set('confirmed', ok) end) > 0)"
        ),
        "true"
    );
    let spec = ui().confirm_spec;
    assert_eq!(
        (
            spec["title"].as_str(),
            spec["confirm"].as_str(),
            spec["cancel"].as_str()
        ),
        (Some("Send?"), Some("Send"), Some("Cancel"))
    );
    assert_eq!(spec["image"], "https://cdn.example/s.png");
    lua_host::complete_confirm(ui().confirm, true);
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "sheet = astral.ui.sheet({ title = 'Raw', items = { { type = 'code', text = '{}' } } }, function(action, value) astral.storage.set('sheet_event', action .. ':' .. value) end); return tostring(sheet.id > 0)"
        ),
        "true"
    );
    assert_eq!(
        (
            ui().sheet["title"].as_str(),
            ui().sheet["items"][0]["type"].as_str()
        ),
        (Some("Raw"), Some("code"))
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok, error = pcall(astral.ui.sheet, { title = 'Web', items = { { type = 'web', url = 'http://example.com' } } }, function() end); return tostring(ok) .. ' ' .. tostring(error):match('https url') "
        ),
        "false https url"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok, error = pcall(astral.ui.sheet, { title = 'Web', items = { { type = 'row', items = { astral.ui.build.web('<b>hi</b>') } } } }, function() end); return tostring(ok) .. ' ' .. tostring(error):match('network permission')"
        ),
        "false network permission"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok, error = pcall(astral.media.edit, 'https://cdn.example/a.png', function() end); return tostring(ok) .. ' ' .. tostring(error):match('media.save')"
        ),
        "false media.save"
    );
    lua_host::sheet_event(ui().opened_sheet, "copy", "data", false);
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('sheet_event')"
        ),
        "copy:data"
    );
    eval(
        "astral.native-ui-test",
        "sheet:update({ title = 'Raw 2' }); sheet:close()",
    );
    assert_eq!(ui().updated_sheet["title"], "Raw 2");
    assert_eq!(ui().closed_sheet, ui().opened_sheet);
    lua_host::sheet_event(ui().opened_sheet, "", "", true);
    eval(
        "astral.native-ui-test",
        "astral.settings.section('Account'):button('authorize', 'Authorize', function() astral.storage.set('pressed', 'yes') end, { subtitle = 'Sign in' })",
    );
    let listed = lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .any(|plugin| {
            plugin["settingsButtons"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|button| button["key"] == "authorize" && button["section"] == "Account")
        });
    assert!(listed);
    eval(
        "astral.native-ui-test",
        "astral.settings.section('Account'):notice('expired', 'Session expired', { tone = 'danger' })",
    );
    let notice = lua_host::plugins_json()
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|plugin| {
            plugin["settingsNotices"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .find(|notice| notice["key"] == "expired");
    assert_eq!(
        notice.as_ref().map(|notice| notice["notice"].clone()),
        Some(json!("danger"))
    );
    assert_eq!(
        notice.map(|notice| notice["section"].clone()),
        Some(json!("Account"))
    );
    assert!(
        eval(
            "astral.native-ui-test",
            "return tostring(pcall(astral.settings.notice, 'bad', 'Bad', { tone = 'loud' }))"
        )
        .starts_with("false")
    );
    ui::press_settings_button("astral.native-ui-test", "authorize");
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('pressed')"
        ),
        "yes"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('sheet_event')"
        ),
        "closed:"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(astral.storage.get('confirmed'))"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(pcall(astral.ui.confirm, { title = 'x', image = 'http://a' }, function() end))"
        ),
        "false"
    );
    assert_eq!(ui().toast, ("Status".to_owned(), "Ready".to_owned()));
    let toast = number(&eval(
        "astral.native-ui-test",
        "local toast = astral.toasts.success('Saved', { buttons = { { content = 'Undo', on_press = function(shown) astral.storage.set('undo', shown.options.title); shown:close() end } }, on_close = function() astral.storage.set('toast_closed', true) end }); return toast.id",
    ));
    assert_eq!(ui().toast, ("Saved".to_owned(), String::new()));
    lua_host::sheet_event(toast, "button", "1", false);
    assert_eq!(
        eval("astral.native-ui-test", "return astral.storage.get('undo')"),
        "Saved"
    );
    lua_host::sheet_event(toast, "", "", true);
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return tostring(astral.storage.get('toast_closed'))"
        ),
        "true"
    );
    assert_eq!(ui().clipboard, "exported rules");
    let authorized = ui().authorized;
    assert!(authorized > 0);
    assert_eq!(
        ui().authorization,
        (
            "https://example.com/auth".to_owned(),
            "https://example.com/callback".to_owned()
        )
    );
    assert_eq!(
        number(&eval(
            "astral.native-ui-test",
            "return astral.storage.get('auth_request')"
        )),
        authorized
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok = pcall(function() astral.ui.web_auth('https://example.com/auth', 'https://example.com/callback', function() end) end); return ok"
        ),
        "false"
    );
    assert!(ui().picked > 0);
    assert_eq!(ui().extensions, vec!["json".to_owned(), "toml".to_owned()]);
    assert_eq!(
        number(&eval(
            "astral.native-ui-test",
            "return astral.storage.get('request')"
        )),
        ui().picked
    );
    lua_host::complete_file_pick(
        ui().picked,
        Some(b"theme.json"),
        Some(br#"{"name":"fixture"}"#),
        None,
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('file').name"
        ),
        "theme.json"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('file').data"
        ),
        r#"{"name":"fixture"}"#
    );
    assert_eq!(
        eval(
            "astral.native-ui-restricted",
            "local p = astral.storage.get('permissions'); return tostring(p.alert) .. ':' .. tostring(p.toast) .. ':' .. tostring(p.auth) .. ':' .. tostring(p.picker) .. ':' .. tostring(p.copy) .. ':' .. tostring(p.event)"
        ),
        "false:false:false:false:false:false"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok = pcall(function() astral.ui.web_auth('https://example.com/auth', 'https://other.example/callback', function() end) end); return ok"
        ),
        "false"
    );
    lua_host::complete_web_auth(
        authorized,
        Some("https://example.com/callback?code=ok".to_owned()),
        Some("session=ok".to_owned()),
        None,
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('authorization').url"
        ),
        "https://example.com/callback?code=ok"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('authorization').cookies"
        ),
        "session=ok"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local request = astral.ui.web_auth('https://discord.com/oauth2/authorize?client_id=1&redirect_uri=https%3A%2F%2Fother.example%2Fcallback%2Fauth', 'https://other.example/callback', function() end); astral.ui.cancel_web_auth(request); return tostring(request > 0)"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "local ok = pcall(function() astral.ui.web_auth('https://discord.com/oauth2/authorize?redirect_uri=https%3A%2F%2Fother.example%2Fcallback', 'https://third.example/callback', function() end) end); return ok"
        ),
        "false"
    );
    let cancelled_auth = number(&eval(
        "astral.native-ui-test",
        "local request = astral.ui.web_auth('https://example.com/auth', 'https://example.com/callback', function() astral.storage.set('cancelled_auth_callback', true) end); astral.ui.cancel_web_auth(request); return request",
    ));
    assert_ne!(cancelled_auth, authorized);
    assert_eq!(ui().cancelled_auth.last(), Some(&cancelled_auth));
    lua_host::complete_web_auth(
        cancelled_auth,
        Some("https://example.com/callback".to_owned()),
        None,
        None,
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('cancelled_auth_callback') == nil"
        ),
        "true"
    );
    let subscription = number(&eval(
        "astral.native-ui-test",
        "return astral.storage.get('subscription')",
    ));
    lua_host::emit_event("app.foreground");
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('event')"
        ),
        "app.foreground"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.events.off(tonumber(astral.storage.get('subscription')))"
        ),
        "true"
    );
    let host_events = eval(
        "astral.native-ui-test",
        "local seen = {}; for _, name in ipairs({'app.memory_warning', 'app.screenshot', 'network.online', 'network.offline', 'screen.change', 'app.inactive', 'appearance.change', 'font_scale.change'}) do astral.events.on(name, function(event) seen[#seen + 1] = event; astral.storage.set('host_events', table.concat(seen, ',')) end) end; return 'ok'",
    );
    assert_eq!(host_events, "ok");

    for name in [
        "app.memory_warning",
        "app.screenshot",
        "network.online",
        "network.offline",
        "screen.change",
        "app.inactive",
        "appearance.change",
        "font_scale.change",
    ] {
        lua_host::emit_event(name);
    }

    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('host_events')"
        ),
        "app.memory_warning,app.screenshot,network.online,network.offline,screen.change,app.inactive,appearance.change,font_scale.change"
    );
    eval("astral.native-ui-test", "astral.storage.remove('event')");
    lua_host::emit_event("app.foreground");
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('event') == nil"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            &format!("return astral.events.off({subscription})")
        ),
        "false"
    );
    let cancelled_pick = number(&eval(
        "astral.native-ui-test",
        "local request = astral.files.pick({'json'}, function(_, reason) astral.storage.set('cancelled_callback', reason) end); astral.storage.set('cancelled_request', request); return request",
    ));
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.files.cancel(tonumber(astral.storage.get('cancelled_request')))"
        ),
        "true"
    );
    assert_eq!(ui().cancelled_picks.last(), Some(&cancelled_pick));
    lua_host::complete_file_pick(cancelled_pick, None, None, Some("cancelled"));
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('cancelled_callback') == nil"
        ),
        "true"
    );
    let oversized = number(&eval(
        "astral.native-ui-test",
        "local request = astral.files.pick({'json'}, function(file, reason) astral.storage.set('oversized_callback', reason) end); astral.storage.set('oversized_request', request); return request",
    ));
    lua_host::complete_file_pick(
        oversized,
        Some(b"large.json"),
        Some(&vec![b'x'; FILE_LIMIT + 1]),
        None,
    );
    assert_eq!(
        eval(
            "astral.native-ui-test",
            "return astral.storage.get('oversized_callback')"
        ),
        "file exceeds 1 MiB"
    );
    let stopped = number(&eval(
        "astral.native-ui-test",
        "local request = astral.files.pick({'json'}, function() end); astral.storage.set('stopped_request', request); return request",
    ));
    stop_host();
    assert_eq!(
        state.lock().expect("ui").cancelled_picks.last(),
        Some(&stopped)
    );
}

fn padded(identifier: &str) -> String {
    format!("{identifier:0>20}")
}

fn discord_store(directory: &Path, account: &str, rows: &[(&str, String, Value)]) {
    let folder = directory.join("store").join(account);
    std::fs::create_dir_all(&folder).expect("store");
    use astral_core::support::sqlite_api as sqlite;
    let path = folder.join("cache.sqlite").to_string_lossy().into_owned();
    let database = sqlite::Database::open(&path, sqlite::OPEN_READWRITE | sqlite::OPEN_CREATE)
        .expect("database");

    for table in ["messages", "members", "channels", "guilds", "users"] {
        assert!(database.execute(&format!(
            "CREATE TABLE {table} (k TEXT PRIMARY KEY, v BLOB)"
        )));
    }

    for (table, key, value) in rows {
        let text = value.to_string();
        let mut statement = database.prepare(
            &format!("INSERT INTO {table} (k, v) VALUES (?, ?)"),
            &[key.as_bytes(), text.as_bytes()],
        );
        assert_eq!(statement.step(), sqlite::DONE);
    }
}

fn process(message: &str) -> Option<Value> {
    events::process_gateway_message(message.as_bytes())
        .map(|text| serde_json::from_str(&text).expect("json"))
}

#[test]
fn gateway_message_events_and_haptics() {
    let (_turn, work) = &scenario("gateway_message_events_and_haptics");
    let root = work.join("gateway-events-host");
    plugin(
        &root,
        "mention-haptics",
        &manifest(
            "astral.gateway-events-test",
            &[
                "discord.messages",
                "events.messages",
                "events.messages.filter",
                "ui.haptics",
                "ui.message_actions",
                "storage",
            ],
        ),
        "astral.events.on('message.filter', function(message) return message.content:find('filtered', 1, true) ~= nil end)\nastral.ui.style_text(function(message) if message.kind == astral.TextKind.Message and message.reply_to_me then return 0x805865F2 end end)\nastral.ui.message_action('Inspect', function(message) astral.storage.set('action', message.message_id .. ':' .. message.channel_id) end, { keep_menu = true, place = 'before_delete' })\nastral.ui.menu_action('Everywhere', function(menu) astral.storage.set('menu', menu.kind .. ':' .. menu.message_id) end, { menus = { 'message', 'server' } })\nastral.ui.menu_action('Save photo', function(menu) astral.storage.set('held', menu.media[1]) end, { menus = { 'media' } })\nastral.events.on('message.create', function(message)\n  astral.storage.set('event', message)\n  if not message.from_me and not (message.open and not astral.settings.get('open', false)) and (message.mentioned or message.direct) then astral.ui.haptic('medium') end\nend)\n",
    );
    plugin(
        &root,
        "restricted",
        &manifest("astral.gateway-events-restricted", &["storage"]),
        "local events = pcall(function() astral.events.on('message.create', function() end) end)\nlocal filters = pcall(function() astral.events.on('message.filter', function() end) end)\nlocal haptics = pcall(function() astral.ui.haptic('light') end)\nlocal actions = pcall(function() astral.ui.message_action('Inspect', function() end) end)\nastral.ui.style_text(function(message) astral.storage.set('reply_context', tostring(message.reply_to_me)) end)\nastral.storage.set('permissions', {events = events, filters = filters, haptics = haptics, actions = actions})\n",
    );
    plugin(
        &root,
        "content-reader",
        &manifest(
            "astral.gateway-content-reader",
            &["discord.messages", "discord.messages.content", "storage"],
        ),
        "local message = astral.discord.message('200000000000000007', '200000000000000010')\nastral.storage.set('content', message.content)\n",
    );
    let direct = padded("200000000000000007");
    let reference = json!({"channel_id": "200000000000000007", "message_id": "200000000000000010"});
    discord_store(
        &root.join("discord"),
        "100000000000000001",
        &[
            (
                "messages",
                format!("{direct}:{}", padded("200000000000000010")),
                json!({"content": "cached message text", "nonce": "200000000000000000", "author": {"id": "100000000000000001"}}),
            ),
            (
                "messages",
                format!("{direct}:{}", padded("200000000000000011")),
                json!({"author": {"id": "200000000000000003"}, "message_reference": reference}),
            ),
            (
                "messages",
                format!("{direct}:{}", padded("200000000000000012")),
                json!({"author": {"id": "100000000000000001"}, "message_reference": reference}),
            ),
            (
                "members",
                format!(
                    "{}:{}",
                    padded("200000000000000005"),
                    padded("100000000000000001")
                ),
                json!({"roles": ["300000000000000001"]}),
            ),
        ],
    );
    let strengths = recorder::<String>();
    let record = strengths.clone();
    on("triggerHaptic", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    let patterns = recorder::<String>();
    let played = patterns.clone();
    on("playHaptics", move |arguments| {
        push(&played, text_at(arguments, 0));
        json!(true)
    });
    let announcements = recorder::<String>();
    let announced = announcements.clone();
    on("announce", move |arguments| {
        push(&announced, text_at(arguments, 0));
        json!(true)
    });
    on("screen", |_| {
        json!({
            "width": 466,
            "height": 678,
            "insets": {"top": 16, "left": 0, "bottom": 0, "right": 84},
            "regions": [{"x": 390, "y": 18, "width": 57, "height": 140}],
        })
    });
    start_host(
        &root,
        developer_settings(&root),
        Some(&root.join("discord")),
    );
    let medium = |count: usize| vec!["medium".to_owned(); count];
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.discord.message('200000000000000007', '200000000000000010').content == nil"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.discord.message('200000000000000007', '200000000000000010').nonce"
        ),
        "200000000000000000"
    );
    assert_eq!(
        eval(
            "astral.gateway-content-reader",
            "return astral.storage.get('content')"
        ),
        "cached message text"
    );
    assert_eq!(
        eval(
            "astral.gateway-events-restricted",
            "local p = astral.storage.get('permissions'); return tostring(p.events) .. ':' .. tostring(p.filters) .. ':' .. tostring(p.haptics) .. ':' .. tostring(p.actions)"
        ),
        "false:false:false:false"
    );
    assert_eq!(
        eval(
            "astral.gateway-events-restricted",
            "return tostring(astral.ui.announce('Saved')) .. ':' .. tostring(pcall(astral.ui.announce, ''))"
        ),
        "true:false"
    );
    assert_eq!(recorded(&announcements), vec!["Saved".to_owned()]);
    assert_eq!(
        eval(
            "astral.gateway-events-restricted",
            "local s = astral.ui.screen() return s.width .. ',' .. s.insets.right .. ',' .. #s.regions .. ',' .. s.regions[1].x"
        ),
        "466,84,1,390"
    );
    assert!(
        eval(
            "astral.gateway-events-restricted",
            "return select(2, pcall(astral.events.on, 'screen.change', function() end))"
        )
        .contains("permission 'events.lifecycle'")
    );
    assert!(process(r#"{"op":0,"t":"READY","d":{"user":{"id":"100000000000000001"}}}"#).is_none());
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000001","channel_id":"200000000000000002","author":{"id":"200000000000000003"},"mentions":[{"id":"100000000000000001"}],"content":"private message text"}}"#).is_none());
    assert_eq!(recorded(&strengths), medium(1));
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('event').mentioned"
        ),
        "true"
    );
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('event').content == nil"
        ),
        "true"
    );
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000004","channel_id":"200000000000000002","guild_id":"200000000000000005","author":{"id":"200000000000000003"},"mentions":[],"content":"private message text"}}"#).is_none());
    assert_eq!(recorded(&strengths), medium(1));
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000006","channel_id":"200000000000000007","author":{"id":"200000000000000003"},"mentions":[],"content":"private direct message"}}"#).is_none());
    assert_eq!(recorded(&strengths), medium(2));
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.haptics.pattern({ { time = 120, intensity = 0.4 }, { time = 0, sharpness = 1, duration = 300 } })"
        ),
        "true"
    );
    let events: Value = serde_json::from_str(&recorded(&patterns)[0]).unwrap();
    assert_eq!(
        (
            events[0]["duration"].as_f64(),
            events[0]["sharpness"].as_f64(),
            events[1]["time"].as_f64(),
            events[1]["intensity"].as_f64(),
            events[1]["sharpness"].as_f64(),
        ),
        (Some(300.0), Some(1.0), Some(120.0), Some(0.4), Some(0.5))
    );
    assert!(
        eval(
            "astral.gateway-events-test",
            "return select(2, pcall(astral.haptics.pattern, {}))"
        )
        .contains("between 1 and 64 events")
    );
    assert!(
        eval(
            "astral.gateway-events-test",
            "return select(2, pcall(astral.haptics.pattern, { { time = 9900, duration = 200 } }))"
        )
        .contains("at most 10000 ms")
    );
    let skipped = process(r#"{"op":0,"s":10,"t":"MESSAGE_CREATE","d":{"id":"200000000000000008","channel_id":"200000000000000007","author":{"id":"200000000000000003"},"mentions":[],"content":"filtered text"}}"#).expect("filtered");
    assert_eq!(
        (
            skipped["op"].as_i64(),
            skipped["s"].as_i64(),
            skipped["t"].as_str()
        ),
        (Some(0), Some(10), Some("ASTRAL_FILTERED"))
    );
    let deletion = process(r#"{"op":0,"s":11,"t":"MESSAGE_UPDATE","d":{"id":"200000000000000015","channel_id":"200000000000000002","guild_id":"200000000000000005","author":{"id":"200000000000000003"},"content":"now filtered"}}"#).expect("removed");
    assert_eq!(
        (
            deletion["t"].as_str(),
            deletion["s"].as_i64(),
            deletion["d"]["id"].as_str()
        ),
        (Some("MESSAGE_DELETE"), Some(11), Some("200000000000000015"))
    );
    assert!(
        deletion["d"]["guild_id"] == "200000000000000005" && deletion["d"].get("content").is_none()
    );
    assert!(process(r#"{"op":0,"t":"MESSAGE_UPDATE","d":{"id":"200000000000000016","channel_id":"200000000000000002","author":{"id":"200000000000000003"},"content":"harmless edit"}}"#).is_none());
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('event').message_id"
        ),
        "200000000000000006"
    );
    assert_eq!(recorded(&strengths), medium(2));
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000009","channel_id":"200000000000000007","author":{"id":"100000000000000001"},"mentions":[{"id":"100000000000000001"}],"content":"filtered own message"}}"#).is_none());
    assert_eq!(recorded(&strengths), medium(2));
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000013","channel_id":"200000000000000002","guild_id":"200000000000000005","author":{"id":"200000000000000003"},"mentions":[],"mention_roles":["300000000000000001"],"content":"role ping"}}"#).is_none());
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "local e = astral.storage.get('event'); return tostring(e.role_mentioned) .. ':' .. tostring(e.everyone) .. ':' .. e.guild_id"
        ),
        "true:false:200000000000000005"
    );
    assert!(process(r#"{"op":0,"t":"MESSAGE_CREATE","d":{"id":"200000000000000014","channel_id":"200000000000000002","guild_id":"200000000000000005","author":{"id":"200000000000000003"},"mentions":[],"mention_roles":["300000000000000002"],"mention_everyone":true,"content":"everyone ping"}}"#).is_none());
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "local e = astral.storage.get('event'); return tostring(e.role_mentioned) .. ':' .. tostring(e.everyone)"
        ),
        "false:true"
    );
    let heavy = format!(
        r#"{{"op":0,"s":12,"t":"MESSAGE_CREATE","d":{{"embeds":[{{"description":"{}"}}],"attachments":[],"referenced_message":{{"id":"200000000000000018","author":{{"id":"200000000000000004"}},"content":"quoted"}},"id":"200000000000000017","channel_id":"200000000000000002","guild_id":"200000000000000005","author":{{"id":"200000000000000003"}},"mentions":[],"content":"heavy"}}}}"#,
        "x".repeat(64 << 10)
    );
    assert!(process(&heavy).is_none());
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "local e = astral.storage.get('event'); return e.message_id .. ':' .. e.author_id .. ':' .. e.guild_id .. ':' .. tostring(e.direct)"
        ),
        "200000000000000017:200000000000000003:200000000000000005:false"
    );
    let filtered_heavy = heavy.replace(r#""content":"heavy""#, r#""content":"filtered heavy""#);
    let filtered_heavy = process(&filtered_heavy).expect("filtered");
    assert_eq!(
        (
            filtered_heavy["t"].as_str(),
            filtered_heavy["s"].as_i64(),
            filtered_heavy["d"]["embeds"][0]["description"]
                .as_str()
                .map(str::len)
        ),
        (Some("ASTRAL_FILTERED"), Some(12), Some(64 << 10))
    );
    let mut color = 0u32;
    assert_eq!(
        unsafe {
            astral_core::lua::host::hooks::astral_lua_message_text_color(
                200_000_000_000_000_011,
                200_000_000_000_000_007,
                &raw mut color,
            )
        },
        1
    );
    assert_eq!(color, 0x8058_65F2);
    assert_eq!(
        eval(
            "astral.gateway-events-restricted",
            "return astral.storage.get('reply_context')"
        ),
        "nil"
    );
    assert_eq!(
        unsafe {
            astral_core::lua::host::hooks::astral_lua_message_text_color(
                200_000_000_000_000_012,
                200_000_000_000_000_007,
                &raw mut color,
            )
        },
        0
    );

    let context = AstralDecorationContext {
        prefix: c"message.author:".as_ptr(),
        message_id: 200_000_000_000_000_011,
        user_id: 200_000_000_000_000_003,
        channel_id: 200_000_000_000_000_007,
    };

    let mut tags = [AstralTag::zeroed(); 4];
    assert_eq!(decorated_by_worker(&context, &mut tags), 0);
    let mut entries: [AstralMenuEntry; 4] = unsafe { core::mem::zeroed() };
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        1
    );
    assert_eq!(c_text(&entries[0].label), "Inspect");
    assert_eq!(entries[0].before_delete, 1);
    let action = c_text(&entries[0].action_id);
    assert!(action.starts_with("astral.action.overlay."));
    assert!(!astral_core::app::pressable::press(&action));
    nodes::set_menu_message(200_000_000_000_000_007, 200_000_000_000_000_011);
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        2
    );
    assert_eq!(c_text(&entries[1].label), "Everywhere");
    let everywhere = c_text(&entries[1].action_id);
    assert!(astral_core::app::pressable::press(&action));
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('action')"
        ),
        "200000000000000011:200000000000000007"
    );
    assert!(astral_core::app::pressable::press(&everywhere));
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('menu')"
        ),
        "message:200000000000000011"
    );
    let photo = "https://cdn.discordapp.com/attachments/1/2/cat.png";
    nodes::set_menu_media(vec![photo.to_owned()]);
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        3
    );
    assert_eq!(c_text(&entries[2].label), "Save photo");
    assert!(astral_core::app::pressable::press(&c_text(
        &entries[2].action_id
    )));
    assert_eq!(
        eval(
            "astral.gateway-events-test",
            "return astral.storage.get('held')"
        ),
        photo
    );
    nodes::set_menu_message(200_000_000_000_000_007, 200_000_000_000_000_011);
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        2
    );
    assert_eq!(
        unsafe {
            nodes::astral_lua_popover_menu(
                c"user:200000000000000003".as_ptr(),
                entries.as_mut_ptr(),
                entries.len(),
            )
        },
        0
    );
    let arranged =
        astral_core::lua::host::arrange::items(astral_core::lua::host::arrange::MESSAGE_MENU);
    let mut hidden = arranged.clone();
    hidden[0]["place"] = json!("hidden");
    astral_core::lua::host::arrange::set(astral_core::lua::host::arrange::MESSAGE_MENU, &hidden)
        .expect("hide");
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        1
    );
    assert_eq!(
        astral_core::lua::host::arrange::items(astral_core::lua::host::arrange::MESSAGE_MENU)[0]["place"],
        "hidden"
    );
    astral_core::lua::host::arrange::set(astral_core::lua::host::arrange::MESSAGE_MENU, &arranged)
        .expect("show");
    assert_eq!(
        unsafe { nodes::astral_lua_message_menu(entries.as_mut_ptr(), entries.len()) },
        2
    );
    let mut reordered = arranged.clone();
    reordered.swap(0, 1);
    astral_core::lua::host::arrange::set(astral_core::lua::host::arrange::MESSAGE_MENU, &reordered)
        .expect("reorder");

    let ids = |items: &[serde_json::Value]| -> Vec<serde_json::Value> {
        items.iter().map(|item| item["id"].clone()).collect()
    };

    assert_eq!(
        ids(&astral_core::lua::host::arrange::items(
            astral_core::lua::host::arrange::MESSAGE_MENU
        )),
        ids(&reordered)
    );
    stop_host();
}

fn the_phones_events_reach_taps() {
    assert_eq!(
        eval(
            "astral.api-supported",
            "heat = 'none' heat_tap = astral.events.tap('@thermalState', fn(event) heat = event.module .. ' ' .. tostring(event.arguments.level) end) return tostring(pcall(astral.events.tap, '@token', fn() end))",
        ),
        "false"
    );
    let mut event = vec![3, 0, 0, 0];
    event.extend_from_slice(&300u16.to_le_bytes());
    event.extend_from_slice(&[0; 6]);
    event.extend_from_slice(&12u32.to_le_bytes());
    event.extend_from_slice(&[8, 1, 0, 0, 0]);
    event.extend_from_slice(&302u16.to_le_bytes());
    event.push(3);
    event.extend_from_slice(&2i32.to_le_bytes());
    astral_core::app::guest_event::observe(&event);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);

    while eval("astral.api-supported", "return heat") == "none" {
        assert!(std::time::Instant::now() < deadline, "no event came");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    assert_eq!(
        eval(
            "astral.api-supported",
            "return heat .. tostring(astral.events.untap(heat_tap))"
        ),
        "@thermalState 2true"
    );
}

fn request(
    method: &str,
    url: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> HttpRequest {
    HttpRequest {
        method: method.to_owned(),
        url: url.to_owned(),
        path: path.to_owned(),
        headers: headers
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect(),
        body: body.as_bytes().to_vec(),
        ..HttpRequest::default()
    }
}

#[test]
fn gateway_and_http_intercepts() {
    let (_turn, work) = &scenario("gateway_and_http_intercepts");
    let root = work.join("intercept-host");
    plugin(
        &root,
        "intercept",
        &manifest(
            "astral.intercept",
            &[
                "events.gateway",
                "messages.local",
                "net.discord",
                "ui.navigate",
            ],
        ),
        "seen = {}\nastral.events.on('gateway', function(event)\n  seen[#seen + 1] = event.type\n  if event.type == 'MESSAGE_DELETE' then return false end\n  if event.type == 'TYPING_START' then lastUser = event.data.user_id keys = 0 for _ in pairs(event.data) do keys = keys + 1 end event.data.gone = nil event.data.tagged = true return event.data end\nend, {'MESSAGE_DELETE', 'TYPING_START'})\nastral.net.intercept({method = 'GET', path = '^/api/v%d+/gifs/search', request = function(request)\n  auth = request.headers.authorization\n  return {url = request.url .. '&provider=tenor', headers = {['x-astral'] = '1'}}\nend, response = function(request, response)\n  local body = astral.json.decode(response.body)\n  body[#body + 1] = {id = 'extra'}\n  return {body = astral.json.encode(body)}\nend})\nastral.net.intercept({method = 'POST', path = '/stickers$', request = function(request)\n  held = request.id\n  return astral.net.HOLD\nend})\nastral.net.intercept({method = 'POST', path = '/interactions$', request = function()\n  return {status = 204}\nend})\ndispatched = astral.gateway.dispatch('MESSAGE_CREATE', {id = '1', mentions = astral.json.array()})\nlocalID = astral.messages.send_local('100000000000000002', {content = 'hi', embeds = {{title = 'x'}}})\nroundtrip = astral.json.encode(astral.json.decode('{\"a\":[],\"b\":{}}'))\ntomlTrip = astral.toml.encode(astral.toml.decode('name = \"x\"\\n[nested]\\ncount = 2\\n'))\ntomlBad = astral.toml.decode('= broken')\n",
    );
    let dispatched = recorder::<String>();
    let record = dispatched.clone();
    on("dispatchGateway", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    let opened = recorder::<String>();
    let open = opened.clone();
    on("openURL", move |arguments| {
        push(&open, text_at(arguments, 0));
        json!(true)
    });
    let batches = recorder::<String>();
    let batch = batches.clone();
    on("dispatchGatewayMany", move |arguments| {
        push(&batch, text_at(arguments, 0));
        json!(true)
    });
    assert!(!astral_core::app::network::wants_uncompressed_gateway());
    start_host(&root, developer_settings(&root), None);
    assert!(events::needs_gateway_events());
    assert!(astral_core::app::network::wants_uncompressed_gateway());
    assert_eq!(
        eval(
            "astral.intercept",
            "return tostring(astral.ui.open_settings()) .. ' ' .. tostring(astral.ui.open_settings('connections')) .. ' ' .. tostring(pcall(astral.ui.open_settings, '../x'))",
        ),
        "true true false"
    );
    assert_eq!(
        recorded(&opened),
        ["discord://-/settings", "discord://-/settings/connections"]
    );
    assert_eq!(eval("astral.intercept", "return dispatched"), "true");
    let messages = recorded(&dispatched);
    let first: Value = serde_json::from_str(&messages[0]).expect("dispatched");
    assert!(first["t"] == "MESSAGE_CREATE" && first["d"]["mentions"].is_array());
    assert_eq!(
        eval(
            "astral.intercept",
            "local many = astral.gateway.dispatch_many({{type = 'MESSAGE_ACK', data = {channel_id = '1', message_id = '2'}}, {type = 'MESSAGE_ACK', data = {channel_id = '3', message_id = 'line\\nbreak'}}}) local empty = astral.gateway.dispatch_many({}) local bad = pcall(astral.gateway.dispatch_many, {{type = 'lower', data = {}}}) return tostring(many) .. ' ' .. tostring(empty) .. ' ' .. tostring(bad)"
        ),
        "true true false"
    );
    let batch = recorded(&batches);
    assert_eq!(batch.len(), 1);

    let reason = |call: &str| {
        eval(
            "astral.intercept",
            &format!(
                "local sent, issue = astral.gateway.{call} return tostring(sent) .. ' ' .. (issue and table.concat({{issue.reason, issue.field or '-', tostring(issue.index)}}, ' ') or 'fine')"
            ),
        )
    };

    assert_eq!(
        reason("dispatch('MESSAGE_DELETE', {id = '1', channel_id = '2'})"),
        "true fine"
    );
    assert_eq!(
        reason("dispatch('MESSAGE_DELETE', {id = '1'})"),
        "true missing_field channel_id nil"
    );
    assert_eq!(
        reason("dispatch('MESSAGE_DELETE', {id = 1, channel_id = '2'})"),
        "true invalid_field id nil"
    );
    assert_eq!(
        reason(
            "dispatch_many({{type = 'CHANNEL_DELETE', data = {id = '1'}}, {type = 'TYPING_START', data = {channel_id = '1'}}})"
        ),
        "true missing_field user_id 2"
    );
    on("dispatchGateway", |_| json!(false));
    assert_eq!(
        reason("dispatch('MESSAGE_DELETE', {id = '1', channel_id = '2'})"),
        "false undelivered - nil"
    );
    astral_core::lua::host::gateway_events::set_known(|name| Some(name != "NO_SUCH_EVENT"));
    assert_eq!(
        reason("dispatch('NO_SUCH_EVENT', {})"),
        "false unknown_event - nil"
    );
    let record = dispatched.clone();
    on("dispatchGateway", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    let frames: Vec<Value> = batch[0]
        .lines()
        .map(|line| serde_json::from_str(line).expect("frame"))
        .collect();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[1]["d"]["message_id"], "line\nbreak");
    let roundtrip: Value =
        serde_json::from_str(&eval("astral.intercept", "return roundtrip")).expect("roundtrip");
    assert_eq!(roundtrip, json!({"a": [], "b": {}}));
    assert_eq!(
        eval("astral.intercept", "return tomlTrip"),
        "name = \"x\"\n\n[nested]\ncount = 2\n"
    );
    assert_eq!(eval("astral.intercept", "return tostring(tomlBad)"), "nil");
    assert_eq!(
        eval(
            "astral.intercept",
            "local node = {v = 1} for _ = 1, 14 do node = {children = {node}} end return #astral.json.encode(node)"
        ),
        "217"
    );
    let local: Value = serde_json::from_str(messages.last().expect("local")).expect("local");
    assert!(
        local["d"]["content"] == "hi"
            && local["d"]["flags"] == 64
            && local["d"]["mentions"].is_array()
    );
    assert_eq!(local["d"]["embeds"][0]["title"], "x");
    assert_eq!(local["d"]["timestamp"].as_str().map(str::len), Some(32));
    assert_eq!(
        eval("astral.intercept", "return localID"),
        local["d"]["id"].as_str().unwrap_or_default()
    );
    assert_eq!(
        eval(
            "astral.intercept",
            "return tostring(astral.messages.edit_local('100000000000000002', localID, 'edited')) .. tostring(astral.messages.delete_local('100000000000000002', localID)) .. tostring(pcall(astral.messages.edit_local, 'x', localID, 'y'))"
        ),
        "truetruefalse"
    );
    let changed = recorded(&dispatched);
    let edited: Value = serde_json::from_str(&changed[changed.len() - 2]).expect("edited");
    let deleted: Value = serde_json::from_str(&changed[changed.len() - 1]).expect("deleted");
    assert!(
        edited["t"] == "MESSAGE_UPDATE"
            && edited["d"]["content"] == "edited"
            && edited["d"]["id"] == local["d"]["id"]
    );
    assert!(deleted["t"] == "MESSAGE_DELETE" && deleted["d"]["channel_id"] == "100000000000000002");
    assert_eq!(
        process(r#"{"op":0,"t":"MESSAGE_DELETE","d":{"id":"5"}}"#).expect("dropped")["t"],
        "ASTRAL_FILTERED"
    );
    assert_eq!(
        process(r#"{"op":0,"t":"TYPING_START","s":4,"d":{"user_id":"7"}}"#).expect("tagged")["d"]["tagged"],
        true
    );
    assert!(process(r#"{"op":0,"t":"PRESENCE_UPDATE","d":{}}"#).is_none());
    assert!(process(r#"{"op":11,"t":null,"d":null}"#).is_none());
    assert_eq!(
        process(r#"{"op":0,"d":{"user_id":"7","t":"PRESENCE_UPDATE"},"t":"TYPING_START"}"#)
            .expect("tagged")["d"]["tagged"],
        true
    );
    let filler = "x".repeat(70 * 1024);
    let large =
        json!({"op": 0, "t": "TYPING_START", "d": {"user_id": "8", "filler": filler, "gone": 1}});
    let rewritten = process(&large.to_string()).expect("large tagged");
    assert_eq!(
        rewritten["d"],
        json!({"user_id": "8", "filler": filler, "tagged": true})
    );
    assert_eq!(
        eval("astral.intercept", "return lastUser .. ':' .. keys"),
        "8:3"
    );
    assert_eq!(eval("astral.intercept", "return #seen"), "4");
    assert!(http::wants_http(
        "GET",
        "discord.com",
        "/api/v9/gifs/search"
    ));
    assert!(!http::wants_http(
        "GET",
        "example.com",
        "/api/v9/gifs/search"
    ));
    assert!(http::wants_http("GET", "discord.com", "/api/v9/users/@me"));
    assert!(!http::wants_http(
        "GET",
        "discord.com",
        "/api/v9/users/@me/settings"
    ));
    let mut search = request(
        "GET",
        "https://discord.com/api/v9/gifs/search?q=cat",
        "/api/v9/gifs/search",
        &[("authorization", "secret"), ("accept", "application/json")],
        "",
    );
    let decision = http::intercept_request(&mut search);
    assert!(decision.changed && decision.response.is_none());
    assert_eq!(
        search.url,
        "https://discord.com/api/v9/gifs/search?q=cat&provider=tenor"
    );
    assert_eq!(eval("astral.intercept", "return tostring(auth)"), "nil");
    assert!(
        search
            .headers
            .iter()
            .any(|(name, value)| name == "authorization" && value == "secret")
    );
    assert!(search.headers.iter().any(|(name, _)| name == "x-astral"));

    let mut results = HttpResponse {
        status: 200,
        headers: vec![("content-type".to_owned(), "application/json".to_owned())],
        body: br#"[{"id":"a"}]"#.to_vec(),
    };

    assert!(http::intercept_response(&search, &mut results));
    assert_eq!(
        serde_json::from_slice::<Value>(&results.body)
            .expect("body")
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    let mut interaction = request(
        "POST",
        "https://discord.com/api/v9/interactions",
        "/api/v9/interactions",
        &[],
        "{}",
    );
    assert_eq!(
        http::intercept_request(&mut interaction)
            .response
            .map(|response| response.status),
        Some(204)
    );
    let mut sticker = request(
        "POST",
        "https://discord.com/api/v9/channels/1/stickers",
        "/api/v9/channels/1/stickers",
        &[],
        "{}",
    );
    let releaser = std::thread::spawn(|| {
        for _ in 0..HOLD_ATTEMPTS {
            std::thread::sleep(HOLD_POLL);

            if eval("astral.intercept", "return tostring(held)") != "nil" {
                break;
            }
        }

        eval(
            "astral.intercept",
            "astral.net.release(held, {body = 'released'})",
        );
    });
    let held = http::intercept_request(&mut sticker);
    releaser.join().expect("releaser");
    assert!(held.changed && sticker.body == b"released");
    eval("astral.intercept", "held = nil");
    let stopper = std::thread::spawn(|| {
        for _ in 0..HOLD_ATTEMPTS {
            std::thread::sleep(HOLD_POLL);

            if eval("astral.intercept", "return tostring(held)") != "nil" {
                lua_host::stop();
                return;
            }
        }

        panic!("held request did not start");
    });
    let cancelled = http::intercept_request(&mut sticker);
    stopper.join().expect("stopper");
    assert!(!cancelled.changed && cancelled.response.is_none());
    stop_host();
    assert!(!events::needs_gateway_events());
    assert!(!astral_core::app::network::wants_uncompressed_gateway());
}

fn held_answer_after_another_plugin_stops(work: &Path, stop: &str) {
    let root = work.join(format!("held-answer-{stop}"));
    plugin(
        &root,
        "a-other",
        &manifest("astral.held-other", &["net.discord"]),
        "astral.net.intercept({ path = '/messages$', request = fn(request) return { body = request.body .. 'a' } end })\n",
    );
    plugin(
        &root,
        "b-undo",
        &manifest("astral.held-undo", &["net.discord"]),
        "astral.net.intercept({ path = '/messages$', request = fn(request) held = request.id return astral.net.HOLD end })\n",
    );
    plugin(
        &root,
        "c-later",
        &manifest("astral.held-later", &["net.discord"]),
        "astral.net.intercept({ path = '/messages$', request = fn(request) return { body = request.body .. 'c' } end })\n",
    );
    start_host(&root, developer_settings(&root), None);

    let hold = |answer: &'static str| {
        let stopped = stop.to_owned();
        let answerer = std::thread::spawn(move || {
            for _ in 0..HOLD_ATTEMPTS {
                std::thread::sleep(HOLD_POLL);

                if eval("astral.held-undo", "return tostring(held)") != "nil" {
                    lua_host::set_enabled(&stopped, false);
                    eval("astral.held-undo", answer);
                    return;
                }
            }

            panic!("held request did not start");
        });
        let mut message = request(
            "POST",
            "https://discord.com/api/v9/channels/1/messages",
            "/api/v9/channels/1/messages",
            &[],
            "0",
        );
        let decision = http::intercept_request(&mut message);
        answerer.join().expect("answerer");
        eval("astral.held-undo", "held = nil");
        lua_host::set_enabled(stop, true);
        (
            decision.response.map(|response| response.status),
            String::from_utf8(message.body).expect("a text body"),
        )
    };

    let undone = hold("astral.net.respond(held, { status = 200, body = '{}' })");
    let released = hold("astral.net.release(held, { body = 'released' })");
    stop_host();
    assert_eq!(undone.0, Some(200));

    let expected = if stop == "astral.held-later" {
        "released"
    } else {
        "releasedc"
    };

    assert_eq!(released, (None, expected.to_owned()));
}

#[test]
fn an_unanswered_hold_asks_its_addon_first() {
    let (_turn, work) = &scenario("an_unanswered_hold_asks_its_addon_first");
    let root = work.join("expired-hold");
    plugin(
        &root,
        "a-queue",
        &manifest("astral.expired-hold", &["net.discord"]),
        "waited = 0
astral.net.intercept({
  path = '/messages$',
  request = fn(request) return astral.net.HOLD end,
  expired = fn(request, reason)
    assert(reason == 'timeout')
    waited += 1
    if request.body == 'drop' then return { status = 429 } end
    if request.body == 'change' then return { body = 'changed' } end
    if request.body == 'twice' and waited == 1 then return astral.net.HOLD end
  end,
})
",
    );
    start_host(&root, developer_settings(&root), None);
    http::set_hold_limit(HOLD_POLL);

    let hold = |body: &str| {
        eval("astral.expired-hold", "waited = 0");
        let mut message = request(
            "POST",
            "https://discord.com/api/v9/channels/1/messages",
            "/api/v9/channels/1/messages",
            &[],
            body,
        );
        let status = http::intercept_request(&mut message)
            .response
            .map(|response| response.status);

        (
            status,
            String::from_utf8(message.body).expect("a text body"),
            eval("astral.expired-hold", "return tostring(waited)"),
        )
    };

    let outcomes = ["send", "drop", "change", "twice"].map(hold);
    http::set_hold_limit(std::time::Duration::from_secs(600));
    stop_host();

    let expected = [
        (None, "send", "1"),
        (Some(429), "drop", "1"),
        (None, "changed", "1"),
        (None, "twice", "2"),
    ]
    .map(|(status, body, waited)| (status, body.to_owned(), waited.to_owned()));
    assert_eq!(outcomes, expected);
}

fn take<T>(record: &Arc<Mutex<Vec<T>>>) -> Vec<T> {
    core::mem::take(
        &mut *record
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

const LAYERED_MESSAGE: &str = "200000000000000013";
const LAYERED_CHANNEL: &str = "100000000000000002";

#[test]
fn message_layers_keep_the_original() {
    let (_turn, work) = &scenario("message_layers_keep_the_original");
    let root = work.join("message-layers-host");
    let permissions = ["net.discord", "events.gateway", "messages.local"];

    let layer = |mark: &str| {
        format!(
            "mark, plain = '{mark}', false
            layer = astral.messages.layer(fn(message, context)
                if plain then return nil end
                message.content ..= mark
                message.embeds = {{ {{ title = context.channel_id .. message.content }} }}
                return message
            end)"
        )
    };

    let names = ["astral.layer-first", "astral.layer-second"];
    plugin(
        &root,
        "a-layer",
        &manifest(names[0], &permissions),
        &layer("1"),
    );
    plugin(
        &root,
        "b-layer",
        &manifest(names[1], &permissions),
        &layer("2"),
    );
    let redrawn = recorder::<Value>();
    let record = redrawn.clone();
    on("dispatchGatewayMany", move |arguments| {
        for frame in text_at(arguments, 0).lines() {
            let passed = events::process_gateway_message(frame.as_bytes()).expect("a redraw");
            push(
                &record,
                serde_json::from_str::<Value>(&passed).expect("json")["d"].clone(),
            );
        }

        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    let receive = |kind: &str, data: &Value| {
        let frame = json!({ "op": 0, "s": 1, "t": kind, "d": data }).to_string();
        events::process_gateway_message(frame.as_bytes()).map_or_else(
            || data.clone(),
            |changed| serde_json::from_str::<Value>(&changed).expect("json")["d"].clone(),
        )
    };

    let message = |content: &str| {
        json!({
            "id": LAYERED_MESSAGE, "channel_id": LAYERED_CHANNEL, "content": content, "embeds": [],
            "author": { "id": "300000000000000001" }, "nonce": null,
        })
    };

    let embeds = |content: &str| json!([{ "title": format!("{LAYERED_CHANNEL}{content}") }]);

    let update = |content: &str, embeds: Value| {
        json!({
            "id": LAYERED_MESSAGE, "channel_id": LAYERED_CHANNEL, "content": content,
            "embeds": embeds,
        })
    };

    let shown = receive("MESSAGE_CREATE", &message("a"));
    assert_eq!(
        (&shown["content"], &shown["embeds"]),
        (&json!("a12"), &embeds("a12"))
    );
    assert_eq!(shown["nonce"], Value::Null);

    let edit = json!({ "id": LAYERED_MESSAGE, "channel_id": LAYERED_CHANNEL, "content": "b" });
    assert_eq!(
        receive("MESSAGE_UPDATE", &edit),
        update("b12", embeds("b12"))
    );

    eval(
        names[0],
        &format!("mark = '3' layer:redraw('{LAYERED_MESSAGE}')"),
    );
    assert_eq!(take(&redrawn), [update("b32", embeds("b32"))]);
    eval(
        names[0],
        &format!("layer:redraw({{ '{LAYERED_MESSAGE}' }})"),
    );
    assert!(take(&redrawn).is_empty(), "nothing changed");

    eval(names[0], "plain = true layer:redraw()");
    assert_eq!(take(&redrawn), [update("b2", embeds("b2"))]);
    eval(names[0], "plain = false layer:redraw()");
    take(&redrawn);

    lua_host::set_enabled(names[1], false);
    assert_eq!(take(&redrawn), [update("b3", embeds("b3"))]);

    let path = format!("/api/v9/channels/{LAYERED_CHANNEL}/messages");
    let history = request("GET", &format!("https://discord.com{path}"), &path, &[], "");

    let mut response = http::HttpResponse {
        status: 200,
        body: json!([message("c")]).to_string().into_bytes(),
        ..Default::default()
    };

    assert!(http::wants_http("GET", "discord.com", &path));
    assert!(http::intercept_response(&history, &mut response));
    let loaded: Value = serde_json::from_slice(&response.body).expect("messages");
    assert_eq!(loaded[0]["content"], "c3");

    eval(names[0], "layer:remove()");
    assert_eq!(take(&redrawn), [update("c", json!([]))]);
    assert_eq!(receive("MESSAGE_CREATE", &message("d")), message("d"));
    stop_host();
}

const REDRAW_WAIT: std::time::Duration = std::time::Duration::from_millis(300);
const STORED_IDS: [&str; 2] = ["200000000000000021", "200000000000000022"];

#[test]
fn message_layers_start_from_the_open_chat() {
    let (_turn, work) = &scenario("message_layers_start_from_the_open_chat");
    let root = work.join("message-layers-open-host");
    let name = "astral.layer-open";
    plugin(
        &root,
        "layer",
        &manifest(name, &["net.discord", "events.gateway", "messages.local"]),
        "astral.messages.layer(fn(message) message.content ..= '!' return message end)",
    );

    let stored = |channel: &str, id: &str, content: &str| {
        (
            "messages",
            format!("{}:{}", padded(channel), padded(id)),
            json!({
                "id": id, "channel_id": channel, "content": content,
                "author": { "id": "300000000000000001" },
            }),
        )
    };

    discord_store(
        &root.join("discord"),
        "100000000000000001",
        &[
            stored(LAYERED_CHANNEL, STORED_IDS[0], "a"),
            stored(LAYERED_CHANNEL, STORED_IDS[1], "b"),
            stored("100000000000000009", "200000000000000023", "elsewhere"),
        ],
    );
    let redrawn = recorder::<Value>();

    let listen = |is_delivered: bool| {
        let record = redrawn.clone();
        on("dispatchGatewayMany", move |arguments| {
            for frame in text_at(arguments, 0).lines() {
                let data = serde_json::from_str::<Value>(frame).expect("json")["d"].clone();
                push(&record, json!([data["id"], data["content"]]));
            }

            json!(is_delivered)
        });
    };

    let shown = || {
        let mut shown = take(&redrawn);
        shown.sort_by_key(|message| message[0].to_string());
        shown
    };

    let drawn = [json!([STORED_IDS[0], "a!"]), json!([STORED_IDS[1], "b!"])];
    let original = [json!([STORED_IDS[0], "a"]), json!([STORED_IDS[1], "b"])];
    let channel = LAYERED_CHANNEL.parse().expect("a channel");
    listen(true);
    start_host(
        &root,
        developer_settings(&root),
        Some(&root.join("discord")),
    );
    lua_host::set_enabled(name, false);
    astral_core::wire::ids::wire_set_current_channel(channel);

    let redraw = || {
        std::thread::sleep(REDRAW_WAIT);
    };

    lua_host::set_enabled(name, true);
    redraw();
    assert_eq!(shown(), drawn);
    lua_host::set_enabled(name, false);
    assert_eq!(shown(), original);
    lua_host::set_enabled(name, true);
    redraw();
    assert_eq!(shown(), drawn);

    listen(false);
    stop_host();
    take(&redrawn);
    listen(true);
    start_host(
        &root,
        developer_settings(&root),
        Some(&root.join("discord")),
    );
    redraw();
    assert!(
        take(&redrawn).is_empty(),
        "Discord's copy already has the layer"
    );
    astral_core::wire::ids::wire_set_current_channel(0);
    stop_host();
}

const EVERY_SEND: &str = "astral.messages.hook({
  send = fn(message, context)
    if context.preview then return { content = message.content .. '~' } end
    if message.content == 'drop' then return false end
    message.content ..= $' {context.operation} {tostring(context.message_id)}'
    return message
  end,
  receive = fn(message, context)
    if message.content == 'hide' then return false end
    message.content ..= $' {context.place}'
    return message
  end,
})
";

fn newest(identifier: &str, permissions: &[&str]) -> String {
    format!(
        "min_api_version = '{}'\n{}",
        astral_core::lua::API_VERSION,
        manifest(identifier, permissions)
    )
}

#[test]
fn send_hooks_see_edits_and_posts() {
    let (_turn, work) = &scenario("send_hooks_see_edits_and_posts");
    let root = work.join("every-send-host");
    let name = "astral.every-send";
    let permissions = [
        "net.discord",
        "events.gateway",
        "messages.local",
        "discord.messages.send",
    ];
    plugin(&root, "a-every", &newest(name, &permissions), EVERY_SEND);
    plugin(
        &root,
        "b-text",
        &manifest("astral.every-text", &permissions),
        "astral.messages.transform(fn(text, context)
            if text == 'loop' then looped = not pcall(astral.messages.preview, text) end
            return $'{text} {context.operation}'
        end)",
    );
    start_host(&root, developer_settings(&root), None);

    let send = |method: &str, route: &str, body: &Value| {
        let path = format!("/api/v9/channels/100000000000000002{route}");
        let mut message = request(
            method,
            &format!("https://discord.com{path}"),
            &path,
            &[],
            &body.to_string(),
        );
        let answer = http::intercept_request(&mut message).response;
        let sent: Value = serde_json::from_slice(&message.body).expect("a body");
        (answer.map(|answer| answer.status), sent)
    };

    let edit = "/messages/200000000000000003";
    assert_eq!(
        send("PATCH", edit, &json!({ "content": "a" })).1["content"],
        "a edit 200000000000000003"
    );
    assert_eq!(
        send("PATCH", edit, &json!({ "flags": 4 })),
        (None, json!({ "flags": 4 }))
    );
    assert_eq!(
        send("PATCH", edit, &json!({ "content": "drop" })).0,
        Some(400)
    );
    assert_eq!(
        send(
            "POST",
            "/threads",
            &json!({ "name": "post", "message": { "content": "a" } })
        )
        .1,
        json!({ "name": "post", "message": { "content": "a thread nil" } })
    );
    assert_eq!(
        send("POST", "/threads", &json!({ "name": "thread" })).1,
        json!({ "name": "thread" })
    );

    let preview = |text: &str| {
        eval(
            name,
            &format!("return tostring(astral.messages.preview('{text}', '100000000000000002'))"),
        )
    };

    assert_eq!(preview("a"), "a preview~");
    assert_eq!(preview("loop"), "loop preview~");
    assert_eq!(eval("astral.every-text", "return tostring(looped)"), "true");

    let shown = |path: &str, body: Value| {
        let asked = request("GET", &format!("https://discord.com{path}"), path, &[], "");

        let mut answer = HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: body.to_string().into_bytes(),
        };

        assert!(http::wants_http("GET", "discord.com", path));
        http::intercept_response(&asked, &mut answer);
        serde_json::from_slice::<Value>(&answer.body).expect("messages")
    };

    let message = |content: &str| {
        json!({
            "id": "1", "channel_id": "2", "content": content, "author": { "id": "3" },
            "attachments": [],
        })
    };

    assert_eq!(
        shown(
            "/api/v9/guilds/1/messages/search",
            json!({ "messages": [[message("hide")], [message("a")]], "threads": [], "total_results": 2 })
        ),
        json!({ "messages": [[message("a search")]], "threads": [], "total_results": 2 })
    );
    assert_eq!(
        shown(
            "/api/v9/channels/2/messages/pins",
            json!({ "items": [
                { "pinned_at": "now", "message": message("hide") },
                { "pinned_at": "now", "message": message("a") },
            ], "has_more": false })
        ),
        json!({ "items": [{ "pinned_at": "now", "message": message("a pins") }], "has_more": false })
    );
    stop_host();
}

#[test]
fn others_run_between_addons_that_read_an_answer() {
    let (_turn, work) = &scenario("others_run_between_addons_that_read_an_answer");
    let root = work.join("answer-readers-host");
    let permissions = ["net.discord"];
    let reader = r#"
read = 0
astral.net.intercept({ path = "/users/@me/slow$", response = fn(_, response)
    local text = ("slow"):rep(200)
    for _ = 1, 4 do text:find("^.-.-!") end
    read += 1
    return response
end })
"#;
    plugin(
        &root,
        "a",
        &manifest("astral.reads-first", &permissions),
        reader,
    );
    plugin(
        &root,
        "b",
        &manifest("astral.reads-second", &permissions),
        reader,
    );
    start_host(&root, developer_settings(&root), None);

    let path = "/api/v9/users/@me/slow";
    let asked = request("GET", &format!("https://discord.com{path}"), path, &[], "");
    let read = |identifier: &str| number(&eval(identifier, "return tostring(read)"));
    let seen_between = (1..=40).any(|round| {
        std::thread::scope(|scope| {
            let other = scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(2));
                let _held = lua_host::lock();

                (read("astral.reads-first"), read("astral.reads-second"))
            });

            let mut answer = HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: b"{}".to_vec(),
            };

            http::intercept_response(&asked, &mut answer);

            other.join().expect("the other thread") == (round, round - 1)
        })
    });

    assert!(seen_between, "one addon waits for the other");
    stop_host();
}

const PLACE: &str = "100000000000000002";
const OTHER_PLACE: &str = "100000000000000003";

#[test]
fn scopes_limit_what_is_sent() {
    let (_turn, work) = &scenario("scopes_limit_what_is_sent");
    use astral_core::lua::host::scopes::{self, Mode, Scope};
    let root = work.join("send-scope-host");
    let name = "astral.send-scoped";
    plugin(
        &root,
        "scoped",
        &manifest(name, &["net.discord", "discord.messages.send", "ui.composer"]),
        "astral.messages.transform(|text| -> text .. '!')
        astral.net.intercept({ path = '.', request = |request| -> { body = 'seen' }, response = |_, response| -> { body = 'seen' } })
        astral.ui.composer(|text| -> { { start = 1, length = 1, style = 'bold' } })",
    );
    start_host(&root, developer_settings(&root), None);
    scopes::set(
        name,
        Scope {
            mode: Mode::Only,
            guilds: Vec::new(),
            channels: vec![PLACE.into()],
        },
    );

    let sees = |path: &str| {
        let mut asked = request(
            "POST",
            &format!("https://discord.com{path}"),
            path,
            &[],
            "body",
        );

        let mut answer = HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: b"body".to_vec(),
        };

        http::intercept_request(&mut asked);
        http::intercept_response(&asked, &mut answer);
        assert_eq!(asked.body, answer.body);
        asked.body == b"seen"
    };

    for (place, runs) in [(PLACE, true), (OTHER_PLACE, false)] {
        assert_eq!(
            events::transform_outgoing_message(place, "create", "a").is_some(),
            runs
        );
        assert_eq!(sees(&format!("/api/v9/channels/{place}/messages")), runs);
        astral_core::wire::ids::wire_set_current_channel(place.parse().expect("a channel"));
        assert_eq!(events::composer_styles(b"a") != json!([]), runs);
    }

    assert!(sees("/api/v9/users/@me/settings"));
    assert!(!sees("/api/v9/guilds/100000000000000009/channels"));
    astral_core::wire::ids::wire_set_current_channel(0);
    scopes::set(name, Scope::default());
    stop_host();
}

#[test]
fn a_required_hook_holds_what_it_cannot_read() {
    let (_turn, work) = &scenario("a_required_hook_holds_what_it_cannot_read");
    let root = work.join("oversized-host");
    plugin(
        &root,
        "guard",
        &manifest("astral.guard", &["net.discord"]),
        "astral.net.intercept({ method = 'POST', path = '/messages$', required = true, request = fn() end })",
    );
    let asked = recorder::<Value>();
    let record = asked.clone();
    on("openSheet", move |arguments| {
        push(&record, arguments[1].clone());
        json!(false)
    });
    start_host(&root, developer_settings(&root), None);
    let large = " ".repeat(http::MAXIMUM_HTTP_BODY + 1);

    let send = |path: &str, body: &str| {
        let mut message = request(
            "POST",
            &format!("https://discord.com{path}"),
            path,
            &[],
            body,
        );
        http::intercept_request(&mut message)
            .response
            .map(|answer| answer.status)
    };

    assert_eq!(send("/api/v9/channels/1/messages", "{}"), None);
    assert_eq!(send("/api/v9/channels/1/messages", &large), Some(400));
    assert_eq!(send("/api/v9/channels/1/attachments", &large), None);
    assert_eq!(recorded(&asked).len(), 1);
    stop_host();
}

#[test]
fn a_voice_plugin_turned_on_in_a_call_sees_it() {
    let (_turn, work) = &scenario("a_voice_plugin_turned_on_in_a_call_sees_it");
    let root = work.join("late-voice-host");
    let name = "astral.late-voice";
    plugin(&root, "voice", &manifest(name, &["discord.voice"]), "");
    plugin(
        &root,
        "listener",
        &manifest("astral.listener", &["events.gateway"]),
        "astral.events.on(astral.Event.Gateway, fn() end, { 'TYPING_START' })",
    );
    start_host(&root, developer_settings(&root), None);
    lua_host::set_enabled(name, false);
    process(r#"{"op":0,"t":"READY","d":{"user":{"id":"10"},"guilds":[{"id":"1"}]}}"#);
    process(
        r#"{"op":0,"t":"READY_SUPPLEMENTAL","d":{"guilds":[{"id":"1","voice_states":[{"user_id":"10","channel_id":"5","self_mute":true},{"user_id":"11","channel_id":"5"},{"user_id":"12","channel_id":"6"}]}]}}"#,
    );
    lua_host::set_enabled(name, true);
    assert_eq!(
        eval(
            name,
            "local me = astral.voice.state() return $'{me.guild_id} {me.self_mute} {me.deaf} {#astral.voice.members()}'"
        ),
        "1 true false 2"
    );
    stop_host();
}

fn large_ready(servers: usize) -> String {
    let channels = |server: usize| -> Vec<Value> {
        (0..60)
            .map(|index| json!({ "id": format!("{server}{index:03}"), "type": 0, "nsfw": index == 1, "topic": "x".repeat(300), "permission_overwrites": [] }))
            .collect()
    };

    let guilds: Vec<Value> = (1..=servers)
        .map(|server| json!({ "id": server.to_string(), "properties": { "name": "A server" }, "channels": channels(server), "roles": [{ "id": "7", "name": "y".repeat(25_000) }] }))
        .collect();

    json!({ "op": 0, "s": 4, "t": "READY", "d": { "user": { "id": "10", "premium_type": 2 }, "guilds": guilds, "users": [] } }).to_string()
}

#[test]
fn large_accounts_are_shown_to_addons() {
    let (_turn, work) = &scenario("large_accounts_are_shown_to_addons");
    let root = work.join("large-ready-host");
    let name = "astral.large-ready";
    plugin(
        &root,
        "large",
        &manifest(name, &["events.gateway"]),
        "astral.events.on(astral.Event.Gateway, fn(event)
            local data = event.data
            local nsfw = 0
            for _, guild in ipairs(data.guilds) do
                nsfw += guild.channels[2].nsfw and 1 or 0
            end
            seen = $'{event.seq} {data.user.premium_type} {#data.guilds} {nsfw} {data.guilds[1].roles == nil} {data.shortened}'
            if data.user.premium_type == 2 then
                data.user.premium_type = 0
                return data
            end
        end, { 'READY' })",
    );
    start_host(&root, developer_settings(&root), None);
    let small = large_ready(3);
    assert!(small.len() < 2 << 20);
    process(&small);
    assert_eq!(eval(name, "return seen"), "4 2 3 3 false nil");
    let large = large_ready(100);
    assert!(large.len() > 4 << 20 && large.len() < 8 << 20);
    let changed = process(&large).expect("changed");
    assert_eq!(eval(name, "return seen"), "4 2 100 100 true true");
    assert_eq!(changed["d"]["user"]["premium_type"], 0);
    assert_eq!(changed["d"]["shortened"], Value::Null);
    assert_eq!(changed["d"]["guilds"][99]["roles"][0]["id"], "7");
    let oversized = large_ready(200);
    assert!(oversized.len() > 8 << 20);
    assert_eq!(process(&oversized), None);
    assert_eq!(eval(name, "return seen"), "4 2 200 200 true true");
    stop_host();
}

const MESSAGE_HOOK: &str = "astral.messages.hook({
  send = fn(message, context)
    if message.content == 'drop' then return false end
    if message.content == 'hold' then held = context return astral.net.HOLD end
    if message.content == 'keep' then message.content = 'ignored' return nil end
    message.content ..= '!'
    return message
  end,
  receive = fn(message, context)
    if message.content == 'hide' then return false end
    if message.content != 'edit' then return nil end
    message.content = $'{context.channel_id} {context.history} {context.edited}'
    return message
  end,
})
";

#[test]
fn one_hook_sees_every_message() {
    let (_turn, work) = &scenario("one_hook_sees_every_message");
    let root = work.join("message-hook-host");
    let permissions = ["net.discord", "events.gateway", "messages.local"];
    plugin(
        &root,
        "a-hook",
        &manifest("astral.message-hook", &permissions),
        MESSAGE_HOOK,
    );
    plugin(
        &root,
        "b-hook",
        &manifest("astral.message-hook-later", &permissions),
        "astral.messages.hook({ send = fn(message) message.content ..= '?' return message end })",
    );
    let dispatched = recorder::<String>();
    let record = dispatched.clone();
    on("dispatchGateway", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    let send = |body: &Value| {
        let mut message = request(
            "POST",
            "https://discord.com/api/v9/channels/100000000000000002/messages",
            "/api/v9/channels/100000000000000002/messages",
            &[],
            &body.to_string(),
        );
        let answer = http::intercept_request(&mut message)
            .response
            .map(|answer| {
                serde_json::from_slice::<Value>(&answer.body).expect("an unsent message")
            });
        let sent: Value = serde_json::from_slice(&message.body).expect("a message");
        (answer, sent)
    };

    let unknown = |content: &str| {
        json!({
            "content": content,
            "nonce": "100000000000000009",
            "flags": null,
            "sticker_ids": [],
            "newer": { "empty": {}, "none": null, "list": [{ "id": "1", "none": null }] },
        })
    };

    assert_eq!(send(&unknown("hi")), (None, unknown("hi!?")));
    assert_eq!(send(&unknown("keep")), (None, unknown("keep?")));

    let (dropped, _) = send(&unknown("drop"));
    let dropped = dropped.expect("an answer");
    assert_eq!(dropped["id"], "100000000000000009");
    assert_eq!(dropped["content"], "drop");
    assert_eq!(dropped["embeds"], json!([]));

    let hold = |answer: &'static str| {
        let answerer = std::thread::spawn(move || {
            for _ in 0..HOLD_ATTEMPTS {
                std::thread::sleep(HOLD_POLL);

                if eval("astral.message-hook", "return tostring(held)") != "nil" {
                    eval("astral.message-hook", answer);
                    return;
                }
            }

            panic!("held message did not start");
        });
        let answer = send(&unknown("hold"));
        answerer.join().expect("answerer");
        eval("astral.message-hook", "held = nil");
        answer
    };

    assert_eq!(hold("held:release()"), (None, unknown("hold?")));
    assert_eq!(
        hold("held:release({ content = 'later', nonce = '1' }) held:cancel()").1["content"],
        "later?"
    );
    assert!(hold("held:cancel()").0.is_some());

    let receive = |kind: &str, content: &str| {
        process(
            &json!({ "op": 0, "s": 1, "t": kind, "d": {
                "id": "1", "channel_id": "2", "content": content, "nonce": null, "poll": { "expiry": null },
            } })
            .to_string(),
        )
    };

    assert!(receive("MESSAGE_CREATE", "hello").is_none());
    let edited = receive("MESSAGE_UPDATE", "edit").expect("a changed message");
    assert_eq!(
        edited["d"],
        json!({ "id": "1", "channel_id": "2", "content": "2 false true", "nonce": null, "poll": { "expiry": null } })
    );
    assert_ne!(
        receive("MESSAGE_CREATE", "hide").expect("a hidden message")["t"],
        "MESSAGE_CREATE"
    );

    let history = |messages: &Value| {
        let asked = request(
            "GET",
            "https://discord.com/api/v9/channels/3/messages?limit=50",
            "/api/v9/channels/3/messages",
            &[],
            "",
        );

        let mut answer = HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: messages.to_string().into_bytes(),
        };

        let changed = http::intercept_response(&asked, &mut answer);
        let shown: Value = serde_json::from_slice(&answer.body).expect("messages");
        (changed, shown)
    };

    let listed = |id: &str, content: &str| json!({ "id": id, "content": content, "poll": null });
    assert!(!history(&json!([listed("1", "a")])).0);
    assert_eq!(
        history(&json!([
            listed("1", "hide"),
            listed("2", "edit"),
            listed("3", "a")
        ])),
        (true, json!([listed("2", "3 true false"), listed("3", "a")]))
    );
    assert_eq!(history(&json!([listed("1", "hide")])), (true, json!([])));

    for _ in 0..HOLD_ATTEMPTS {
        if !recorded(&dispatched).is_empty() {
            break;
        }

        std::thread::sleep(HOLD_POLL);
    }

    stop_host();
    assert!(recorded(&dispatched)[0].contains("MESSAGE_DELETE"));
}

fn send_message(content: &str) -> (Option<i64>, String) {
    use astral_core::app::exchange::{Decision, EVERY_STAGE, begin_request};

    let outgoing = request(
        "POST",
        "https://discord.com/api/v9/channels/1/messages",
        "/api/v9/channels/1/messages",
        &[("content-type", "application/json")],
        &json!({ "content": content }).to_string(),
    );
    let sent = String::from_utf8(outgoing.body.clone()).expect("a text body");

    match begin_request(outgoing, EVERY_STAGE) {
        Decision::Block => panic!("the message was blocked"),
        Decision::Respond(response) => (Some(response.status), String::new()),
        Decision::Forward { request, .. } => (
            None,
            request.map_or(sent, |request| {
                String::from_utf8(request.body).expect("a text body")
            }),
        ),
    }
}

fn required_hooks_keep_messages_when_they_fail(work: &Path, broken: &str) {
    let id = "astral.required";
    let root = work.join(format!("required-hooks-{}", broken.len()));
    plugin(
        &root,
        "required",
        &manifest(id, &["net.discord", "discord.messages.send"]),
        broken,
    );
    let sheets = recorder::<(u64, Value)>();
    let record = sheets.clone();
    on("openSheet", move |arguments| {
        push(
            &record,
            (arguments[0].as_u64().unwrap_or(0), arguments[1].clone()),
        );
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);

    let answer = |asked: usize, action: &'static str| {
        let sheets = sheets.clone();
        std::thread::spawn(move || {
            eventually("the question opens", || recorded(&sheets).len() == asked);
            let (sheet, spec) = last(&sheets).expect("a sheet");
            assert!(spec.to_string().contains("secret"), "{spec}");
            lua_host::sheet_event(sheet, action, "", action.is_empty());
        })
    };

    let first = answer(1, "required.keep");
    assert_eq!(send_message("secret").0, Some(400));
    first.join().expect("the first answer");
    let second = answer(2, "");
    assert_eq!(send_message("secret").0, Some(400));
    second.join().expect("the second answer");
    let third = answer(3, "required.send");
    assert!(send_message("secret").1.contains("secret"));
    third.join().expect("the third answer");
    let fourth = answer(4, "required.turn_off");
    assert!(send_message("secret").1.contains("secret"));
    fourth.join().expect("the fourth answer");
    assert!(send_message("secret").1.contains("secret"));
    assert_eq!(recorded(&sheets).len(), 4);
    lua_host::set_enabled(id, true);
    assert_eq!(send_message("fine").0, None);
    assert_eq!(recorded(&sheets).len(), 4);
    stop_host();
}

#[test]
fn broken_text_keeps_the_other_changes() {
    let (_turn, work) = &scenario("broken_text_keeps_the_other_changes");
    let root = work.join("broken-text-host");
    let sends = ["discord.messages.send"];
    plugin(
        &root,
        "a-first",
        &manifest("astral.text-first", &sends),
        "astral.messages.transform(fn(content) return content .. '1' end)\n",
    );
    plugin(
        &root,
        "b-cut",
        &manifest("astral.text-cut", &sends),
        "astral.messages.transform(fn(content) return content .. string.char(0xF0) end)\n",
    );
    plugin(
        &root,
        "c-last",
        &manifest("astral.text-last", &sends),
        "astral.messages.transform(fn(content) return content .. '2' end)\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        events::transform_outgoing_message("1", "create", "hi").as_deref(),
        Some("hi12")
    );
    stop_host();
}

#[test]
fn commands() {
    let (_turn, work) = &scenario("commands");
    let root = work.join("commands-host");
    plugin(
        &root,
        "commands",
        &manifest("astral.commands-test", &["commands"]),
        "astral.commands.register({name = 'echo', description = 'Echo', options = {{name = 'text', type = 'string', required = true}},\n  execute = function(args, context) last = context.channel_id return 'you said ' .. args.text end})\nastral.commands.register({name = 'post', description = 'Post', execute = function()\n  return {send = {content = 'card', files = {{name = 'card.png', data = 'PNGDATA'}, {name = 'clip.mp4', data = 'MP4DATA', content_type = 'video/mp4'}}}} end})\n",
    );
    plugin(
        &root,
        "runner",
        &manifest("astral.runner-test", &["commands"]),
        "astral.commands.register({name = 'self', description = 'Self', execute = function() return 'own' end})\n",
    );
    let dispatched = recorder::<String>();
    let record = dispatched.clone();
    on("dispatchGateway", move |arguments| {
        push(&record, text_at(arguments, 0));
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);
    assert!(http::wants_http(
        "GET",
        "discord.com",
        "/api/v9/channels/1/application-command-index"
    ));
    assert_eq!(
        eval(
            "astral.runner-test",
            "local listed = astral.commands.list() local reply = astral.commands.execute('echo', {text = 'hey'}, {channel_id = '100000000000000003'}) local own = pcall(astral.commands.execute, 'self') local missing = pcall(astral.commands.execute, 'nope') return #listed .. ' ' .. reply .. ' ' .. tostring(own) .. ' ' .. tostring(missing)"
        ),
        "3 you said hey false false"
    );
    assert_eq!(
        eval("astral.commands-test", "return last"),
        "100000000000000003"
    );
    let index = request(
        "GET",
        "https://discord.com/api/v9/channels/1/application-command-index",
        "/api/v9/channels/1/application-command-index",
        &[],
        "",
    );

    let mut indexed = HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: br#"{"applications":[],"application_commands":[],"version":"1"}"#.to_vec(),
    };

    assert!(http::intercept_response(&index, &mut indexed));
    let listed: Value = serde_json::from_slice(&indexed.body).expect("commands");
    assert_eq!(listed["applications"][0]["name"], "astral");
    assert_eq!(listed["applications"][0]["icon"], "astral");
    assert_eq!(
        astral_core::app::network::rewrite_image(
            "GET",
            "cdn.discordapp.com",
            "https://cdn.discordapp.com/app-icons/1000000000000000001/astral.png?size=64",
        ),
        Some("https://astral.llc/icon.png".to_owned())
    );
    assert_eq!(
        astral_core::app::network::rewrite_image(
            "GET",
            "cdn.discordapp.com",
            "https://cdn.discordapp.com/app-icons/1000000000000000001/other.png?size=64",
        ),
        None
    );
    assert_eq!(
        astral_core::app::network::command_icon(
            "https://cdn.discordapp.com/app-icons/1000000000000000001/astral.webp?size=96"
        ),
        Some("https://astral.llc/icon.png".to_owned())
    );
    assert_eq!(
        listed["application_commands"].as_array().map(Vec::len),
        Some(3)
    );
    let echo = json!({"type": 2, "application_id": "1000000000000000001", "channel_id": "100000000000000002", "data": {"name": "echo", "options": [{"name": "text", "type": 3, "value": "hi"}]}});
    let multipart = format!(
        "--x\r\nContent-Disposition: form-data; name=\"payload_json\"\r\n\r\n{echo}\r\n--x--\r\n"
    );
    let mut interaction = request(
        "POST",
        "https://discord.com/api/v9/interactions",
        "/api/v9/interactions",
        &[
            ("content-type", "multipart/form-data; boundary=x"),
            ("authorization", "secret"),
        ],
        &multipart,
    );
    assert_eq!(
        http::intercept_request(&mut interaction)
            .response
            .map(|response| response.status),
        Some(204)
    );
    let local: Value = serde_json::from_str(&last(&dispatched).expect("local")).expect("local");
    assert_eq!(local["d"]["content"], "you said hi");
    let mut post = echo.clone();
    post["data"] = json!({"name": "post"});
    post["nonce"] = json!("200000000000000099");
    let mut sending = request(
        "POST",
        "https://discord.com/api/v9/interactions",
        "/api/v9/interactions",
        &[
            ("content-type", "application/json"),
            ("authorization", "secret"),
        ],
        &post.to_string(),
    );
    let sent = http::intercept_request(&mut sending);
    assert!(sent.changed && sent.response.is_none());
    assert_eq!(
        sending.url,
        "https://discord.com/api/v9/channels/100000000000000002/messages"
    );
    let body = String::from_utf8_lossy(&sending.body);
    assert!(body.contains("PNGDATA") && body.contains(r#""filename":"card.png""#));
    assert!(body.contains("MP4DATA") && body.contains(r#""filename":"clip.mp4""#));
    assert!(
        sending
            .headers
            .iter()
            .any(|(name, value)| name == "authorization" && value == "secret")
    );
    let successes_before_response = recorded(&dispatched)
        .iter()
        .filter_map(|event| serde_json::from_str::<Value>(event).ok())
        .filter(|event| event["t"] == "INTERACTION_SUCCESS")
        .count();
    assert_eq!(successes_before_response, 1);

    let mut sent_response = HttpResponse {
        status: 200,
        headers: Vec::new(),
        body: br#"{"id":"200000000000000099"}"#.to_vec(),
    };

    http::intercept_response(&sending, &mut sent_response);
    let events = recorded(&dispatched)
        .iter()
        .filter_map(|event| serde_json::from_str::<Value>(event).ok())
        .collect::<Vec<_>>();
    let successes = events
        .iter()
        .filter(|event| event["t"] == "INTERACTION_SUCCESS")
        .collect::<Vec<_>>();
    assert_eq!(successes.len(), successes_before_response + 1);
    assert_eq!(
        successes.last().unwrap()["d"]["nonce"],
        "200000000000000099"
    );
    stop_host();
}

#[test]
fn slider_settings_and_navigation() {
    let (_turn, work) = &scenario("slider_settings_and_navigation");
    use astral_core::settings::navigator;
    let root = work.join("slider-host");
    plugin(
        &root,
        "sample",
        "id = 'astral.slider-test'\nname = 'Slider test'\nversion = '1.0'\nmain = 'main.lua'\n",
        "astral.settings.number('dim', 'Dim', { min = 0, max = 90, step = 5, default = 55 })",
    );
    let handle = developer_settings(&root);
    start_host(&root, handle, None);
    assert_eq!(
        eval("astral.slider-test", "return astral.settings.values.dim"),
        "55"
    );
    support::configure_category();
    support::configure_pages(handle, "0.0.1");
    let overview = support::batch::Batch::overview();

    let mut buffer = astral_core::wire::out::AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            overview.0.as_ptr(),
            overview.0.len(),
            &raw mut buffer,
        )
    };

    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    unsafe fn deliver(_: *const u8, _: usize) {}

    unsafe fn with_wire(work: navigator::Work, context: *mut core::ffi::c_void) {
        unsafe { work(context) };
    }

    navigator::configure(Some(deliver), Some(with_wire));
    navigator::tap("settings.row.astral.plugin-settings:astral.slider-test");
    assert!(navigator::open());
    let mut update = astral_core::wire::out::Out::batch();
    update.put_children(5, &[6, 100]);
    let incoming = unsafe { std::slice::from_raw_parts(update.bytes, update.length) };
    assert_eq!(
        unsafe {
            astral_core::wire::rewrite::astral_settings_rewrite(
                incoming.as_ptr(),
                incoming.len(),
                &raw mut buffer,
            )
        },
        1
    );
    update.discard();
    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    assert!(navigator::open());

    navigator::slide_position("astral.slider.18.number.dim", 13.0);
    assert_eq!(
        eval("astral.slider-test", "return astral.settings.values.dim"),
        "65"
    );
    navigator::slide_position("astral.slider.18.number.dim", 100.0);
    assert_eq!(
        eval("astral.slider-test", "return astral.settings.values.dim"),
        "90"
    );
    navigator::slide("astral.slider.18.number.dim", f64::NAN);
    assert_eq!(
        eval("astral.slider-test", "return astral.settings.values.dim"),
        "90"
    );
    let mut replaced = astral_core::wire::out::Out::batch();
    replaced.remove(&[10]);
    let incoming = unsafe { std::slice::from_raw_parts(replaced.bytes, replaced.length) };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            incoming.as_ptr(),
            incoming.len(),
            &raw mut buffer,
        )
    };

    replaced.discard();
    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    assert!(navigator::open());
    let depth = astral_core::wire::pages::astral_page_depth();
    assert!(astral_core::app::pressable::press(
        "astral.row.open-settings"
    ));
    assert_eq!(astral_core::wire::pages::astral_page_depth(), depth + 1);
    assert!(astral_core::app::pressable::press("astral.back"));
    assert_eq!(astral_core::wire::pages::astral_page_depth(), depth);
    assert!(navigator::open());
    assert!(navigator::back() && !navigator::open());
    navigator::tap("settings.row.astral.plugin-settings:astral.slider-test");
    assert_ne!(
        unsafe { astral_core::wire::pages::astral_page_pop(&raw mut buffer) },
        0
    );
    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    assert!(!navigator::open() && !navigator::back());

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            overview.0.as_ptr(),
            overview.0.len(),
            &raw mut buffer,
        )
    };

    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    navigator::tap("settings.row.astral.plugin-settings:astral.slider-test");
    assert!(navigator::open());
    let mut closed = astral_core::wire::out::Out::batch();
    closed.remove(&[10]);
    closed.put_children(5, &[6]);
    let incoming = unsafe { std::slice::from_raw_parts(closed.bytes, closed.length) };

    unsafe {
        astral_core::wire::rewrite::astral_settings_rewrite(
            incoming.as_ptr(),
            incoming.len(),
            &raw mut buffer,
        )
    };

    closed.discard();
    unsafe { astral_core::wire::rewrite::astral_wire_buffer_free(&raw mut buffer) };
    assert!(!navigator::open());
    stop_host();
    support::reset_pages();
}

#[test]
fn text_settings() {
    let (_turn, work) = &scenario("text_settings");
    use astral_core::settings::pages::{action, model};
    let root = work.join("text-settings-host");
    plugin(
        &root,
        "sample",
        "id = 'astral.text-setting-test'\nname = 'Text setting test'\nversion = '1.0'\nmain = 'main.lua'\n",
        "astral.settings.text('rules', 'Rules', 'first => second', { max_length = 64, section = 'Rules' })\nlocal choices = {}\nfor index = 1, 40 do choices[index] = astral.settings.option('lang-' .. index, 'Language ' .. index) end\nastral.settings.choice('language', 'Language', choices, 'lang-40')\nastral.settings.color('tint', 'Tint', '', { section = 'Rules' })\nastral.settings.on_change('rules', function(value) astral.state.changed = value end)",
    );
    let handle = developer_settings(&root);
    start_host(&root, handle, None);
    let plugin_id = "astral.text-setting-test";
    assert_eq!(
        eval(plugin_id, "return astral.settings.values.rules"),
        "first => second"
    );
    assert_eq!(eval(plugin_id, "return astral.time.now_ms() > 0"), "true");
    let plugins = lua_host::plugins_json();
    assert_eq!(plugins.as_array().map(Vec::len), Some(1));
    assert_eq!(plugins[0]["textSettings"][0]["maxLength"], 64);
    assert_eq!(
        plugins[0]["switches"][0]["options"]
            .as_array()
            .map(Vec::len),
        Some(40)
    );
    support::on_page("editText", |arguments, reply| {
        assert_eq!(
            (
                text_at(arguments, 0),
                text_at(arguments, 1),
                arguments[2].as_u64()
            ),
            ("Rules".to_owned(), "first => second".to_owned(), Some(64))
        );

        if let Some(reply) = reply {
            reply(Some("first => third".to_owned()));
        }

        Value::Null
    });
    support::configure_pages(handle, "0.0.1");
    let route = format!("plugin-settings:{plugin_id}");
    let page = serde_json::to_value(model(&route)).unwrap();
    assert_eq!(
        page["sections"][1]["rows"][39]["key"],
        "choice.language.lang-40"
    );
    assert_eq!(
        (
            page["sections"][0]["rows"][1]["key"].as_str(),
            page["sections"][0]["rows"][1]["detail"].as_str()
        ),
        (Some("color.tint"), Some("Automatic"))
    );
    assert_eq!(
        action(&route, "color.tint", support::changed()).as_deref(),
        Some("plugin-color:astral.text-setting-test:tint")
    );
    let color_page =
        serde_json::to_value(model("plugin-color:astral.text-setting-test:tint")).unwrap();
    assert!(
        color_page["sections"][0]["rows"][1]["icon"]
            .as_str()
            .is_some_and(|icon| icon.starts_with("data:image/png;base64,"))
    );
    action(
        "plugin-color:astral.text-setting-test:tint",
        "swatch.5865F2",
        support::changed(),
    );
    assert_eq!(
        eval(plugin_id, "return astral.settings.values.tint"),
        "#5865F2"
    );
    ui::set_text(plugin_id, "tint", "blue");
    assert_eq!(
        eval(plugin_id, "return astral.settings.values.tint"),
        "#5865F2"
    );
    action(&route, "choice.language.lang-40", support::changed());
    assert_eq!(
        eval(plugin_id, "return astral.settings.values.language"),
        "lang-40"
    );
    assert_eq!(page["sections"][0]["rows"][0]["key"], "text.rules");
    let changed = recorder::<()>();
    let record = changed.clone();
    action(&route, "text.rules", Arc::new(move || push(&record, ())));
    assert_eq!(recorded(&changed).len(), 1);
    assert_eq!(
        eval(plugin_id, "return astral.settings.values.rules"),
        "first => third"
    );
    assert_eq!(
        eval(plugin_id, "return astral.state.changed"),
        "first => third"
    );
    stop_host();
    support::reset_pages();
}

fn wait_for_storage(identifier: &str, key: &str) -> String {
    let probe = format!(
        "local value = astral.storage.get('{key}'); return value == nil and '' or astral.json.encode(value)"
    );

    for _ in 0..200 {
        let value = eval(identifier, &probe);

        if !value.is_empty() {
            return value;
        }

        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    String::new()
}

fn note_view_batch(out: astral_core::wire::out::Out) {
    use astral_core::wire::format::{MAX_SPANS, Span, wire_scan};

    unsafe extern "C" {
        fn free(pointer: *mut core::ffi::c_void);
    }

    let bytes = unsafe { std::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut length = 0;

    let rewritten = unsafe {
        astral_core::wire::children::wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut length,
        )
    };

    if !rewritten.is_null() {
        unsafe { free(rewritten.cast()) };
    }
}

#[test]
fn lazy_view_nodes() {
    let (_turn, work) = &scenario("lazy_view_nodes");
    use astral_core::wire::out::Out;

    let root = work.join("view-nodes-host");
    plugin(
        &root,
        "nodes",
        &manifest("astral.view-nodes-test", &["ui.patch"]),
        "",
    );
    start_host(&root, developer_settings(&root), None);
    let properties = astral_core::wire::properties::current();
    let mut out = Out::batch();
    out.create(7501, b"view", 1);
    out.prop_string(properties.accessibility_id, b"composer-row");
    out.create(7502, b"stack", 1);
    out.prop_string(properties.accessibility_label, b"Attach");
    out.create(7503, b"text", 1);
    out.prop_string(properties.text, b"hello");
    out.put_children(7501, &[7502, 7503]);
    note_view_batch(out);

    let nodes = |code: &str| eval("astral.view-nodes-test", code);
    assert_eq!(
        nodes("local n = astral.ui.node(7501) return type(n) .. n.id .. n.type .. n.identifier"),
        "table7501viewcomposer-row"
    );
    assert_eq!(
        nodes(
            "local n = astral.ui.node(7501) return #n.children .. n.children[2] .. tostring(n.parent) .. tostring(n.label)"
        ),
        "27503nilnil"
    );
    assert_eq!(
        nodes(
            "local n = astral.ui.node(7503) return n.text .. astral.ui.node(n.parent).children[1] .. astral.ui.node(7502).label"
        ),
        "hello7502Attach"
    );
    assert_eq!(
        nodes(
            "local n = astral.ui.node(7501) local first = n.children n.children[1] = 0 return tostring(rawequal(first, n.children)) .. n.children[1]"
        ),
        "true0"
    );
    assert_eq!(nodes("return tostring(astral.ui.node(7599))"), "nil");

    let mut removal = Out::batch();
    removal.remove(&[7501]);
    note_view_batch(removal);
    assert_eq!(nodes("return tostring(astral.ui.node(7503))"), "nil");
    stop_host();
}

#[test]
fn shared_data() {
    let (_turn, work) = &scenario("shared_data");
    let root = work.join("shared-data-host");
    plugin(
        &root,
        "owner",
        &manifest("astral.data-owner", &["storage"]),
        "local icons = { languages = { lua = 'lua-plain', rust = 'rust-original' }, order = { 'lua', 'rust', 'zig' }, count = 3, ratio = 0.5, long = string.rep('x', 300) }\nastral.state.view = astral.data.share('icons', icons)\nastral.worker.run(fn() local view = astral.data.get('icons') return { first = view.order[1], length = #view.order, lua = view.languages.lua } end, nil, fn(result, problem) astral.storage.set('worker', { first = result and result.first, length = result and result.length, lua = result and result.lua, problem = problem }) end)\n",
    );
    plugin(
        &root,
        "reader",
        "id = 'astral.data-reader'\nname = 'Reader'\nversion = '1.0'\nmain = 'main.lua'\n",
        "",
    );
    start_host(&root, developer_settings(&root), None);

    assert!(
        running("astral.data-owner"),
        "{}",
        plugin_error("astral.data-owner")
    );
    let owner = |code: &str| eval("astral.data-owner", code);
    assert_eq!(
        owner("return astral.state.view.languages.rust"),
        "rust-original"
    );
    assert_eq!(
        owner("return #astral.state.view.order .. astral.state.view.order[3]"),
        "3zig"
    );
    assert_eq!(
        owner("return astral.state.view.count + astral.state.view.ratio"),
        "3.5"
    );
    assert_eq!(owner("return #astral.state.view.long"), "300");
    assert_eq!(owner("return tostring(astral.state.view.missing)"), "nil");
    assert_eq!(
        owner(
            "local keys = {} for key in pairs(astral.state.view.languages) do keys[#keys + 1] = key end return table.concat(keys, ',')"
        ),
        "lua,rust"
    );
    assert_eq!(
        owner(
            "local seen = {} for index, value in pairs(astral.state.view.order) do seen[#seen + 1] = index .. value end return table.concat(seen, ',')"
        ),
        "1lua,2rust,3zig"
    );
    assert!(
        owner("return select(2, pcall(function() astral.state.view.count = 4 end))")
            .contains("read-only")
    );
    assert_eq!(
        owner(
            "local copy = astral.data.copy(astral.state.view.order) table.sort(copy, function(a, b) return a > b end) return copy[1]"
        ),
        "zig"
    );
    assert!(owner("return tostring(astral.state.view)").contains("5 fields"));

    assert_eq!(
        eval(
            "astral.data-reader",
            "return astral.data.get('icons', 'astral.data-owner').languages.lua"
        ),
        "lua-plain"
    );
    assert_eq!(
        eval(
            "astral.data-reader",
            "return tostring(astral.data.get('icons'))"
        ),
        "nil"
    );

    let worker = wait_for_storage("astral.data-owner", "worker");
    assert!(
        worker.contains("\"first\":\"lua\"")
            && worker.contains("\"length\":3")
            && worker.contains("lua-plain"),
        "{worker}"
    );

    eval(
        "astral.data-reader",
        "astral.bus.on('deep', function(payload) astral.state.deep = payload.a.b[1] end)",
    );
    assert_eq!(
        owner(
            "return tostring((select(2, pcall(astral.bus.emit, 'deep', { a = { b = { 'nested' } } }))))"
        ),
        "nil"
    );
    let delivered = (0..200)
        .map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            eval("astral.data-reader", "return tostring(astral.state.deep)")
        })
        .find(|value| value != "nil");
    assert_eq!(delivered.as_deref(), Some("nested"));

    eval(
        "astral.data-reader",
        "astral.state.kept = astral.data.get('icons', 'astral.data-owner')",
    );
    lua_host::set_enabled("astral.data-owner", false);
    assert_eq!(
        eval(
            "astral.data-reader",
            "return tostring(astral.data.get('icons', 'astral.data-owner'))"
        ),
        "nil"
    );
    assert_eq!(
        eval("astral.data-reader", "return astral.state.kept.order[2]"),
        "rust"
    );
    stop_host();
}

#[test]
fn workers_rest_in_the_background() {
    let (_turn, work) = &scenario("workers_rest_in_the_background");
    let root = work.join("worker-rest-host");
    plugin(
        &root,
        "rest",
        &manifest("astral.worker-rest", &["storage"]),
        "",
    );
    start_host(&root, developer_settings(&root), None);
    lua_host::emit_event("app.background");
    eval(
        "astral.worker-rest",
        "astral.worker.run(fn() return 7 end, nil, fn(result) astral.storage.set('done', result) end)",
    );
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(
        eval(
            "astral.worker-rest",
            "return tostring(astral.storage.get('done'))"
        ),
        "nil"
    );
    lua_host::emit_event("app.memory_warning");
    lua_host::emit_event("app.foreground");
    assert_eq!(wait_for_storage("astral.worker-rest", "done"), "7");
    stop_host();
}

#[test]
fn jobs_run_in_another_engine() {
    let (_turn, work) = &scenario("jobs_run_in_another_engine");
    let root = work.join("worker-away-host");
    plugin(
        &root,
        "away",
        &manifest("astral.worker-away", &["storage"]),
        "",
    );
    start_host(&root, developer_settings(&root), None);
    worker::carry_with(Some(|order| {
        let sent = serde_json::to_string(&order).unwrap();
        std::thread::spawn(move || {
            let order: worker::Order = serde_json::from_str(&sent).unwrap();
            worker::fulfilled(order.request, &order.owner, worker::fulfil(&order));
        });
    }));
    eval(
        "astral.worker-away",
        "astral.data.share('words', { 'one', 'two' })\nastral.worker.run(fn(count) return astral.data.get('words')[count] end, 2, fn(result) astral.storage.set('word', result) end)",
    );
    assert_eq!(wait_for_storage("astral.worker-away", "word"), "\"two\"");
    eval(
        "astral.worker-away",
        "astral.worker.run(fn() error('no') end, nil, fn(_, problem) astral.storage.set('problem', problem) end)",
    );
    assert!(wait_for_storage("astral.worker-away", "problem").contains("no"));
    worker::carry_with(None);
    stop_host();
}

#[test]
fn long_tasks_run_in_slices() {
    let (_turn, work) = &scenario("long_tasks_run_in_slices");
    let root = work.join("sliced-task-host");
    plugin(
        &root,
        "sliced",
        &manifest("astral.sliced-test", &["storage"]),
        "astral.async(fn() local total = 0 for i = 1, 3000000 do total += i end astral.storage.set('sum', { total = total }) end)\nastral.async(fn() local seen = {} for i = 1, 3 do seen[#seen + 1] = i astral.task.yield() end astral.storage.set('yielded', { count = #seen }) end)\nlocal ok, problem = pcall(fn() local total = 0 for i = 1, 3000000 do total += i end return total end)\nastral.storage.set('main', { ok = ok, problem = problem })\nlocal generator = coroutine.wrap(fn() for i = 1, 2 do coroutine.yield(i) end end)\nastral.storage.set('generator', { first = generator(), second = generator() })\n",
    );
    start_host(&root, developer_settings(&root), None);
    let summed = wait_for_storage("astral.sliced-test", "sum");
    assert!(summed.contains("4500001500000"), "{summed}");
    assert!(wait_for_storage("astral.sliced-test", "yielded").contains('3'));
    let main = wait_for_storage("astral.sliced-test", "main");
    assert!(main.contains("instruction budget"), "{main}");
    let generator = wait_for_storage("astral.sliced-test", "generator");
    assert!(
        generator.contains('1') && generator.contains('2'),
        "{generator}"
    );
    stop_host();
}

#[test]
fn late_errors_name_the_line_that_started_them() {
    let (_turn, work) = &scenario("late_errors_name_the_line_that_started_them");
    let root = work.join("late-errors-host");
    let plugins = [
        (
            "late-timer",
            "local fn later()\n\terror('boom')\nend\nastral.time.after(1, later)\n",
            "timer: astral.late-timer:2: boom (started at astral.late-timer:4)",
        ),
        (
            "late-chain",
            "astral.time.after(1, fn()\n\tastral.time.after(1, fn()\n\t\terror('boom')\n\tend)\nend)\n",
            "timer: astral.late-chain:3: boom (started at astral.late-chain:2, from astral.late-chain:1)",
        ),
        (
            "late-task",
            "astral.async(fn()\n\tastral.task.yield()\n\terror('boom')\nend)\n",
            "timer: astral.late-task:3: boom (started at astral.late-task:1)",
        ),
        (
            "late-await",
            "astral.async(fn()\n\tastral.await(fn(done) astral.time.after(1, done) end)\n\terror('boom')\nend)\nastral.time.after(60000, fn() end)\n",
            "timer: astral.late-await:3: boom (started at astral.late-await:2, from astral.late-await:1)",
        ),
        (
            "late-worker",
            "astral.worker.run(fn() return 1 end, nil, fn()\n\terror('boom')\nend)\n",
            "worker callback: astral.late-worker:2: boom (started at astral.late-worker:1)",
        ),
        ("at-once", "astral.async(fn()\n\terror('boom')\nend)\n", ""),
    ];

    for (folder, main, _) in &plugins {
        plugin(
            &root,
            folder,
            &manifest(&format!("astral.{folder}"), &[]),
            main,
        );
    }

    start_host(&root, developer_settings(&root), None);

    for (folder, _, error) in &plugins {
        let identifier = format!("astral.{folder}");
        eventually("the plugin fails", || !plugin_error(&identifier).is_empty());
        let found = plugin_error(&identifier);

        if error.is_empty() {
            assert!(!found.contains("started at"), "{found}");
        } else {
            assert_eq!(found, *error);
        }
    }

    stop_host();
}

#[test]
fn failure_reports_show_the_calls_but_no_values() {
    let (_turn, work) = &scenario("failure_reports_show_the_calls_but_no_values");
    let root = work.join("failure-report-host");
    let plugins = [
        (
            "deep-report",
            "local fn show(user)\n\treturn user.name.first\nend\nastral.time.after(1, fn()\n\tlocal word = 'hunter2'\n\tlocal shown = show({ id = 1 })\n\treturn shown, word\nend)\n",
            "timer: astral.deep-report:2: attempt to index a nil value (field 'name') (started at astral.deep-report:4)",
            vec![
                "  astral.deep-report:2 in show (user table)",
                "  astral.deep-report:6 in the function at line 4 (word string)",
            ],
        ),
        (
            "full-report",
            "local seen = {}\nastral.time.after(1, fn()\n\tfor i = 1, 1e9 do\n\t\tseen['person' .. i] = { string.rep('x', 9000) .. i }\n\tend\nend)\n",
            "timer: not enough memory (started at astral.full-report:2)",
            vec![
                "  astral.full-report:4 in the function at line 2 (i number)",
                "largest tables:",
                "  seen[*] holds ",
            ],
        ),
        (
            "busy-report",
            "astral.time.after(1, fn()\n\tlocal total = 0\n\twhile true do\n\t\ttotal += 1\n\tend\nend)\n",
            "",
            vec![
                " in the function at line 1 (total number)",
                "hottest line: astral.busy-report:",
            ],
        ),
    ];

    for (folder, main, _, _) in &plugins {
        plugin(
            &root,
            folder,
            &manifest(&format!("astral.{folder}"), &[]),
            main,
        );
    }

    let reports = recorder::<Value>();
    let record = reports.clone();
    on("recordFailure", move |arguments| {
        push(&record, arguments.clone());
        Value::Null
    });
    start_host(&root, developer_settings(&root), None);

    for (folder, _, error, shown) in &plugins {
        let identifier = format!("astral.{folder}");

        let find = || {
            recorded(&reports)
                .into_iter()
                .find(|report| report[0] == identifier.as_str())
        };

        eventually("the failure is reported", || find().is_some());
        let report = find().expect("report");
        let trace = report[3].as_str().unwrap_or_default();
        assert!(
            error.is_empty() || report[2] == *error,
            "{}",
            report[2].as_str().unwrap_or_default()
        );

        for part in shown {
            assert!(trace.contains(part), "no {part:?} in:\n{trace}");
        }

        assert!(
            !trace.contains("hunter2") && !trace.contains("person"),
            "{trace}"
        );
    }

    stop_host();
}

#[test]
fn worker_jobs() {
    let (_turn, work) = &scenario("worker_jobs");
    let root = work.join("worker-host");
    plugin(
        &root,
        "worker",
        &manifest("astral.worker-test", &["storage"]),
        "local captured = 3\nastral.worker.run(fn(input) local total = 0 for i = 1, input.count do total += i end return { total = total, loud = string.upper(input.word) } end, { count = 100, word = 'ok' }, fn(result, problem) astral.storage.set('sum', { total = result and result.total, loud = result and result.loud, problem = problem }) end)\nastral.worker.run(fn() error('boom') end, nil, fn(result, problem) astral.storage.set('failed', { problem = problem }) end)\nastral.worker.run(fn() while true do end end, nil, fn(result, problem) astral.storage.set('runaway', { problem = problem }) end)\nlocal ok, problem = pcall(astral.worker.run, fn() return captured end, nil, fn() end)\nastral.storage.set('captured', { ok = ok, problem = problem })\n",
    );
    start_host(&root, developer_settings(&root), None);
    let summed = wait_for_storage("astral.worker-test", "sum");
    assert!(summed.contains("5050") && summed.contains("OK"), "{summed}");
    assert!(wait_for_storage("astral.worker-test", "failed").contains("boom"));
    assert!(
        eval(
            "astral.worker-test",
            "return astral.storage.get('captured').problem"
        )
        .contains("outer local 'captured'")
    );

    let runaway = {
        let mut found = String::new();

        for _ in 0..1000 {
            found = wait_for_storage("astral.worker-test", "runaway");

            if !found.is_empty() {
                break;
            }
        }

        found
    };

    assert!(runaway.contains("instruction budget"), "{runaway}");
    stop_host();
}

#[test]
fn segmented_choice_settings() {
    let (_turn, work) = &scenario("segmented_choice_settings");
    use astral_core::settings::pages::{action, model};
    let root = work.join("segmented-settings-host");
    plugin(
        &root,
        "sample",
        "id = 'astral.segmented-test'\nname = 'Segmented test'\nversion = '1.0'\nmain = 'main.lua'\n",
        "local o = astral.settings.option\nastral.settings.choice('size', 'Size', { o('s', 'Small'), o('m', 'Medium'), o('l', 'Large') }, 'm', { segmented = true, subtitle = 'How big' })\nastral.settings.choice('many', 'Many', { o('1', 'One'), o('2', 'Two'), o('3', 'Three'), o('4', 'Four'), o('5', 'Five') }, '1', { segmented = true })",
    );
    let handle = developer_settings(&root);
    start_host(&root, handle, None);
    support::configure_pages(handle, "0.0.1");
    let plugin_id = "astral.segmented-test";
    let route = format!("plugin-settings:{plugin_id}");
    let page = serde_json::to_value(model(&route)).unwrap();
    let rows = &page["sections"][0]["rows"];
    let kinds_and_keys: Vec<(i64, &str, bool)> = rows
        .as_array()
        .unwrap()
        .iter()
        .take(4)
        .map(|row| {
            (
                row["kind"].as_i64().unwrap(),
                row["key"].as_str().unwrap(),
                row["on"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds_and_keys,
        [
            (9, "segmented.size", false),
            (10, "choice.size.s", false),
            (10, "choice.size.m", true),
            (10, "choice.size.l", false),
        ]
    );
    assert_eq!(rows[0]["subtitle"], "How big");
    assert_eq!(page["sections"][1]["title"], "Many");
    assert_eq!(page["sections"][1]["rows"][4]["kind"], 5);
    action(&route, "choice.size.l", support::changed());
    assert_eq!(eval(plugin_id, "return astral.settings.values.size"), "l");
    stop_host();
    support::reset_pages();
}

#[test]
fn a_waiting_task_runs_what_it_deferred_when_its_plugin_stops() {
    let (_turn, work) = &scenario("a_waiting_task_runs_what_it_deferred_when_its_plugin_stops");
    let root = work.join("deferred-tasks-host");
    let main = "astral.async(fn()\n\tdefer astral.gateway.dispatch('ASTRAL_DEFERRED', {}) end\n\tastral.await(fn(done) finish = done end)\nend)\nastral.async(fn()\n\tdefer astral.gateway.dispatch('ASTRAL_DONE_BEFORE', {}) end\nend)\n";
    plugin(
        &root,
        "deferred",
        &manifest("astral.deferred-tasks", &["messages.local"]),
        main,
    );
    let sent = recorder::<String>();
    let record = sent.clone();
    on("dispatchGateway", move |arguments| {
        push(
            &record,
            arguments[0].as_str().unwrap_or_default().to_owned(),
        );
        json!(true)
    });
    start_host(&root, developer_settings(&root), None);
    let finished = recorded(&sent);
    assert_eq!(finished.len(), 1);
    assert!(finished[0].contains("ASTRAL_DONE_BEFORE"));
    stop_host();
    let stopped = recorded(&sent);
    assert_eq!(stopped.len(), 2);
    assert!(stopped[1].contains("ASTRAL_DEFERRED"));
}

const PLUGIN_DEFINED: [&str; 2] = ["astral.on_reload", "astral.on_stop"];

const SURFACE_WALKER: &str = "local found, seen = {}, {}\nlocal function walk(path, value, depth)\n  if depth > 3 or seen[value] then return end\n  seen[value] = true\n  for key, child in pairs(value) do\n    if type(key) == 'string' and key:match('^[a-z][a-z0-9_]*$') then\n      local name = path .. '.' .. key\n      if type(child) == 'function' then found[#found + 1] = name elseif type(child) == 'table' then walk(name, child, depth + 1) end\n    end\n  end\nend\nwalk('astral', astral, 0)\ntable.sort(found)\nreturn table.concat(found, '\\n')";

const PERMISSION_MAP_HEADER: &str = "[permissions]\n";

const PERMISSION_PROBE: &str = "local lines = {}\nlocal noop = function() end\nPROBE_ARGUMENTS = { {}, { '1' }, { {} }, { '1', noop }, { {}, noop }, { '1', '1' }, { '1', {} }, { '1', '1', noop }, { '1', {}, noop }, { 1, noop } }\nSHAPED_ARGUMENTS = { ['astral.discord.mentions_me'] = { { { guild_id = '1', mention_roles = { '1' } } } }, ['astral.discord.readable'] = { { { guild_id = '1' } } }, ['astral.events.gateway'] = { { { READY = noop } } }, ['astral.messages.hook'] = { { { send = noop } } }, ['astral.ui.mount'] = { { function() return { items = {} } end, {}, {} } } }\nlocal function probe(path, value, depth)\n  if depth > 3 then return end\n  local keys = {}\n  for key in pairs(value) do if type(key) == 'string' and key:match('^[a-z][a-z0-9_]*$') then keys[#keys + 1] = key end end\n  table.sort(keys)\n  for _, key in ipairs(keys) do\n    local child, name = value[key], path .. '.' .. key\n    if type(child) == 'function' then\n      local needed\n      for _, arguments in ipairs(SHAPED_ARGUMENTS[name] or PROBE_ARGUMENTS) do\n        local _, problem = pcall(child, table.unpack(arguments, 1, 3))\n        needed = tostring(problem):match(\"permission '([%w._]+)' is not declared\")\n        if needed then break end\n      end\n      if needed then lines[#lines + 1] = string.format('\"%s\" = \"%s\"', name, needed) end\n    elseif type(child) == 'table' and name != 'astral.enums' then probe(name, child, depth + 1) end\n  end\nend\nprobe('astral', astral, 0)\nreturn table.concat(lines, '\\n')";

fn sdk_functions() -> std::collections::BTreeSet<String> {
    let sdk = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/sdk/library/astral.lua"
    ))
    .expect("sdk");

    sdk.lines()
        .filter_map(|line| line.strip_prefix("function "))
        .filter_map(|rest| rest.split('(').next())
        .filter(|name| name.starts_with("astral.") && !name.contains(':'))
        .map(str::to_owned)
        .collect()
}

#[test]
fn plugin_images() {
    let (_turn, work) = &scenario("plugin_images");
    use astral_core::support::image_cache;
    let root = work.join("images-host");
    image_cache::configure(&root.join("image-cache"));
    plugin(
        &root,
        "fetcher",
        &manifest("astral.images-fetcher", &["network"]),
        "return true",
    );
    plugin(
        &root,
        "discord",
        &manifest("astral.images-discord", &["net.discord"]),
        "return true",
    );
    let url = "https://cdn.discordapp.com/avatars/1/a.png";
    assert!(image_cache::store(url, b"\x89PNG\r\n\x1a\nrest"));
    assert!(!image_cache::store("https://example.com/page", b"<html>"));
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.images-discord",
            &format!(
                "astral.images.pin('{url}') local pinned = astral.images.cached('{url}') local outside = pcall(astral.images.pin, 'https://example.com/a.png') local plain = pcall(astral.images.prefetch, 'http://cdn.discordapp.com/a.png') return tostring(pinned) .. tostring(outside) .. tostring(plain) .. tostring(astral.images.cached('https://example.com/b.png'))"
            )
        ),
        "truefalsefalsefalse"
    );
    assert_eq!(
        eval(
            "astral.images-fetcher",
            &format!(
                "astral.images.prefetch({{'{url}'}}) astral.images.unpin('{url}') return 'ok'"
            )
        ),
        "ok"
    );
    stop_host();
    let pins = std::fs::read_to_string(root.join("image-cache").join("pins.toml")).unwrap();
    assert!(pins.contains("astral.images-discord") && !pins.contains("astral.images-fetcher"));
    image_cache::forget_owner("astral.images-discord");
    assert!(
        !std::fs::read_to_string(root.join("image-cache").join("pins.toml"))
            .unwrap()
            .contains("astral.images-discord")
    );
}

#[test]
fn a_picture_is_asked_about_once_per_download() {
    let (_turn, work) = &scenario("a_picture_is_asked_about_once_per_download");
    use astral_core::app::exchange::{Decision, EVERY_STAGE, begin_request};
    use astral_core::app::network::{Probe, decide};

    let root = work.join("picture-question-host");
    plugin(
        &root,
        "swapper",
        &manifest("astral.picture-swapper", &["ui.images"]),
        "astral.state.calls = 0\nastral.ui.image_rewrite('https://cdn.discordapp.com/', function(url)\n  astral.state.calls += 1\n  return url .. '?swapped'\nend)\n",
    );
    start_host(&root, developer_settings(&root), None);
    let url = "https://cdn.discordapp.com/emojis/1.png";
    let calls = || eval("astral.picture-swapper", "return astral.state.calls");

    let ask = || {
        decide(&Probe {
            method: "GET",
            url,
            host: "cdn.discordapp.com",
            path: "/emojis/1.png",
            json_body: false,
        })
        .handles()
    };

    let sent_to = || match begin_request(request("GET", url, "/emojis/1.png", &[], ""), EVERY_STAGE)
    {
        Decision::Forward { request, .. } => request.map(|request| request.url),
        _ => None,
    };

    assert!(ask());
    assert_eq!(sent_to(), Some(format!("{url}?swapped")));
    assert_eq!(calls(), "1");

    assert!(ask());
    astral_core::lua::host::refresh_decorations();
    assert_eq!(sent_to(), Some(format!("{url}?swapped")));
    assert_eq!(calls(), "3");
    stop_host();
}

#[test]
fn plugin_secrets() {
    let (_turn, work) = &scenario("plugin_secrets");
    let root = work.join("secrets-host");
    plugin(
        &root,
        "keeper",
        &manifest("astral.secrets-keeper", &["secrets"]),
        "return true",
    );
    plugin(
        &root,
        "outsider",
        &manifest("astral.secrets-outsider", &[]),
        "return true",
    );
    let vault: Arc<Mutex<std::collections::BTreeMap<String, String>>> = Arc::default();
    let writes = vault.clone();
    on("writeSecret", move |arguments| {
        let (name, value) = (text_at(arguments, 0), text_at(arguments, 1));
        let mut vault = writes.lock().unwrap();

        if value.is_empty() {
            vault.remove(&name);
        } else {
            vault.insert(name, value);
        }

        json!(true)
    });
    let reads = vault.clone();
    on("readSecret", move |arguments| {
        reads
            .lock()
            .unwrap()
            .get(&text_at(arguments, 0))
            .map_or(Value::Null, |value| json!(value))
    });
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.secrets-keeper",
            "local stored = astral.secrets.set('token', 'abc') local read = astral.secrets.get('token') local removed = astral.secrets.delete('token') return tostring(stored) .. read .. tostring(removed) .. tostring(astral.secrets.get('token')) .. tostring(pcall(astral.secrets.set, '../x', 'y'))"
        ),
        "trueabctruenilfalse"
    );
    assert!(
        eval(
            "astral.secrets-outsider",
            "return select(2, pcall(astral.secrets.get, 'token'))"
        )
        .contains("permission 'secrets'")
    );
    eval(
        "astral.secrets-keeper",
        "astral.secrets.set('kept', 'v') return true",
    );
    stop_host();
    assert_eq!(
        vault.lock().unwrap().keys().cloned().collect::<Vec<_>>(),
        vec!["astral.secrets-keeper/kept".to_owned()]
    );
    a_restored_backup_asks_for_the_secret_again(&root, &vault);
}

fn a_restored_backup_asks_for_the_secret_again(
    root: &Path,
    vault: &Arc<Mutex<std::collections::BTreeMap<String, String>>>,
) {
    let keeper = "astral.secrets-keeper";

    let lost = || {
        lua_host::plugins_json()
            .as_array()
            .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == keeper))
            .is_some_and(|plugin| plugin["lostSecrets"] == true)
    };

    let writes = vault.clone();
    on("writeSecret", move |arguments| {
        writes
            .lock()
            .unwrap()
            .insert(text_at(arguments, 0), text_at(arguments, 1));
        json!(true)
    });
    let reads = vault.clone();
    on("readSecret", move |arguments| {
        reads
            .lock()
            .unwrap()
            .get(&text_at(arguments, 0))
            .map_or(Value::Null, |value| json!(value))
    });
    let toasts = Arc::new(Mutex::new(0));
    let shown = toasts.clone();
    on("showToast", move |_| {
        *shown.lock().unwrap() += 1;
        json!(true)
    });
    vault.lock().unwrap().clear();
    start_host(root, developer_settings(root), None);
    assert!(!lost());

    for _ in 0..2 {
        assert_eq!(
            eval(keeper, "return tostring(astral.secrets.get('kept'))"),
            "nil"
        );
    }

    eval(keeper, "return tostring(astral.secrets.get('never'))");
    assert!(lost());
    assert_eq!(*toasts.lock().unwrap(), 1);
    eval(keeper, "return tostring(astral.secrets.set('kept', 'w'))");
    assert!(!lost());
    stop_host();
}

#[test]
fn plugin_conflicts() {
    let (_turn, work) = &scenario("plugin_conflicts");
    let root = work.join("conflict-host");

    let paint = |color: &str, answer: bool| {
        let request = if answer {
            "return { status = 200, body = '{}' }"
        } else {
            "return nil"
        };

        format!(
            "astral.ui.patch({{ id = 'composer.gift' }}, function() return {{ background = {color}, hidden = true }} end)\nastral.net.intercept({{ method = 'POST', path = '/channels/%d+/messages$', request = function() {request} end }})\n"
        )
    };

    plugin(
        &root,
        "a-first",
        &manifest("astral.conflict-first", &["ui.patch", "net.discord"]),
        &paint("0xFF00FF00", false),
    );
    plugin(
        &root,
        "b-second",
        &manifest("astral.conflict-second", &["ui.patch", "net.discord"]),
        &paint("0xFFFF0000", true),
    );
    plugin(
        &root,
        "c-reader",
        &manifest("astral.conflict-reader", &["ui.patch", "net.discord"]),
        "astral.ui.patch({ id = 'composer.gift' }, function() return { hidden = true } end)\nastral.net.intercept({ path = '/channels/%d+/messages$', response = function() end })\n",
    );
    start_host(&root, developer_settings(&root), None);
    let target = patch_target(c"composer.gift", c"view", "composer.gift".len(), 0, 0);
    let mut patch = AstralNodePatch::default();
    assert_eq!(
        unsafe { nodes::astral_lua_patch_node(&raw const target, &raw mut patch) },
        1
    );
    let mut send = request(
        "POST",
        "https://discord.com/api/v9/channels/1/messages",
        "/api/v9/channels/1/messages",
        &[],
        "{}",
    );
    assert_eq!(
        http::intercept_request(&mut send)
            .response
            .map(|response| response.status),
        Some(200)
    );
    let plugins = lua_host::plugins_json();

    let conflicts = |identifier: &str| {
        plugins
            .as_array()
            .and_then(|plugins| plugins.iter().find(|plugin| plugin["id"] == identifier))
            .map(|plugin| plugin["conflicts"].clone())
            .unwrap_or_default()
    };

    stop_host();
    let first = conflicts("astral.conflict-first");
    let on = first[0]["on"].as_array().cloned().unwrap_or_default();
    assert_eq!(first[0]["id"], "astral.conflict-second");
    assert!(
        on.contains(&json!("ui.patch composer.gift background")),
        "{first}"
    );
    assert!(
        on.contains(&json!("net.intercept POST /channels/%d+/messages$")),
        "{first}"
    );
    assert_eq!(
        conflicts("astral.conflict-second")[0]["id"],
        "astral.conflict-first"
    );
    assert_eq!(conflicts("astral.conflict-reader"), json!([]));
}

fn members_of(wanted: &str) -> &'static [(&'static str, &'static str)] {
    astral_core::support::enums::ALL
        .iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, members)| *members)
        .unwrap_or_else(|| panic!("the {wanted} enum"))
}

fn with_enum_permissions(permissions: &str) -> String {
    use astral_core::lua::host::{live, ui};
    use astral_core::support::enums::{Event, LiveSource};

    let mut lines: Vec<String> = permissions.lines().map(str::to_owned).collect();

    for (member, value) in members_of("Event") {
        let event = Event::parse(value).expect("a known event");
        let permission = ui::event_permission(event).value();
        lines.push(format!("\"astral.Event.{member}\" = \"{permission}\""));
    }

    for (member, value) in members_of("LiveSource") {
        let source = LiveSource::parse(value).expect("a known source");
        let permission = live::permission(source).value();
        lines.push(format!("\"astral.LiveSource.{member}\" = \"{permission}\""));
    }

    lines.sort();
    lines.join("\n")
}

#[test]
fn addons_order_rows_and_act_on_messages() {
    let (_turn, work) = &scenario("addons_order_rows_and_act_on_messages");
    let root = work.join("rows-host");
    plugin(
        &root,
        "rows",
        &manifest("astral.rows", &["ui.patch", "ui.press"]),
        "return true",
    );
    start_host(&root, developer_settings(&root), None);
    let run = |code: &str| eval("astral.rows", code);

    let refused = |code: &str| {
        run(&format!(
            "local ok, message = pcall(fn() {code} end) return tostring(ok) .. ' ' .. tostring(message)"
        ))
    };

    assert_eq!(run("return #astral.ui.row_keys('dm.row:')"), "0");
    assert_eq!(
        run(
            "astral.ui.order_rows('dm.row:', { '2', '1' }) astral.ui.order_rows('dm.row:', {}) return 'ok'"
        ),
        "ok"
    );

    for (code, reason) in [
        ("astral.ui.order_rows('d', {})", "prefix must be 3 to 95"),
        (
            "astral.ui.order_rows('dm.row:', { 1 })",
            "keys must be a list",
        ),
        (
            "for index = 1, 9 do astral.ui.order_rows('row' .. index .. ':', { '1' }) end",
            "at most 8 per plugin",
        ),
        (
            "astral.messages.act('x', astral.MessageAct.Reply)",
            "must be a message's id",
        ),
        (
            "astral.messages.act('7', 'delete')",
            "must be an astral.MessageAct",
        ),
    ] {
        let answer = refused(code);
        assert!(
            answer.starts_with("false ") && answer.contains(reason),
            "{code}: {answer}"
        );
    }

    assert_eq!(
        run(
            "local done, reason = astral.messages.act('7', astral.MessageAct.Reply) return tostring(done) .. ' ' .. reason"
        ),
        "false missing"
    );
    stop_host();
}

#[test]
fn runtime_surface_matches_the_sdk() {
    let (_turn, work) = &scenario("runtime_surface_matches_the_sdk");
    let root = work.join("surface-host");
    plugin(
        &root,
        "surface",
        &manifest("astral.surface", &[]),
        "return true",
    );
    start_host(&root, developer_settings(&root), None);
    let runtime: std::collections::BTreeSet<String> = eval("astral.surface", SURFACE_WALKER)
        .lines()
        .map(str::to_owned)
        .collect();
    let permissions = eval("astral.surface", PERMISSION_PROBE);
    let documented = sdk_functions();
    let undocumented: Vec<&String> = runtime.difference(&documented).collect();
    let missing: Vec<&String> = documented
        .difference(&runtime)
        .filter(|name| !PLUGIN_DEFINED.contains(&name.as_str()))
        .collect();
    stop_host();
    assert!(
        undocumented.is_empty(),
        "add these to packages/sdk/library/astral.lua: {undocumented:?}"
    );
    assert!(
        missing.is_empty(),
        "the SDK declares functions the runtime lacks: {missing:?}"
    );
    let map_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packages/sdk/permissions.toml"
    );
    let expected = format!(
        "{PERMISSION_MAP_HEADER}{}\n",
        with_enum_permissions(&permissions)
    );

    if std::env::var_os("ASTRAL_UPDATE_PERMISSIONS").is_some() {
        std::fs::write(map_path, &expected).expect("write permissions.toml");
    }

    assert_eq!(
        std::fs::read_to_string(map_path).unwrap_or_default(),
        expected,
        "packages/sdk/permissions.toml is stale; rerun with ASTRAL_UPDATE_PERMISSIONS=1"
    );
}

#[test]
fn an_answer_is_held_when_another_waiting_plugin_stops() {
    let (_turn, work) = &scenario("held-other");
    held_answer_after_another_plugin_stops(work, "astral.held-other");
}

#[test]
fn an_answer_is_held_when_a_later_plugin_stops() {
    let (_turn, work) = &scenario("held-later");
    held_answer_after_another_plugin_stops(work, "astral.held-later");
}

#[test]
fn a_required_interceptor_keeps_messages_when_it_fails() {
    let (_turn, work) = &scenario("required-interceptor");
    required_hooks_keep_messages_when_they_fail(
        work,
        "astral.net.intercept({ method = 'POST', path = '/messages$', required = true, request = fn(request) if request.body:find('secret') then error('no secret') end end })\n",
    );
}

#[test]
fn a_required_transform_keeps_messages_when_it_fails() {
    let (_turn, work) = &scenario("required-transform");
    required_hooks_keep_messages_when_they_fail(
        work,
        "astral.messages.transform(fn(text) if text == 'secret' then error('no secret') end end, { required = true })\n",
    );
}

#[test]
fn a_checked_subscription_only_hears_events_with_what_discord_always_sends() {
    let (_turn, work) = &scenario("checked_events");
    let root = work.join("checked-host");
    plugin(
        &root,
        "checked",
        "id = 'astral.checked'\nname = 'Checked'\nversion = '1.0'\nmain = 'main.lua'\npermissions = ['events.gateway']\nmin_api_version = '0.42.0'\n",
        "astral.state.heard = ''\nlocal fn note(mark) astral.state.heard ..= mark end\nastral.events.on(astral.Event.Gateway, fn(event) note(event.data.author.id) end, { 'MESSAGE_CREATE', checked = true })\nastral.events.on(astral.Event.Gateway, fn() note('.') end, { 'MESSAGE_CREATE' })\nastral.events.gateway({ PRESENCE_UPDATE = fn(data) note(data.user.id) end, SESSIONS_REPLACE = fn(data) note('s' .. #data) end }, { checked = true })\n",
    );
    start_host(&root, developer_settings(&root), None);

    let heard = |kind: &str, data: &str| {
        process(&format!(r#"{{"op":0,"t":"{kind}","s":1,"d":{data}}}"#));
        eval(
            "astral.checked",
            "local heard = astral.state.heard astral.state.heard = '' return heard",
        )
    };

    assert_eq!(
        heard(
            "MESSAGE_CREATE",
            r#"{"id":"1","channel_id":"2","author":{"id":"3"}}"#
        ),
        "3."
    );

    for broken in [
        "null",
        "[]",
        r#""text""#,
        "{}",
        r#"{"id":"1","channel_id":"2"}"#,
        r#"{"id":"1","channel_id":"2","author":null}"#,
        r#"{"id":"1","channel_id":"2","author":{}}"#,
        r#"{"id":1,"channel_id":"2","author":{"id":"3"}}"#,
    ] {
        assert_eq!(heard("MESSAGE_CREATE", broken), ".", "{broken}");
    }

    assert_eq!(heard("PRESENCE_UPDATE", r#"{"user":{"id":"4"}}"#), "4");
    assert_eq!(heard("PRESENCE_UPDATE", r#"{"user":{}}"#), "");
    assert_eq!(heard("SESSIONS_REPLACE", r#"[{},{}]"#), "s2");
    assert_eq!(heard("SESSIONS_REPLACE", "null"), "");
    stop_host();
}

#[test]
fn a_loop_over_a_missing_list_does_nothing() {
    let (_turn, work) = &scenario("each");
    let root = work.join("each-host");
    plugin(
        &root,
        "each",
        "id = 'astral.each'\nname = 'Each'\nversion = '1.0'\nmain = 'main.lua'\n",
        "fn told(list) local said = '' for value, place in astral.each(list) do said ..= place .. tostring(value) end return said end\n",
    );
    start_host(&root, developer_settings(&root), None);
    assert_eq!(
        eval(
            "astral.each",
            "return told({'a', false, 'c', nil, 'e'}) .. '|' .. told({}) .. told(nil) .. told('abc') .. told(7)"
        ),
        "1a2false3c|"
    );
    stop_host();
}
