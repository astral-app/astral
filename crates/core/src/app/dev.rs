use core::ffi::{CStr, c_char};

use serde_json::{Value, json};

use super::host;
use super::state::{App, PackKind, app};
use super::{reload_enabled_plugins, select_pack, theme};
use crate::lua::host as lua_host;
use crate::support::bridge::{AstralRustString, bytes};
use crate::support::host_callback::{AstralCallback, adopt_reply};

const OK: i64 = crate::network::status::OK;
const BAD_REQUEST: i64 = 400;

#[derive(Clone, Copy)]
enum Method {
    Enabled,
    OnMain,
    Status,
    Routes,
    Plugins,
    Reload,
    Eval,
    EvalShapes,
    SetEnabled,
}

impl Method {
    fn parse(name: &str) -> Option<Method> {
        Some(match name {
            "enabled" => Method::Enabled,
            "onMain" => Method::OnMain,
            "status" => Method::Status,
            "routes" => Method::Routes,
            "plugins" => Method::Plugins,
            "reload" => Method::Reload,
            "eval" => Method::Eval,
            "evalShapes" => Method::EvalShapes,
            "setEnabled" => Method::SetEnabled,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Themes,
    UnboundTheme,
    Theme,
    IconPack,
    FontPack,
    SoundPack,
    Shader,
    EmojiPack,
    Bundle,
    Draft,
    Reload,
    ExportBackup,
    ImportBackup,
    Gateway,
    Debug,
    Network,
    HostCall,
    Tree,
    At,
    Tap,
    Hold,
    Type,
    Frames,
    Press,
    Open,
    Presses,
    BackgroundRefresh,
    Locale,
    Screen,
}

impl Route {
    fn parse(method: &str, route: &str) -> Option<Route> {
        Some(match (method, route) {
            ("GET", "/themes") => Route::Themes,
            ("POST", "/unbound-theme") => Route::UnboundTheme,
            ("POST", "/theme") => Route::Theme,
            ("POST", "/icon-pack") => Route::IconPack,
            ("POST", "/font-pack") => Route::FontPack,
            ("POST", "/sound-pack") => Route::SoundPack,
            ("POST", "/shader") => Route::Shader,
            ("POST", "/emoji-pack") => Route::EmojiPack,
            ("POST", "/bundle") => Route::Bundle,
            ("POST", "/draft") => Route::Draft,
            ("POST", "/reload") => Route::Reload,
            ("GET", "/backup") => Route::ExportBackup,
            ("POST", "/backup") => Route::ImportBackup,
            ("POST", "/gateway") => Route::Gateway,
            ("POST", "/debug") => Route::Debug,
            ("POST", "/network") => Route::Network,
            ("POST", "/host-call") => Route::HostCall,
            ("POST", "/tree") => Route::Tree,
            ("POST", "/at") => Route::At,
            ("POST", "/tap") => Route::Tap,
            ("POST", "/hold") => Route::Hold,
            ("POST", "/type") => Route::Type,
            ("POST", "/screen") => Route::Screen,
            ("POST", "/frames") => Route::Frames,
            ("POST", "/press") => Route::Press,
            ("POST", "/open") => Route::Open,
            ("POST", "/presses") => Route::Presses,
            ("POST", "/background-refresh") => Route::BackgroundRefresh,
            ("POST", "/locale") => Route::Locale,
            _ => return None,
        })
    }
}

fn response(status: i64, body: Value) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert("status".to_owned(), json!(status));
    fields.insert("body".to_owned(), body);
    Value::Object(fields)
}

fn route(current: &App, request: &Value) -> Value {
    let text = |key: &str| {
        request
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };

    let Some(route) = Route::parse(&text("method"), &text("route")) else {
        return Value::Null;
    };

    let body = text("body");
    let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);

    match route {
        Route::Network => {
            if let Some(recording) = parsed.get("recording").and_then(Value::as_bool) {
                super::inspector::set_recording(recording);
            }

            if parsed.get("clear").and_then(Value::as_bool) == Some(true) {
                super::inspector::clear();
            }

            if let Some(on) = parsed.get("compare").and_then(Value::as_bool) {
                super::bridge_compare::set_on(on);
            }

            if parsed.get("compared").and_then(Value::as_bool) == Some(true) {
                return response(OK, super::bridge_compare::report());
            }

            let after = parsed.get("after").and_then(Value::as_u64).unwrap_or(0);
            let mut body = super::inspector::status();
            body["requests"] = super::inspector::list(after);
            response(OK, body)
        }
        Route::HostCall => host_call(&parsed),
        Route::Screen => screen(&parsed),
        Route::Frames => response(
            OK,
            frames(parsed.get("on").and_then(Value::as_bool).unwrap_or(false)),
        ),
        Route::Press => press(&parsed),
        Route::At => identify_at(&parsed),
        Route::Tap => tap_at(&parsed, false),
        Route::Hold => tap_at(&parsed, true),
        Route::Type => type_text(&parsed),
        Route::Open => open(&parsed),
        Route::BackgroundRefresh => background_refresh(),
        Route::Locale => locale(&parsed),
        Route::Presses => {
            let after = parsed.get("after").and_then(Value::as_u64).unwrap_or(0);
            let presses: Vec<Value> = super::presses_after(after)
                .into_iter()
                .map(|(sequence, identifier)| json!({ "sequence": sequence, "identifier": identifier }))
                .collect();
            response(OK, json!({ "presses": presses }))
        }
        Route::Tree => {
            let root = parsed
                .get("root")
                .and_then(Value::as_i64)
                .and_then(|root| i32::try_from(root).ok());

            match crate::wire::view_tree::dump(root) {
                Some(mut tree) => {
                    if let Some(page) = crate::settings::navigator::top_page() {
                        tree["page"] = serde_json::to_value(page).unwrap_or_default();
                    }

                    response(OK, tree)
                }
                None => response(BAD_REQUEST, json!({ "error": "no view drawn yet" })),
            }
        }
        Route::Themes => {
            let themes = theme::list(current);
            let identifiers: Vec<Value> = themes
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|theme| theme.get("id").cloned())
                .collect();
            response(
                OK,
                json!({ "active": theme::active(current), "themes": identifiers }),
            )
        }
        Route::UnboundTheme => {
            let body = match super::theme_import::unbound_source(&body) {
                Ok(body) => body,
                Err(error) => return response(BAD_REQUEST, json!({ "error": error })),
            };

            if let Some(error) =
                theme::import_unbound(current, &body, super::theme_import::IMPORTED_THEME)
            {
                return response(BAD_REQUEST, json!({ "error": error }));
            }

            theme::apply(current, &theme::active(current));
            super::refresh_settings();
            response(OK, json!({ "active": theme::active(current) }))
        }
        Route::Theme
        | Route::IconPack
        | Route::FontPack
        | Route::EmojiPack
        | Route::SoundPack
        | Route::Shader
        | Route::Bundle => {
            let Some(identifier) = parsed.get("id").and_then(Value::as_str).map(str::to_owned)
            else {
                return response(BAD_REQUEST, json!({ "error": "id is required" }));
            };

            match route {
                Route::IconPack if !select_pack(current, PackKind::Icons, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such icon pack" }));
                }
                Route::FontPack if !select_pack(current, PackKind::Fonts, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such font pack" }));
                }
                Route::EmojiPack if !select_pack(current, PackKind::Emoji, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such emoji pack" }));
                }
                Route::SoundPack if !select_pack(current, PackKind::Sounds, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such sound pack" }));
                }
                Route::Shader if !select_pack(current, PackKind::Shaders, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such shader" }));
                }
                Route::Bundle if !super::bundles::apply(current, &identifier) => {
                    return response(BAD_REQUEST, json!({ "error": "no such bundle" }));
                }
                Route::Theme => theme::apply(current, &identifier),
                _ => {}
            }

            super::refresh_settings();

            let active = if route == Route::Theme {
                theme::active(current)
            } else {
                identifier
            };

            response(OK, json!({ "active": active }))
        }
        Route::Draft => match super::worn_draft::answer(current, &parsed) {
            Ok(body) => response(OK, body),
            Err(error) => response(BAD_REQUEST, json!({ "error": error })),
        },
        Route::Reload => {
            let reloaded = reload_enabled_plugins();
            current.invalidate_packs();
            super::refresh_images(current);
            theme::apply(current, &theme::active(current));
            super::refresh_settings();
            response(
                OK,
                json!({ "plugins": reloaded, "theme": theme::active(current) }),
            )
        }
        Route::ExportBackup => response(OK, json!({ "backup": theme::export_backup(current) })),
        Route::ImportBackup => {
            let Some(backup) = parsed.get("backup").and_then(Value::as_str) else {
                return response(BAD_REQUEST, json!({ "error": "backup is required" }));
            };

            if let Some(error) = theme::apply_backup(current, backup) {
                return response(BAD_REQUEST, json!({ "error": error }));
            }

            super::refresh_settings();
            response(OK, json!({ "imported": true }))
        }
        Route::Debug => {
            debug_report(parsed.get("diagnostics").and_then(Value::as_bool) == Some(true))
        }
        Route::Gateway => {
            let queued = !body.is_empty()
                && host::request(host::Request::InjectGateway { message: &body }).flag();
            let status = if queued { OK } else { BAD_REQUEST };
            response(
                status,
                json!({ "queued": queued, "needs": "Staff DevTools on, for an uncompressed gateway" }),
            )
        }
    }
}

fn debug_report(diagnostics: bool) -> Value {
    use crate::lua::host::http::{CommandContext, CommandReply, run_command};
    let options = json!([{ "name": "diagnostics", "value": diagnostics }]);

    let context = CommandContext {
        channel_id: String::new(),
        guild_id: None,
    };

    let reply = {
        let _held = crate::lua::host::lock();
        run_command("debug", &options, &context)
    };

    let Some(CommandReply::Send { attachments, .. }) = reply else {
        return response(
            BAD_REQUEST,
            json!({ "error": "the astral.debug internal plugin is not running" }),
        );
    };

    let encode = |content_type: &str| {
        attachments
            .iter()
            .find(|attachment| attachment.content_type == content_type)
            .map(|attachment| crate::lua::host::install::encode_base64(&attachment.data))
    };

    let alt = attachments
        .iter()
        .find_map(|attachment| attachment.description.clone());
    response(
        OK,
        json!({ "card": encode("image/png"), "alt": alt, "diagnostics": encode("application/zip") }),
    )
}

fn status() -> Value {
    let stats = crate::wire::decorate::astral_wire_stats();
    let pages = crate::wire::pages::astral_page_template_status();

    let pages = if pages.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(pages) }
            .to_string_lossy()
            .into_owned()
    };

    json!({
        "network": super::network::stats(),
        "lua": crate::lua::host::lock_wait_stats(),
        "discordRecords": crate::discord::cache::kept_stats(),
        "wire": {
            "channel": crate::wire::ids::astral_wire_current_channel().to_string(),
            "authors": stats.authors,
            "withUser": stats.with_user,
            "withChannel": stats.with_channel,
            "tagged": stats.tagged,
            "pages": pages,
            "trackedNodes": stats.tracked_nodes,
            "decoratedRows": stats.decorated_rows,
            "navigators": crate::wire::pages::astral_page_navigator_count(),
            "depth": crate::wire::pages::astral_page_depth(),
        }
    })
}

fn dispatch(current: &App, method: Method, arguments: &Value, callback: AstralCallback) -> Value {
    let text = |index: usize| {
        arguments
            .get(index)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };

    match method {
        Method::Enabled => json!(current.flag("astral", "developer-mode", false)),
        Method::OnMain => {
            if let Some(reply) = adopt_reply(callback) {
                reply(None);
            }

            Value::Null
        }
        Method::Status => status(),
        Method::Routes => route(current, arguments),
        Method::Plugins => lua_host::plugins_json(),
        Method::Reload => {
            lua_host::reload(&text(0));
            Value::Null
        }
        Method::Eval => json!(lua_host::eval(&text(0), &text(1))),
        Method::EvalShapes => json!(lua_host::eval_shapes(&text(0), &text(1))),
        Method::SetEnabled => {
            lua_host::set_enabled(
                &text(0),
                arguments.get(1).and_then(Value::as_bool).unwrap_or(false),
            );
            Value::Null
        }
    }
}

unsafe fn dev_host_call(
    method: *const c_char,
    method_length: usize,
    arguments: *const c_char,
    arguments_length: usize,
    callback: AstralCallback,
) -> AstralRustString {
    let empty = AstralRustString {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    let Some(current) = app() else {
        drop(adopt_reply(callback));
        return empty;
    };

    let name = String::from_utf8_lossy(bytes(method, method_length)).into_owned();
    let parsed: Value =
        serde_json::from_slice(bytes(arguments, arguments_length)).unwrap_or(Value::Null);

    let result = match Method::parse(&name) {
        Some(method) => dispatch(current, method, &parsed, callback),
        None => {
            drop(adopt_reply(callback));
            Value::Null
        }
    };

    if result.is_null() {
        return empty;
    }

    AstralRustString::new(host::json_text(&result).into_bytes())
}

pub fn start(current: &App) {
    crate::app::dev_server::start(
        Some(dev_host_call),
        current.settings_handle(),
        current.version.clone(),
        current.state.clone(),
    );
}

fn host_call(parsed: &Value) -> Value {
    if let Some(recording) = parsed.get("recording").and_then(Value::as_bool) {
        crate::wire::host_log::set_recording(recording);
    }

    if parsed.get("clear").and_then(Value::as_bool) == Some(true) {
        crate::wire::host_log::clear();
    }

    if let Some(after) = parsed.get("after").and_then(Value::as_u64) {
        return response(
            OK,
            json!({ "recording": crate::wire::host_log::recording(), "calls": crate::wire::host_log::since(after) }),
        );
    }

    let Some(method) = parsed.get("method").and_then(Value::as_str) else {
        let filter = parsed
            .get("names")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let names: serde_json::Map<String, Value> = crate::wire::host_names::matching(filter)
            .into_iter()
            .map(|(name, number)| (name, json!(number)))
            .collect();
        return response(OK, json!({ "names": names }));
    };

    let arguments = parsed.get("arguments").cloned().unwrap_or(Value::Null);
    let body = parsed
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if crate::wire::host_send::answers_calls() {
        return answered_host_call(method, &arguments, body);
    }

    match crate::wire::host_send::call_json(method, &arguments, body.as_bytes()) {
        Ok(()) => response(OK, json!({ "sent": method })),
        Err(error) => response(BAD_REQUEST, json!({ "error": error })),
    }
}

const MOST_SHOWN_DATA: usize = 64 << 10;

fn answered_host_call(method: &str, arguments: &Value, body: &str) -> Value {
    let (sender, receiver) = std::sync::mpsc::channel();
    let shows_data = method
        .split_once('.')
        .is_some_and(|(module, _)| !crate::wire::host_taps::is_withheld(module));

    let answered = Box::new(move |answer: Value, data: &[u8]| {
        let mut answered = json!({ "answer": answer, "bytes": data.len() });

        if shows_data {
            let shown = &data[..data.len().min(MOST_SHOWN_DATA)];
            answered["data"] = json!(String::from_utf8_lossy(shown));
        }

        let _ = sender.send(answered);
    });

    if let Err(error) =
        crate::wire::host_send::call_json_with_body(method, arguments, body.as_bytes(), answered)
    {
        return response(BAD_REQUEST, json!({ "error": error }));
    }

    match receiver.recv_timeout(HOST_ANSWER_WAIT) {
        Ok(mut answered) => {
            answered["sent"] = json!(method);
            response(OK, answered)
        }
        Err(_) => response(
            OK,
            json!({ "sent": method, "answer": null, "waited": true }),
        ),
    }
}

fn background_refresh() -> Value {
    match super::background::launch_platform_task() {
        Some(true) => response(OK, json!({ "launched": true })),
        Some(false) => response(
            BAD_REQUEST,
            json!({ "error": "the system refused to launch the background task" }),
        ),
        None => response(
            BAD_REQUEST,
            json!({ "error": "this install has no background task that iOS would launch; use the sideloaded IPA with a signer that keeps the task under the app's bundle ID" }),
        ),
    }
}

const RESET_LOCALE: &str = "reset";

fn locale(parsed: &Value) -> Value {
    let requested = parsed
        .get("locale")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();

    let Some(current) = app() else {
        return response(BAD_REQUEST, json!({ "error": "astral has not started" }));
    };

    let state = std::path::Path::new(&current.state);
    let reset = requested == RESET_LOCALE;

    let saved = if reset {
        crate::support::pseudo_locale::clear_locale_override(state)
    } else {
        crate::support::pseudo_locale::save_locale_override(state, &requested)
    };

    if let Err(error) = saved {
        host::log(&format!(
            "Failed to save the locale override {requested}: {error}"
        ));
    }

    let preferred = if reset {
        current.languages.clone()
    } else {
        vec![requested]
    };

    match crate::support::translations::choose(&preferred) {
        Some(chosen) => {
            super::restart_softly();
            response(
                OK,
                json!({ "locale": chosen, "relaunch": "internal plugins switch on the next launch" }),
            )
        }
        None => response(BAD_REQUEST, json!({ "error": "no locale matches" })),
    }
}

const HOST_ANSWER_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

fn screen(parsed: &Value) -> Value {
    if let Some(keep) = parsed.get("keep").and_then(Value::as_bool) {
        crate::settings::pages::store_value(super::shown_screen::SETTING, json!(keep));
        return response(OK, json!({ "keep": keep }));
    }

    super::shown_screen::tree().map_or_else(
        || {
            response(
                BAD_REQUEST,
                json!({ "error": "the screen is not being kept; run astral dev screen keep and relaunch Discord" }),
            )
        },
        |tree| response(OK, tree),
    )
}

fn open(parsed: &Value) -> Value {
    let link = parsed
        .get("link")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if super::links::open(link) {
        response(OK, json!({ "opened": true }))
    } else {
        response(
            BAD_REQUEST,
            json!({ "error": format!("astral has nothing to open for {link}") }),
        )
    }
}

fn fraction(parsed: &Value, key: &str) -> Option<f64> {
    parsed
        .get(key)
        .and_then(Value::as_f64)
        .filter(|value| (0.0..=1.0).contains(value))
}

fn identify_at(parsed: &Value) -> Value {
    answer_at(parsed, |x, y| super::host::Request::IdentifyAt { x, y })
}

fn tap_at(parsed: &Value, hold: bool) -> Value {
    answer_at(parsed, |x, y| super::host::Request::TapAt { x, y, hold })
}

const MAXIMUM_TYPED_BYTES: usize = 4096;

fn type_text(parsed: &Value) -> Value {
    let text = parsed
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or_default();

    if text.is_empty() || text.len() > MAXIMUM_TYPED_BYTES {
        return response(BAD_REQUEST, json!({ "error": "text is 1 to 4096 bytes" }));
    }

    let typed = super::host::request(super::host::Request::TypeText { text }).flag();

    response(OK, json!({ "typed": typed }))
}

fn answer_at(parsed: &Value, asking: impl Fn(f64, f64) -> super::host::Request<'static>) -> Value {
    let (Some(x), Some(y)) = (fraction(parsed, "x"), fraction(parsed, "y")) else {
        return response(
            BAD_REQUEST,
            json!({ "error": "x and y are fractions of the screen from 0 to 1" }),
        );
    };

    let ticket = super::node_pick::asked();

    if !super::host::request(asking(x, y)).flag() {
        super::node_pick::answered(None);
        return response(
            BAD_REQUEST,
            json!({ "error": "this platform can't look up views by position" }),
        );
    }

    match super::node_pick::wait(ticket) {
        Some(found) => response(OK, found),
        None => response(BAD_REQUEST, json!({ "error": "nothing is drawn there" })),
    }
}

fn press(parsed: &Value) -> Value {
    let identifier = parsed
        .get("identifier")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let after = parsed
        .get("after")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .clamp(0.0, 32.0);
    let wanted = identifier.strip_suffix('*').unwrap_or(identifier);

    if wanted.is_empty() || wanted.len() > 128 || wanted.bytes().any(|byte| byte.is_ascii_control())
    {
        return response(
            BAD_REQUEST,
            json!({ "error": "identifiers are 1 to 128 characters without control characters" }),
        );
    }

    let locate = parsed
        .get("locate")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let count = super::press_outcome::count();

    let ask = || {
        crate::lua::host::platform_flag(crate::lua::host::platform_call::Call::PressNode {
            wanted,
            prefix: identifier.ends_with('*'),
            after,
            label: "",
        })
    };

    let queued = if locate {
        super::press_outcome::locate(ask)
    } else {
        ask()
    };

    let pressed = queued && super::press_outcome::wait(count);
    let point = super::press_outcome::point().filter(|_| locate && pressed);

    response(
        OK,
        match point {
            Some((x, y)) => json!({ "pressed": false, "x": x, "y": y }),
            None => json!({ "pressed": pressed && !locate }),
        },
    )
}

fn frames(on: bool) -> Value {
    let overlay_wanted = crate::settings::pages::stored_value("fps-overlay")
        .and_then(|value| value.as_bool())
        == Some(true);

    if on {
        crate::diagnostics::frame_blame::start();
        super::pages::show_fps_overlay(true);
        return json!({ "recording": true });
    }

    let report = crate::diagnostics::frame_blame::stop();

    if !overlay_wanted {
        super::pages::show_fps_overlay(false);
    }

    report
}
