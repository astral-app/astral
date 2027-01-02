use crate::enums::TextKind;

use crate::enums::{
    Align, BubbleGrouping, InsertNodeType, InsertPosition, Justify, NamePlacement, ReplyPlacement,
    TimePlacement,
};

use crate::host::text_style::{self, Field};
use core::ffi::{c_char, c_int};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::api::{NOREF, Type};
use crate::handle::Lua;

use crate::host::hooks::{
    busy, c_text, deferred, guild_of, message_author, plugins_drawing_in, resolve_channel,
    running_plugins, snowflake, write_raw, write_text,
};

use crate::discord::missing::{Asker, Asking};
use crate::host::arrange;
use crate::host::drawing::Part;
use crate::host::recent_rows::RecentRows;
use crate::host::rules::{PatchRule, Row};
use crate::host::{self as host, NodeInsert, Plugin, drawing};
use crate::support::bridge::AstralRustString;

use crate::wire::abi::{
    AstralMentionDecoration, AstralNameContext, AstralNodePatch, AstralPatchTarget, NAME_TYPING,
};

use crate::wire::code_blocks::AstralCodeBlockContext;

use crate::wire::decorate::{
    AstralDecorationContext, AstralMessageBackgroundContext, AstralMessageBackgroundStyle,
    AstralTag, BubbleSurface, MEDIA_CORNERS_CONCENTRIC, MEDIA_CORNERS_FLUSH, MEDIA_CORNERS_REROUND,
    MEDIA_CORNERS_UNCHANGED,
};

use crate::wire::insert::{
    AstralInsertNode, INSERT_FOLLOW_SURFACE, INSERT_FOLLOW_SURFACE_RADIUS, INSERT_FOLLOW_TEXT,
    INSERT_HSCROLL, INSERT_IMAGE, INSERT_INPUT, INSERT_LOTTIE, INSERT_NATIVE, INSERT_PLAYER,
    INSERT_SLIDER, INSERT_TEXT, INSERT_VIEW, InsertMotion, NativeProps,
};

use crate::wire::message_menu::AstralMenuEntry;
use crate::wire::provenance;
use crate::wire::refresh_scope::{self, Scope};

const INSERT_COLOR: u32 = 1 << 0;
const INSERT_BACKGROUND: u32 = 1 << 1;
const INSERT_RADIUS: u32 = 1 << 2;
const INSERT_PADDING: u32 = 1 << 3;
const INSERT_MARGIN: u32 = 1 << 4;
const INSERT_FONT_SIZE: u32 = 1 << 5;
const INSERT_WIDTH: u32 = 1 << 6;
const INSERT_HEIGHT: u32 = 1 << 7;
const INSERT_ROW: u32 = 1 << 8;
const INSERT_TINT: u32 = 1 << 9;
const INSERT_BOLD: u32 = 1 << 10;
const INSERT_JUSTIFY: u32 = 1 << 11;
const INSERT_FILL: u32 = 1 << 12;
const INSERT_MUTED: u32 = 1 << 13;
const INSERT_FILL_HEIGHT: u32 = 1 << 14;
const INSERT_COVER: u32 = 1 << 16;
const INSERT_FIXED: u32 = 1 << 17;
const INSERT_PULSE: u32 = 1 << 18;
const INSERT_ANIMATED: u32 = 1 << 19;
const INSERT_ABSOLUTE: u32 = 1 << 20;
const INSERT_MOTION: u32 = 1 << 24;
const OVERFLOW_INSERT_PREFIX: &str = "astral.tap.overflow.";
pub const LONG_ACTION_SEPARATOR: char = '|';
const COLON_IN_ACTION: char = '\u{1e}';
const LONGEST_ACTION: usize = 64;
const INSERT_ALIGN: u32 = 1 << 15;
const TAG_PILL: c_int = 0;
const TAG_ORIGINAL_POSTER: c_int = 1;
const TAG_ICON: c_int = 2;
const TAG_TEXT: c_int = 3;
const TAG_BARS: c_int = 4;

fn has_entries(lua: &mut Lua) -> bool {
    lua.push_nil();
    let found = lua.next(-2);

    if found {
        lua.pop(2);
    }

    found
}

fn is_single_node(lua: &mut Lua) -> bool {
    lua.get_field(-1, "type");
    let typed = lua.kind(-1) != Type::Nil;
    lua.pop(1);

    typed || (lua.len(-1) == 0 && has_entries(lua))
}

fn plugin_lua(plugin: *mut Plugin) -> Lua {
    unsafe { Lua::from_raw((*plugin).state()) }
}

fn set_text(lua: &mut Lua, key: &str, value: &str) {
    lua.push_str(value);
    lua.set_field(-2, key);
}

fn set_optional(lua: &mut Lua, key: &str, value: &str) {
    if !value.is_empty() {
        set_text(lua, key, value);
    }
}

fn plugin_icon_uri(plugin: &Plugin, icon: &str) -> Option<String> {
    if icon.len() >= 500 {
        return None;
    }

    if icon.starts_with("res://") || icon.starts_with("https://") {
        return Some(icon.to_owned());
    }

    let requested = std::path::Path::new(icon);

    if icon.is_empty()
        || requested.is_absolute()
        || requested.components().any(|part| part.as_os_str() == "..")
    {
        return None;
    }

    let extension = requested
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();

    if extension != "png" && extension != "webp" {
        return None;
    }

    let full = std::path::Path::new(&plugin.package.directory).join(requested);

    full.is_file().then(|| format!("file://{}", full.display()))
}

pub unsafe fn astral_lua_image_rewrite(
    uri: *const c_char,
    rewritten: *mut c_char,
    capacity: usize,
) -> c_int {
    if uri.is_null() || rewritten.is_null() || capacity == 0 {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy("images", 0);
    };

    let _asking = Asking::begin(Asker::Unknown);
    let mut current = unsafe { c_text(uri) };
    let mut changed = false;

    for plugin in plugins_drawing_in("") {
        for (prefix, reference) in unsafe { &*plugin }.image_rewriters.clone() {
            if !current.starts_with(&prefix) {
                continue;
            }

            let mut lua = plugin_lua(plugin);
            lua.push_reference(reference);
            lua.push_str(&current);

            if !host::call(plugin, 1, 1, "image rewrite") {
                host::draw_failed(plugin);
                break;
            }

            if lua.is_string(-1)
                && super::private_text::may_draw(
                    unsafe { &*plugin },
                    &lua,
                    -1,
                    "astral.ui.image_rewrite",
                )
                && let Some(next) = lua.bytes(-1)
                && !next.is_empty()
                && next.len() < capacity
                && next.starts_with(b"http")
                && !next
                    .iter()
                    .any(|byte| byte.is_ascii_control() || *byte == b' ')
            {
                current = String::from_utf8_lossy(next).into_owned();
                changed = true;
            }

            lua.pop(1);
        }
    }

    if !changed {
        return 0;
    }

    unsafe { write_raw(rewritten, capacity, &current) };

    1
}

fn matched_text(identifier: *const core::ffi::c_char) -> Option<String> {
    if identifier.is_null() {
        return None;
    }

    let raw = unsafe { core::ffi::CStr::from_ptr(identifier) }.to_bytes();
    let start = crate::support::bytes::find(raw, TEXT_MARKER)? + TEXT_MARKER.len();
    let text: Vec<u8> = raw[start..].iter().rev().copied().collect();

    Some(String::from_utf8_lossy(&text).into_owned())
}

const TEXT_MARKER: &[u8] = crate::wire::patch::TEXT_SUFFIX_PREFIX;

fn push_patch_target(
    lua: &mut Lua,
    target: &AstralPatchTarget,
    prefix_length: usize,
    extended: bool,
) {
    let identifier = unsafe { c_text(target.identifier) };
    let kind = unsafe { c_text(target.kind) };

    lua.create_table(0, 6);
    set_text(lua, "id", &identifier);
    set_text(
        lua,
        "key",
        identifier.get(prefix_length..).unwrap_or_default(),
    );
    set_text(lua, "type", &kind);
    lua.set_snowflake_field("message_id", target.message_id);
    lua.set_target_author(target);
    lua.set_target_channel(target);

    if let Some(text) = matched_text(target.identifier) {
        set_text(lua, "text", &text);
    }

    if !extended {
        return;
    }

    if !target.parent.is_null() {
        set_text(lua, "parent_id", &unsafe { c_text(target.parent) });
    }

    if target.node != 0 {
        lua.push_integer(i64::from(target.node));
        lua.set_field(-2, "node");
    }

    if target.checked >= 0 {
        lua.push_bool(target.checked != 0);
        lua.set_field(-2, "checked");
    }

    if !target.label.is_null() {
        set_text(lua, "label", &unsafe { c_text(target.label) });
    }
}

pub unsafe fn astral_lua_patch_node(
    target: *const AstralPatchTarget,
    patch: *mut AstralNodePatch,
) -> c_int {
    let (Some(target), Some(patch)) = (unsafe { target.as_ref() }, unsafe { patch.as_mut() })
    else {
        return 0;
    };

    if target.identifier.is_null() || target.kind.is_null() {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy("patches", -1);
    };

    let identifier = unsafe { c_text(target.identifier) };
    let _asking = Asking::begin(Asker::element(target.message_id, &identifier));
    let kind = unsafe { c_text(target.kind) };
    let mut owners = crate::host::conflicts::PatchOwners::default();
    provenance::forget(target.node);

    if crate::host::theme_elements::apply(&identifier, &kind, patch) {
        provenance::claim_patch(
            target.node,
            crate::host::theme_elements::THEME_OWNER,
            &identifier,
            0,
        );
    }

    let channel = if target.channel_id == 0 {
        crate::wire::ids::current_channel()
    } else {
        target.channel_id
    };

    for plugin in running_plugins() {
        if !crate::host::scopes::allows_channel(unsafe { (*plugin).identifier() }, channel) {
            continue;
        }

        let patches: Vec<(usize, c_int, Option<Arc<PatchRule>>)> = unsafe { &*plugin }
            .node_patches
            .iter()
            .filter(|entry| entry.covers(&identifier, &kind))
            .inspect(|entry| {
                if let Some(event) = &entry.event {
                    patch.fields |= crate::wire::abi::PATCH_EVENTS;
                    patch.events |= event.bit;
                }
            })
            .filter(|entry| entry.event.is_none())
            .map(|entry| (entry.prefix.len(), entry.reference, entry.rule.clone()))
            .collect();

        for (prefix_length, reference, rule) in patches {
            if !unsafe { (*plugin).running() } {
                break;
            }

            if reference == crate::api::NOREF {
                let before = crate::host::conflicts::PatchOwners::snapshot(patch);

                let row = Row {
                    key: identifier.get(prefix_length..).unwrap_or_default(),
                    replies_to_me: false,
                };

                let changed = match &rule {
                    Some(rule) => rule.apply(&row, patch),
                    None => {
                        patch.fields |= crate::wire::abi::PATCH_HIDDEN;
                        true
                    }
                };

                if !changed {
                    continue;
                }

                owners.note(
                    &before,
                    patch,
                    unsafe { (*plugin).identifier() },
                    &identifier,
                );
                provenance::claim_patch(
                    target.node,
                    unsafe { (*plugin).identifier() },
                    &identifier,
                    0,
                );
                continue;
            }

            if host::boundary::tripped(plugin, reference) {
                continue;
            }

            let mut lua = plugin_lua(plugin);
            let top = lua.top();
            lua.push_reference(reference);
            push_patch_target(&mut lua, target, prefix_length, true);

            if !host::boundary::draw(plugin, reference, 1, Part::NodePatch) {
                lua.set_top(top);
                host::draw_failed(plugin);
                break;
            }

            if lua.is_table(-1) {
                let before = crate::host::conflicts::PatchOwners::snapshot(patch);
                lua.read_node_patch(unsafe { &*plugin }, patch);
                owners.note(
                    &before,
                    patch,
                    unsafe { (*plugin).identifier() },
                    &identifier,
                );
                provenance::claim_patch(
                    target.node,
                    unsafe { (*plugin).identifier() },
                    &identifier,
                    host::text_origins::of_top(&mut lua).id(),
                );
            }

            lua.set_top(top);
        }
    }

    c_int::from(patch.fields != 0)
}

fn copy_field(lua: &mut Lua, field: &str, out: &mut [c_char]) {
    if let Some(text) = field_text(lua, field) {
        write_text(out, &text);
    }
}

fn field_text(lua: &mut Lua, field: &str) -> Option<String> {
    lua.get_field(-1, field);
    let value = lua.is_string(-1).then(|| lua.text(-1).unwrap_or_default());
    lua.pop(1);

    value
}

/// The address in a field, or nothing when it would carry private text to an unnamed host.
fn field_address(plugin: &Plugin, lua: &mut Lua, field: &str, call: &str) -> Option<String> {
    lua.get_field(-1, field);
    let allowed = lua.is_string(-1) && super::private_text::may_draw(plugin, lua, -1, call);
    let value = allowed.then(|| lua.text(-1).unwrap_or_default());
    lua.pop(1);

    value
}

fn field_flag(lua: &mut Lua, field: &str) -> bool {
    lua.get_field(-1, field);
    let flag = lua.to_bool(-1);
    lua.pop(1);

    flag
}

fn field_integer(lua: &mut Lua, field: &str) -> Option<u32> {
    lua.get_field(-1, field);
    let value = lua.is_integer(-1).then(|| lua.to_integer(-1) as u32);
    lua.pop(1);

    value
}

fn c_string_length(text: &[c_char]) -> usize {
    text.iter()
        .position(|byte| *byte == 0)
        .unwrap_or(text.len())
}

fn read_insert_style(lua: &mut Lua, node: &mut AstralInsertNode) {
    if let Some(color) = lua.node_color("color") {
        node.color = color;
        node.fields |= if node.kind == INSERT_IMAGE {
            INSERT_TINT
        } else {
            INSERT_COLOR
        };
    } else if field_text(lua, "color").as_deref() == Some("text") {
        node.fields |= INSERT_FOLLOW_TEXT;
    }

    if let Some(background) = lua.node_color("background") {
        node.background = background;
        node.fields |= INSERT_BACKGROUND;
    } else if field_text(lua, "background").as_deref() == Some("surface") {
        node.fields |= INSERT_FOLLOW_SURFACE;
    }

    if let Some(radius) = lua.node_number("radius", 0.0, 64.0) {
        node.radius = radius;
        node.fields |= INSERT_RADIUS;
    } else if field_text(lua, "radius").as_deref() == Some("surface") {
        node.fields |= INSERT_FOLLOW_SURFACE_RADIUS;
    }

    if let Some(padding) = lua.node_quad("padding") {
        node.padding = padding;
        node.fields |= INSERT_PADDING;
    }

    if let Some(margin) = lua.node_quad("margin") {
        node.margin = margin;
        node.fields |= INSERT_MARGIN;
    }

    if let Some(size) = lua.node_number("size", 6.0, 48.0) {
        node.font_size = size;
        node.fields |= INSERT_FONT_SIZE;
    }

    if let Some(width) = lua.node_number("width", 0.0, 1000.0) {
        node.width = width;
        node.fields |= INSERT_WIDTH;
    }

    if let Some(height) = lua.node_number("height", 0.0, 1000.0) {
        node.height = height;
        node.fields |= INSERT_HEIGHT;
    }

    if field_flag(lua, "row") {
        node.fields |= INSERT_ROW;
    }

    if field_flag(lua, "fill") {
        node.fields |= INSERT_FILL;
        node.fields &= !INSERT_WIDTH;
    }

    if field_flag(lua, "fill_height") {
        node.fields |= INSERT_FILL_HEIGHT;
        node.fields &= !INSERT_HEIGHT;
    }

    if node.kind == INSERT_PLAYER && field_flag(lua, "muted") {
        node.fields |= INSERT_MUTED;
    }

    if node.kind == INSERT_IMAGE && field_flag(lua, "cover") {
        node.fields |= INSERT_COVER;
    }

    if node.kind == INSERT_IMAGE && field_flag(lua, "animated") {
        node.fields |= INSERT_ANIMATED;
    }

    if field_flag(lua, "absolute") {
        node.fields |= INSERT_ABSOLUTE;
    }

    if field_flag(lua, "fixed") {
        node.fields |= INSERT_FIXED;
    }

    if let Some(justify) = field_text(lua, "justify")
        .as_deref()
        .and_then(Justify::parse)
    {
        node.justify = justify;
        node.fields |= INSERT_JUSTIFY;
    }

    if let Some(align) = field_text(lua, "align").as_deref().and_then(Align::parse) {
        node.align = align;
        node.fields |= INSERT_ALIGN;
    }

    if field_flag(lua, "bold") {
        node.fields |= INSERT_BOLD;
    }

    if let Some(weight) = lua.node_number("weight", 100.0, 900.0) {
        node.font_weight = (weight / 100.0).round() * 100.0;
        node.fields |= INSERT_BOLD;
    }

    if let Some(period) = lua.node_number("pulse", 200.0, 10_000.0) {
        node.pulse_ms = period;
        node.pulse_delay_ms = lua.node_number("pulse_delay", 0.0, 10_000.0).unwrap_or(0.0);
        node.fields |= INSERT_PULSE;
    }

    read_motion(lua, node);
}

fn read_motion(lua: &mut Lua, node: &mut AstralInsertNode) {
    lua.get_field(-1, "animate");

    if lua.is_table(-1) {
        let rest = InsertMotion::REST;

        node.motion = InsertMotion {
            opacity: lua.node_number("opacity", 0.0, 1.0).unwrap_or(rest.opacity),
            x: lua.node_number("x", -2000.0, 2000.0).unwrap_or(rest.x),
            y: lua.node_number("y", -2000.0, 2000.0).unwrap_or(rest.y),
            scale: lua.node_number("scale", 0.0, 4.0).unwrap_or(rest.scale),
            duration_ms: lua
                .node_number("duration", 50.0, 10_000.0)
                .unwrap_or(rest.duration_ms),
            delay_ms: lua
                .node_number("delay", 0.0, 10_000.0)
                .unwrap_or(rest.delay_ms),
            spring: field_text(lua, "curve").as_deref() == Some("spring"),
            looping: field_flag(lua, "loop"),
        };

        node.fields |= INSERT_MOTION;
    }

    lua.pop(1);
}

static NATIVE_PROBLEMS: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());

fn note_native_problem(plugin: &Plugin, kind: &str, problem: &str) {
    let is_new = NATIVE_PROBLEMS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert((plugin.identifier().to_owned(), format!("{kind}: {problem}")));

    if is_new {
        let line = format!(
            "{}: the {kind} view lacks props: {problem}",
            plugin.identifier()
        );
        crate::support::log::log(crate::support::log::INFO, "plugin", &line);
        host::developer_log(&line);
    }
}

/// The named properties in the table on top of the stack.
pub fn read_props(plugin: &Plugin, lua: &mut Lua, call: &str) -> Option<serde_json::Value> {
    if !lua.is_table(-1) {
        return None;
    }

    let mut props = lua.to_json(-1, 0).filter(serde_json::Value::is_object)?;
    super::private_text::keep_drawable(plugin, lua, &mut props, call);

    Some(props)
}

fn read_native(plugin: &Plugin, lua: &mut Lua, node: &mut AstralInsertNode) -> bool {
    let Some(kind) =
        field_text(lua, "kind").filter(|kind| crate::wire::insert::is_native_kind(kind))
    else {
        return false;
    };

    write_text(&mut node.native_kind, &kind);
    lua.get_field(-1, "props");

    let props = read_props(plugin, lua, "native props");
    lua.set_top(-2);

    if let Some(props) = props {
        match NativeProps::new(props) {
            Ok(props) => {
                if !props.dropped().is_empty() {
                    let names = props.dropped().join(", ");
                    note_native_problem(plugin, &kind, &format!("{names} nested too deeply"));
                }

                node.native_props = Some(Arc::new(props));
            }
            Err(problem) => note_native_problem(plugin, &kind, &problem),
        }
    }

    true
}

struct InsertContext<'a> {
    plugin: &'a Plugin,
    identifier: u64,
    press: c_int,
    key: &'a str,
    groups: &'a core::cell::RefCell<Vec<InsertGroup>>,
}

struct InsertGroup {
    name: String,
    member: usize,
    style: Option<AstralInsertNode>,
    frame: Option<AstralInsertNode>,
}

const MAX_GROUP_NAME: usize = 32;

fn read_group(lua: &mut Lua, member: usize) -> Option<InsertGroup> {
    let name =
        field_text(lua, "group").filter(|name| !name.is_empty() && name.len() <= MAX_GROUP_NAME)?;
    let style = read_group_view(lua, "group_style");
    let frame = read_group_view(lua, "group_frame");

    Some(InsertGroup {
        name,
        member,
        style,
        frame,
    })
}

fn read_group_view(lua: &mut Lua, field: &str) -> Option<AstralInsertNode> {
    lua.get_field(-1, field);

    let view = lua.is_table(-1).then(|| {
        let mut view = AstralInsertNode::empty();
        view.kind = INSERT_VIEW;
        read_insert_style(lua, &mut view);
        view
    });

    lua.pop(1);

    view
}

fn group_frame(groups: &[InsertGroup], name: &str) -> Option<AstralInsertNode> {
    let mut frame = groups
        .iter()
        .filter(|group| group.name == name)
        .find_map(|group| group.frame.clone())?;
    frame.parent = -1;

    Some(frame)
}

fn prepend(
    nodes: &mut [AstralInsertNode],
    count: usize,
    groups: &mut [InsertGroup],
    node: AstralInsertNode,
) {
    nodes[..=count].rotate_right(1);
    nodes[0] = node;

    for node in &mut nodes[1..=count] {
        if node.parent >= 0 {
            node.parent += 1;
        }
    }

    for group in groups {
        group.member += 1;
    }
}

fn group_container(groups: &[InsertGroup], name: &str) -> AstralInsertNode {
    let mut container = groups
        .iter()
        .filter(|group| group.name == name)
        .find_map(|group| group.style.clone())
        .unwrap_or_else(|| {
            let mut plain = AstralInsertNode::empty();
            plain.kind = INSERT_VIEW;
            plain.fields = INSERT_ROW;
            plain
        });
    container.parent = -1;

    container
}

fn wrap_groups(
    nodes: &mut [AstralInsertNode],
    mut count: usize,
    mut groups: Vec<InsertGroup>,
) -> usize {
    let mut names: Vec<String> = Vec::new();

    for group in &groups {
        if !names.contains(&group.name) {
            names.push(group.name.clone());
        }
    }

    for name in names.iter().rev() {
        if count >= nodes.len() {
            break;
        }

        let container = group_container(&groups, name);
        prepend(nodes, count, &mut groups, container);

        for group in groups.iter().filter(|group| &group.name == name) {
            nodes[group.member].parent = 0;
        }

        count += 1;

        if let Some(frame) = group_frame(&groups, name)
            && count < nodes.len()
        {
            prepend(nodes, count, &mut groups, frame);
            nodes[1].parent = 0;
            count += 1;
        }
    }

    count
}

fn read_insert_node(
    lua: &mut Lua,
    context: &InsertContext,
    nodes: &mut [AstralInsertNode],
    count: &mut usize,
    parent: c_int,
    parent_absolute: bool,
) {
    if !lua.is_table(-1) || *count >= nodes.len() {
        return;
    }

    let place = provenance::is_on()
        .then(|| crate::origins::offset_of(lua, -1))
        .flatten();
    let node = &mut nodes[*count];
    *node = AstralInsertNode::empty();
    node.owner = provenance::owner_number(
        context.plugin.identifier(),
        place,
        host::text_origins::of_top(lua).id(),
    );

    node.kind = match field_text(lua, "type")
        .as_deref()
        .and_then(InsertNodeType::parse)
    {
        Some(InsertNodeType::Text) => INSERT_TEXT,
        Some(InsertNodeType::Image) => INSERT_IMAGE,
        Some(InsertNodeType::Player) => INSERT_PLAYER,
        Some(InsertNodeType::Lottie) => INSERT_LOTTIE,
        Some(InsertNodeType::Hscroll) => INSERT_HSCROLL,
        Some(InsertNodeType::Slider) => INSERT_SLIDER,
        Some(InsertNodeType::Native) => INSERT_NATIVE,
        Some(InsertNodeType::Input) => INSERT_INPUT,
        Some(InsertNodeType::View) | None => INSERT_VIEW,
    };

    node.parent = parent;
    copy_field(lua, "text", &mut node.text);
    copy_field(lua, "label", &mut node.label);

    if let Some(icon) = field_address(context.plugin, lua, "icon", "astral.ui.insert")
        .filter(|icon| !icon.is_empty() && icon.len() < 256)
        && let Some(uri) =
            plugin_icon_uri(context.plugin, &icon).filter(|uri| uri.len() < node.uri.len())
    {
        write_text(&mut node.uri, &uri);
    }

    if (node.kind == INSERT_PLAYER || node.kind == INSERT_LOTTIE)
        && let Some(video) =
            field_address(context.plugin, lua, "uri", "astral.ui.insert").filter(|video| {
                video.len() < 256
                    && (video.starts_with("content://") || video.starts_with("https://"))
            })
    {
        write_text(&mut node.uri, &video);
    }

    if node.kind == INSERT_NATIVE && !read_native(context.plugin, lua, node) {
        node.kind = INSERT_VIEW;
    }

    if node.kind == INSERT_INPUT {
        copy_field(lua, "placeholder", &mut node.placeholder);
    }

    if node.kind == INSERT_SLIDER {
        node.value = lua.node_number("value", 0.0, 1.0).unwrap_or(0.0);
        node.steps = lua
            .node_number("steps", 1.0, 1000.0)
            .map_or(0, |steps| steps.round() as i32);
    }

    read_insert_style(lua, node);
    let grouped = parent < 0
        && match read_group(lua, *count) {
            Some(group) => {
                context.groups.borrow_mut().push(group);
                true
            }
            None => false,
        };
    let absolute = parent_absolute || grouped || node.fields & INSERT_ABSOLUTE != 0;

    if let Some(action) = node_actions(lua)
        && context.press != NOREF
    {
        let prefix = if node.kind == INSERT_SLIDER {
            super::INSERTED_SLIDER_PREFIX
        } else if node.kind == INSERT_INPUT {
            super::INSERTED_INPUT_PREFIX
        } else if asks_for_touches(lua, node, "touch") {
            super::INSERTED_TOUCH_PREFIX
        } else if asks_for_touches(lua, node, "watch") {
            super::INSERTED_WATCH_PREFIX
        } else if absolute {
            OVERFLOW_INSERT_PREFIX
        } else {
            "astral.tap."
        };

        write_text(
            &mut node.tap,
            &format!("{prefix}{}:{action}:{}", context.identifier, context.key),
        );

        if c_string_length(&node.tap) >= node.tap.len() - 1 {
            host::developer_log(&format!(
                "astral.ui.insert: the actions of a node are too long together, so it ignores taps: {action}"
            ));
            node.tap[0] = 0;
        }
    }

    if node.kind == INSERT_INPUT {
        keep_typed_text(node);
    }

    let index = *count as c_int;
    *count += 1;
    lua.get_field(-1, "children");

    if lua.is_table(-1) {
        let children = lua.len(-1);
        let mut child = 1;

        while child <= children && *count < nodes.len() {
            lua.raw_get_index(-1, child);
            read_insert_node(lua, context, nodes, count, index, absolute);
            lua.pop(1);
            child += 1;
        }
    }

    lua.pop(1);
}

fn asks_for_touches(lua: &mut Lua, node: &AstralInsertNode, field: &str) -> bool {
    let asks = node.kind == INSERT_VIEW && field_flag(lua, field);

    if asks {
        TOUCH_AREAS.store(true, Ordering::Relaxed);
    }

    asks
}

/// Whether an addon has drawn a node that asks for touches.
pub fn has_touch_areas() -> bool {
    TOUCH_AREAS.load(Ordering::Relaxed)
}

struct MatchingInsert {
    plugin: *mut Plugin,
    registration: u64,
    prefix_length: usize,
    build: c_int,
    press: c_int,
    arranged: Option<String>,
}

struct MenuRow {
    plugin: *mut Plugin,
    identifier: String,
    label: String,
    icon: String,
    danger: bool,
    before_delete: bool,
    when: c_int,
    id: String,
}

pub unsafe fn astral_lua_insert_nodes(
    target: *const AstralPatchTarget,
    nodes: *mut AstralInsertNode,
    capacity: usize,
    at_start: *mut c_int,
) -> c_int {
    let Some(target) = (unsafe { target.as_ref() }) else {
        return 0;
    };

    if target.identifier.is_null() || target.kind.is_null() || nodes.is_null() || at_start.is_null()
    {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy("inserts", -1);
    };

    let nodes = unsafe { core::slice::from_raw_parts_mut(nodes, capacity) };
    let identifier = unsafe { c_text(target.identifier) };
    let _asking = Asking::begin(Asker::element(target.message_id, &identifier));
    let kind = unsafe { c_text(target.kind) };
    let mut count = 0;
    let groups = core::cell::RefCell::new(Vec::new());

    let matching: Vec<MatchingInsert> = plugins_drawing_in(&snowflake(target.channel_id))
        .into_iter()
        .flat_map(|plugin| {
            let owner = unsafe { &*plugin };

            owner
                .node_inserts
                .iter()
                .filter(|entry: &&NodeInsert| {
                    identifier.starts_with(&entry.prefix)
                        && (entry.kind.is_empty() || entry.kind == kind)
                })
                .map(|entry| MatchingInsert {
                    plugin,
                    registration: entry.identifier,
                    prefix_length: entry.prefix.len(),
                    build: entry.build,
                    press: entry.press,
                    arranged: (!entry.arrange.is_empty())
                        .then(|| arrange::item_id(owner, &entry.arrange)),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let order = arrange::order(arrange::COMPOSER);
    let matching = arrange::arranged(matching, &order, |entry| entry.arranged.clone());
    let stock_rank = arrange::stock_composer_rank(&order, &identifier);
    let mut leading = 0;

    {
        for MatchingInsert {
            plugin,
            registration,
            prefix_length,
            build,
            press,
            arranged,
        } in matching
        {
            let before_stock = stock_rank.is_some_and(|stock| {
                arranged
                    .as_deref()
                    .and_then(|id| arrange::rank(&order, id))
                    .is_some_and(|rank| rank < stock)
            });
            let count_before = count;

            if !unsafe { (*plugin).running() } {
                continue;
            }

            if host::boundary::tripped(plugin, build) {
                continue;
            }

            let mut lua = plugin_lua(plugin);
            let top = lua.top();
            lua.push_reference(build);
            push_patch_target(&mut lua, target, prefix_length, true);

            if !host::boundary::draw(plugin, build, 1, Part::NodeInsert) {
                lua.set_top(top);
                host::draw_failed(plugin);
                continue;
            }

            let key = identifier
                .get(prefix_length..)
                .unwrap_or_default()
                .to_owned();

            if lua.is_table(-1) {
                if field_text(&mut lua, "position")
                    .as_deref()
                    .and_then(InsertPosition::parse)
                    == Some(InsertPosition::Start)
                {
                    unsafe { *at_start = 1 };
                }

                let single = is_single_node(&mut lua);

                let context = InsertContext {
                    plugin: unsafe { &*plugin },
                    identifier: registration,
                    press,
                    key: &key,
                    groups: &groups,
                };

                if single {
                    read_insert_node(&mut lua, &context, nodes, &mut count, -1, false);
                } else {
                    let items = lua.len(-1);
                    let mut item = 1;

                    while item <= items && count < nodes.len() {
                        lua.raw_get_index(-1, item);
                        read_insert_node(&mut lua, &context, nodes, &mut count, -1, false);
                        lua.pop(1);
                        item += 1;
                    }
                }
            }

            lua.set_top(top);

            if before_stock {
                leading += nodes[count_before..count]
                    .iter()
                    .filter(|node| node.parent < 0)
                    .count();
            }
        }
    }

    if leading > 0 && unsafe { *at_start } == 0 {
        unsafe { *at_start = crate::wire::insert::LEADING_OFFSET + leading as c_int };
    }

    let groups = groups.into_inner();

    if !groups.is_empty() {
        count = wrap_groups(nodes, count, groups);
    }

    count as c_int
}

pub const CODE_PREFIX: &str = "code:";

pub(crate) fn tap_actions(tree: &mut Value, identifier: u64, key: &str) {
    match tree {
        Value::Array(nodes) => nodes
            .iter_mut()
            .for_each(|node| tap_actions(node, identifier, key)),
        Value::Object(node) => {
            let kind = node.get("type").and_then(Value::as_str).unwrap_or_default();
            let prefix = match kind {
                "input" => super::INSERTED_INPUT_PREFIX,
                _ if node.get("touch") == Some(&Value::Bool(true)) => {
                    TOUCH_AREAS.store(true, Ordering::Relaxed);
                    super::INSERTED_TOUCH_PREFIX
                }
                _ if node.get("watch") == Some(&Value::Bool(true)) => {
                    TOUCH_AREAS.store(true, Ordering::Relaxed);
                    super::INSERTED_WATCH_PREFIX
                }
                _ => "astral.tap.",
            };
            let second = if kind == "input" {
                "change_action"
            } else {
                "long_action"
            };
            let actions = ["action", second, "drag_action"]
                .map(|field| tree_action(node.remove(field).as_ref()));

            if let Some(last) = actions.iter().rposition(|action| !action.is_empty()) {
                let actions = actions[..=last].join(&LONG_ACTION_SEPARATOR.to_string());
                node.insert(
                    "tap".into(),
                    json!(format!("{prefix}{identifier}:{actions}:{key}")),
                );
            }

            let scrolled = tree_action(node.remove("scroll_action").as_ref());

            if !scrolled.is_empty() {
                let prefix = super::INSERTED_SCROLL_PREFIX;
                node.insert(
                    "scrolled".into(),
                    json!(format!("{prefix}{identifier}:{scrolled}:{key}")),
                );
            }

            if let Some(children) = node.get_mut("children") {
                tap_actions(children, identifier, key);
            }
        }
        _ => {}
    }
}

fn tree_action(action: Option<&Value>) -> String {
    action
        .and_then(Value::as_str)
        .filter(|action| {
            action.len() < LONGEST_ACTION
                && !action.contains([LONG_ACTION_SEPARATOR, COLON_IN_ACTION])
        })
        .unwrap_or_default()
        .replace(':', &COLON_IN_ACTION.to_string())
}

fn push_code_target(
    lua: &mut Lua,
    key: &str,
    message: &str,
    channel: &str,
    index: i64,
    code: &str,
) {
    lua.create_table(0, 7);
    set_text(lua, "id", &format!("{CODE_PREFIX}{key}"));
    set_text(lua, "key", key);
    set_text(lua, "type", "code");
    set_text(lua, "message_id", message);
    set_optional(lua, "channel_id", channel);
    lua.push_integer(index);
    lua.set_field(-2, "index");
    set_text(lua, "code", code);
}

pub unsafe fn astral_lua_code_block(
    context: *const AstralCodeBlockContext,
    card: *mut AstralRustString,
) -> c_int {
    let (Some(context), Some(card)) = (unsafe { context.as_ref() }, unsafe { card.as_mut() })
    else {
        return 0;
    };

    let Some(_held) = host::try_lock() else {
        return busy("code blocks", -1);
    };

    let _asking = Asking::begin(Asker::row(context.message_id, 0));
    let message = snowflake(context.message_id);
    let channel = snowflake(context.channel_id);
    let code = String::from_utf8_lossy(crate::support::bridge::bytes(
        context.code,
        context.code_length,
    ))
    .into_owned();
    let key = format!("{message}.{}", context.index);
    let target = format!("{CODE_PREFIX}{key}");

    for plugin in plugins_drawing_in(&channel) {
        let inserts: Vec<(u64, c_int)> = unsafe { &*plugin }
            .node_inserts
            .iter()
            .filter(|entry| {
                entry.prefix.starts_with(CODE_PREFIX) && target.starts_with(&entry.prefix)
            })
            .map(|entry| (entry.identifier, entry.build))
            .collect();

        for (identifier, build) in inserts {
            let mut lua = plugin_lua(plugin);
            let top = lua.top();
            lua.push_reference(build);
            push_code_target(
                &mut lua,
                &key,
                &message,
                &channel,
                i64::from(context.index),
                &code,
            );

            if !host::call(plugin, 1, 1, "code block insert") {
                lua.set_top(top);
                host::draw_failed(plugin);
                return 0;
            }

            let built = if lua.is_table(-1) {
                lua.to_json(-1, 0)
                    .filter(|tree| tree.is_object() || tree.is_array())
            } else {
                None
            };

            lua.set_top(top);
            let Some(mut tree) = built else { continue };
            tap_actions(&mut tree, identifier, &key);
            let codes = &mut host::host().code_block_code;

            if codes.len() > 256 {
                codes.clear();
            }

            codes.insert(key.clone(), code.clone());
            *card = AstralRustString::new(tree.to_string().into_bytes());
            return 1;
        }
    }

    0
}

pub unsafe fn astral_lua_message_background(
    context: *const AstralMessageBackgroundContext,
    style: *mut AstralMessageBackgroundStyle,
) -> c_int {
    let (Some(context), Some(style)) = (unsafe { context.as_ref() }, unsafe { style.as_mut() })
    else {
        return 0;
    };

    let Some(_held) = host::try_lock() else {
        return busy("message backgrounds", -1);
    };

    let _asking = Asking::begin(Asker::row(context.message_id, context.user_id));

    if !running_plugins()
        .into_iter()
        .any(|plugin| unsafe { !(*plugin).message_background_decorators.is_empty() })
    {
        return 0;
    }

    if let Some((result, remembered)) = remembered_background(context) {
        *style = remembered;
        return result;
    }

    let result = computed_background(context, style);
    remember_background(context, result, *style);
    result
}

fn computed_background(
    context: &AstralMessageBackgroundContext,
    style: &mut AstralMessageBackgroundStyle,
) -> c_int {
    let message = snowflake(context.message_id);
    let channel = snowflake(context.channel_id);
    let mut user = snowflake(context.user_id);

    if user.is_empty() {
        let resolved = if channel.is_empty() {
            resolve_channel(0, &message)
        } else {
            channel.clone()
        };

        user = message_author(&resolved, &message);
    }

    for plugin in plugins_drawing_in(&channel) {
        let decorators = unsafe { &*plugin }.message_background_decorators.clone();

        for reference in decorators {
            let mut lua = plugin_lua(plugin);
            let top = lua.top();
            lua.push_reference(reference);
            lua.create_table(0, 3);
            set_optional(&mut lua, "message_id", &message);
            set_optional(&mut lua, "author_id", &user);
            set_optional(&mut lua, "channel_id", &channel);

            if drawing::call(plugin, reference, 1, Part::MessageBackground) == host::Stage::Failed {
                lua.set_top(top);
                host::draw_failed(plugin);
                break;
            }

            let mut found = false;

            if lua.is_table(-1) {
                let color = lua.node_color("color");
                lua.get_field(-1, "radius");

                let radius = if lua.is_number(-1) {
                    lua.to_number(-1)
                } else {
                    -1.0
                };

                lua.pop(1);
                let bubble = field_flag(&mut lua, "bubble");
                let name_inside = field_text(&mut lua, "name")
                    .as_deref()
                    .and_then(NamePlacement::parse)
                    == Some(NamePlacement::Inside);
                let time = field_text(&mut lua, "time")
                    .as_deref()
                    .and_then(TimePlacement::parse)
                    .unwrap_or_default();
                let reply = field_text(&mut lua, "reply")
                    .as_deref()
                    .and_then(ReplyPlacement::parse)
                    .unwrap_or_default();
                let grouping = field_text(&mut lua, "grouping")
                    .as_deref()
                    .and_then(BubbleGrouping::parse)
                    .unwrap_or_default();

                if let Some(color) = color
                    && radius.is_finite()
                    && (0.0..=32.0).contains(&radius)
                {
                    style.color = color;
                    style.radius = radius;
                    style.bubble = c_int::from(bubble);
                    style.reply = reply;
                    style.name_inside = c_int::from(name_inside);
                    style.time = time;
                    style.grouping = grouping;
                    style.padding_x = lua.node_number("padding_x", 0.0, 32.0).unwrap_or(0.0);
                    style.padding_y = lua.node_number("padding_y", 0.0, 32.0).unwrap_or(0.0);
                    style.surface = bubble_surface(&mut lua);
                    found = true;
                }
            }

            lua.set_top(top);

            if found {
                return 1;
            }
        }

        if unsafe { (*plugin).failed } {
            host::draw_failed(plugin);
        }
    }

    0
}

fn bubble_surface(lua: &mut Lua) -> BubbleSurface {
    let media_corners = match field_text(lua, "media_corners").as_deref() {
        Some("concentric") => MEDIA_CORNERS_CONCENTRIC,
        Some("flush") => MEDIA_CORNERS_FLUSH,
        Some("reround") => MEDIA_CORNERS_REROUND,
        _ => MEDIA_CORNERS_UNCHANGED,
    };

    let border_width = lua.node_number("border_width", 0.0, 8.0).unwrap_or(0.0);

    BubbleSurface {
        blur: lua.node_number("blur", 0.0, 64.0).unwrap_or(0.0),
        circular: c_int::from(field_text(lua, "corner_curve").as_deref() == Some("circular")),
        media_corners,
        round_outer: c_int::from(field_flag(lua, "round_outer")),
        group_spacing: lua.node_number("group_spacing", 0.0, 32.0).unwrap_or(-1.0),
        group_gap: lua.node_number("group_gap", 0.0, 64.0).unwrap_or(-1.0),
        roomy: c_int::from(field_flag(lua, "roomy")),
        border_color: lua.node_color("border_color").unwrap_or(0),
        border_width,
    }
}

fn typing_style(channel: &str, text: &str) -> Option<text_style::TextStyle> {
    if !text_style::wanted() {
        return None;
    }

    let guild = guild_of(channel).unwrap_or_default();

    let named = if guild.is_empty() {
        crate::discord::cache::dm_recipient_named(channel, text)
    } else {
        crate::discord::cache::member_named(&guild, text)
    };

    let user = named.unwrap_or_default();
    let fields = [
        ("text", Field::Text(text)),
        ("user_id", Field::Text(&user)),
        ("channel_id", Field::Text(channel)),
        ("guild_id", Field::Text(&guild)),
    ];

    text_style::style(TextKind::Typing, &fields)
}

fn still_typing_dots_later(channel: String, text: String) {
    crate::support::executor::spawn(move || {
        let _held = host::lock();

        if typing_style(&channel, &text).is_some_and(|style| style.still) {
            crate::wire::names::still_typing_dots();
        }
    });
}

pub unsafe fn astral_lua_typing(
    context: *const AstralNameContext,
    decoration: *mut AstralMentionDecoration,
) -> c_int {
    let (Some(context), Some(decoration)) =
        (unsafe { context.as_ref() }, unsafe { decoration.as_mut() })
    else {
        return 0;
    };

    let channel = snowflake(context.channel_id);
    let text = unsafe { c_text(context.text) };

    let Some(_held) = host::try_lock() else {
        still_typing_dots_later(channel, text);
        return busy("typing", 0);
    };

    let Some(style) = typing_style(&channel, &text) else {
        return 0;
    };

    decoration.still = c_int::from(style.still);

    if let Some((image, round)) = style.image.zip(style.round)
        && image.starts_with("https://")
    {
        write_text(&mut decoration.image, &image);
        decoration.round = c_int::from(round);
    }

    c_int::from(style.still || !decoration.image().is_empty())
}

pub unsafe fn astral_lua_name_color(context: *const AstralNameContext, color: *mut u32) -> c_int {
    let Some(context) = (unsafe { context.as_ref() }) else {
        return 0;
    };

    let Some(_held) = host::try_lock() else {
        return busy("name colours", 0);
    };

    let _asking = Asking::begin(Asker::row(0, context.user_id));

    if !text_style::wanted() {
        return 0;
    }

    let channel = snowflake(context.channel_id);

    let Some(guild) = guild_of(&channel) else {
        return 0;
    };

    let text = unsafe { c_text(context.text) };
    let mut user = snowflake(context.user_id);

    if user.is_empty() && context.kind == NAME_TYPING {
        let Some(named) = crate::discord::cache::member_named(&guild, &text) else {
            return 0;
        };

        user = named;
    }

    let within = unsafe { c_text(context.within) };
    let fields = [
        ("text", Field::Text(&text)),
        ("user_id", Field::Text(&user)),
        ("channel_id", Field::Text(&channel)),
        ("guild_id", Field::Text(&guild)),
        ("within", Field::Text(&within)),
        ("in_list", Field::Flag(context.in_list != 0)),
    ];

    let Some(found) =
        text_style::style(TextKind::from_wire(context.kind), &fields).and_then(|style| style.color)
    else {
        return 0;
    };

    if let Some(color) = unsafe { color.as_mut() } {
        *color = found;
    }

    1
}

const DECORATION_CAPACITY: usize = crate::wire::decorate::MAX_TAGS;
const FRESH_TAGS: std::time::Duration = std::time::Duration::from_secs(30);

type TagRow = (u64, u64);

/// The labels of a row, and when they were worked out. Without a time they are out of date, and stay on the screen
/// until the new ones are known.
type RememberedTags = (Vec<AstralTag>, Option<std::time::Instant>);

static TAG_MEMORY: Mutex<RecentRows<TagRow, RememberedTags>> = Mutex::new(RecentRows::new());

fn tag_memory() -> std::sync::MutexGuard<'static, RecentRows<TagRow, RememberedTags>> {
    TAG_MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Whether the labels differ from the ones the row had.
fn remember_tags(context: &AstralDecorationContext, tags: &[AstralTag]) -> bool {
    let row = (context.message_id, context.user_id);
    let mut memory = tag_memory();
    let changed = memory.get(&row).is_none_or(|(known, _)| known != tags);
    memory.remember(row, (tags.to_vec(), Some(std::time::Instant::now())));

    changed
}

type BackgroundRow = (u64, u64, u64);

type RememberedBackground = (c_int, AstralMessageBackgroundStyle, std::time::Instant);

static BACKGROUND_MEMORY: Mutex<RecentRows<BackgroundRow, RememberedBackground>> =
    Mutex::new(RecentRows::new());

fn background_row(context: &AstralMessageBackgroundContext) -> BackgroundRow {
    (context.message_id, context.user_id, context.channel_id)
}

fn remembered_background(
    context: &AstralMessageBackgroundContext,
) -> Option<(c_int, AstralMessageBackgroundStyle)> {
    let memory = BACKGROUND_MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let (result, style, stored) = memory.get(&background_row(context))?;

    (stored.elapsed() <= FRESH_TAGS).then_some((*result, *style))
}

fn remember_background(
    context: &AstralMessageBackgroundContext,
    result: c_int,
    style: AstralMessageBackgroundStyle,
) {
    BACKGROUND_MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remember(
            background_row(context),
            (result, style, std::time::Instant::now()),
        );
}

/// Drops every label, also from the screen, as when an addon stops.
pub fn drop_decorations() {
    forget_decorations();
    tag_memory().clear();
}

pub fn forget_decorations() {
    tag_memory().change(|_| true, |(_, stored)| *stored = None);
    BACKGROUND_MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
}

/// Forgets what was answered for the rows a scope covers.
pub fn forget_decorations_in(scope: &Scope) {
    let covered = |message, user| {
        scope.touches(refresh_scope::Part {
            message,
            user,
            ..Default::default()
        })
    };

    tag_memory().change(
        |(message, user)| covered(*message, *user),
        |(_, stored)| *stored = None,
    );
    BACKGROUND_MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .forget(|(message, user, _)| covered(*message, *user));
}

fn remembered_tags(
    context: &AstralDecorationContext,
    tags: &mut [AstralTag],
    fresh: bool,
) -> Option<usize> {
    let memory = tag_memory();
    let (found, stored) = memory.get(&(context.message_id, context.user_id))?;

    if fresh && stored.is_none_or(|stored| stored.elapsed() > FRESH_TAGS) {
        return None;
    }

    let count = tags.len().min(found.len());
    tags[..count].copy_from_slice(&found[..count]);

    Some(count)
}

struct TagPress<'a> {
    registration: u64,
    message: &'a str,
    user: &'a str,
}

const TAG_PRESS_PREFIX: &str = "astral.tag.";

fn write_tag_action(lua: &mut Lua, tag: &mut AstralTag, pressed: Option<&TagPress>) {
    let Some(pressed) = pressed else { return };

    let Some(action) = field_text(lua, "action") else {
        return;
    };

    if action.is_empty() || action.contains(':') || action.len() > 24 {
        return;
    }

    let identifier = format!(
        "{TAG_PRESS_PREFIX}{}:{action}:{}:{}",
        pressed.registration, pressed.message, pressed.user
    );
    write_text(&mut tag.action_id, &identifier);
}

pub fn press_decoration(identifier: &str) -> bool {
    let _held = host::lock();

    let Some(rest) = identifier.strip_prefix(TAG_PRESS_PREFIX) else {
        return false;
    };

    let mut parts = rest.splitn(4, ':');

    let (Some(registration), Some(action), Some(message), Some(user)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };

    let Ok(registration) = registration.parse::<u64>() else {
        return false;
    };

    for plugin in running_plugins() {
        let Some(press) = (unsafe { &*plugin })
            .decorators
            .iter()
            .find(|decorator| decorator.registration == registration)
            .and_then(|decorator| decorator.press)
        else {
            continue;
        };

        let channel = snowflake(crate::wire::ids::astral_wire_current_channel());
        let guild = guild_of(&channel);
        let mut lua = plugin_lua(plugin);
        let top = lua.top();
        lua.push_reference(press);
        lua.create_table(0, 4);
        set_text(&mut lua, "message_id", message);
        set_optional(&mut lua, "user_id", user);
        set_optional(&mut lua, "channel_id", &channel);

        if let Some(guild) = &guild {
            set_text(&mut lua, "guild_id", guild);
        }

        lua.push_str(action);

        if !host::call(plugin, 2, 0, "decoration press") {
            lua.set_top(top);
            host::callback_failed(plugin);
            return true;
        }

        lua.set_top(top);
        return true;
    }

    false
}

fn collect_tags(
    lua: &mut Lua,
    plugin: &Plugin,
    tags: &mut [AstralTag],
    count: &mut usize,
    pressed: Option<&TagPress>,
) {
    if !lua.is_table(-1) {
        lua.pop(1);
        return;
    }

    let length = lua.len(-1);
    let mut index = 1;

    while index <= length && *count < tags.len() {
        lua.raw_get_index(-1, index);
        index += 1;

        if lua.is_table(-1) {
            let icon = field_address(plugin, lua, "icon", "astral.ui.tag")
                .and_then(|icon| plugin_icon_uri(plugin, &icon));

            if let Some(icon) = icon {
                let tag = &mut tags[*count];
                *count += 1;
                *tag = AstralTag::zeroed();
                tag.owner = provenance::owner_number(
                    plugin.identifier(),
                    None,
                    host::text_origins::of_top(lua).id(),
                );
                tag.shape = TAG_ICON;
                write_text(&mut tag.icon, &icon);

                if let Some(tint) = field_integer(lua, "tint") {
                    tag.tint = tint;
                }

                if let Some(text) = field_text(lua, "text") {
                    write_text(&mut tag.text, &text);
                }

                tag.trailing = u32::from(field_flag(lua, "trailing"));
                tag.leading = u32::from(field_flag(lua, "leading"));
                write_tag_action(lua, tag, pressed);
                lua.pop(1);
                continue;
            }

            let text = field_text(lua, "text").filter(|text| !text.is_empty());

            if let Some(text) = text {
                let tag = &mut tags[*count];
                *count += 1;
                *tag = AstralTag::zeroed();
                tag.owner = provenance::owner_number(
                    plugin.identifier(),
                    None,
                    host::text_origins::of_top(lua).id(),
                );
                write_text(&mut tag.text, &text);
                tag.background = field_integer(lua, "color").unwrap_or(0xFF58_65F2);
                tag.foreground = field_integer(lua, "text_color").unwrap_or(0xFFFF_FFFF);
                lua.get_field(-1, "colors");

                if lua.is_table(-1) {
                    for stop in 1..=3 {
                        lua.raw_get_index(-1, stop);

                        if lua.is_integer(-1) {
                            tag.gradient[tag.gradient_count as usize] = lua.to_integer(-1) as u32;
                            tag.gradient_count += 1;
                        }

                        lua.pop(1);
                    }
                }

                lua.pop(1);
                write_tag_action(lua, tag, pressed);
                tag.sheen = u32::from(field_flag(lua, "sheen"));
                tag.joins_badge = u32::from(field_flag(lua, "joins_badge"));
                tag.trailing = u32::from(field_flag(lua, "trailing"));
                tag.leading = u32::from(field_flag(lua, "leading"));

                tag.shape = match field_text(lua, "shape").as_deref() {
                    Some("op") => TAG_ORIGINAL_POSTER,
                    Some("text") => TAG_TEXT,
                    Some("bars") => TAG_BARS,
                    _ => TAG_PILL,
                };
            }
        }

        lua.pop(1);
    }

    lua.pop(1);
}

static FULL_NAME_NOTED: AtomicBool = AtomicBool::new(false);

fn note_full_name() {
    if !FULL_NAME_NOTED.swap(true, Ordering::Relaxed) {
        crate::support::log::log(
            crate::support::log::INFO,
            "plugin",
            "A name shows at most eight badges, so some of a plugin's were left out",
        );
    }
}

fn decorate_with_lua(context: &AstralDecorationContext, tags: &mut [AstralTag]) -> usize {
    let _asking = Asking::begin(Asker::row(context.message_id, context.user_id));
    let message = snowflake(context.message_id);
    let channel = resolve_channel(context.channel_id, &message);
    let mut user = snowflake(context.user_id);

    if user.is_empty() {
        user = message_author(&channel, &message);
    }

    let guild = guild_of(&channel);
    let mut count = 0;

    for plugin in plugins_drawing_in(&channel) {
        let decorators: Vec<(c_int, Option<u64>)> = unsafe { &*plugin }
            .decorators
            .iter()
            .map(|decorator| {
                (
                    decorator.reference,
                    decorator.press.map(|_| decorator.registration),
                )
            })
            .collect();

        for (reference, registration) in decorators {
            if count >= tags.len() {
                note_full_name();
                return count;
            }

            if host::boundary::tripped(plugin, reference) {
                continue;
            }

            let mut lua = plugin_lua(plugin);
            lua.push_reference(reference);
            lua.create_table(0, 4);
            set_text(&mut lua, "message_id", &message);
            set_optional(&mut lua, "user_id", &user);
            set_optional(&mut lua, "channel_id", &channel);

            if let Some(guild) = &guild {
                set_text(&mut lua, "guild_id", guild);
            }

            if host::boundary::call(plugin, reference, 1, 1, "decorate") {
                let pressed = registration.map(|registration| TagPress {
                    registration,
                    message: &message,
                    user: &user,
                });
                collect_tags(
                    &mut lua,
                    unsafe { &*plugin },
                    tags,
                    &mut count,
                    pressed.as_ref(),
                );
            }

            if unsafe { (*plugin).failed } {
                break;
            }
        }

        if unsafe { (*plugin).failed } {
            host::draw_failed(plugin);
        }
    }

    count
}

pub unsafe fn astral_lua_decorate(
    context: *const AstralDecorationContext,
    tags: *mut AstralTag,
    capacity: usize,
) -> usize {
    let Some(context) = (unsafe { context.as_ref() }) else {
        return 0;
    };

    if tags.is_null() {
        return 0;
    }

    let tags = unsafe { core::slice::from_raw_parts_mut(tags, capacity) };

    if let Some(remembered) = remembered_tags(context, tags, true) {
        return remembered;
    }

    queue_decoration(context);

    if let Some(remembered) = remembered_tags(context, tags, false) {
        return remembered;
    }

    deferred("inserts", 0)
}

#[derive(Clone, Copy, PartialEq)]
struct QueuedDecoration {
    message: u64,
    user: u64,
    channel: u64,
}

static QUEUED_DECORATIONS: Mutex<Vec<QueuedDecoration>> = Mutex::new(Vec::new());
static TOUCH_AREAS: AtomicBool = AtomicBool::new(false);
static DECORATION_WORKER: AtomicBool = AtomicBool::new(false);

fn queue_decoration(context: &AstralDecorationContext) {
    let queued = QueuedDecoration {
        message: context.message_id,
        user: context.user_id,
        channel: context.channel_id,
    };

    let mut queue = QUEUED_DECORATIONS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if !queue.contains(&queued) {
        queue.push(queued);
    }

    drop(queue);

    if !DECORATION_WORKER.swap(true, Ordering::AcqRel) {
        crate::support::executor::spawn(run_queued_decorations);
    }
}

pub fn has_author_decorators() -> bool {
    let _held = host::lock();

    running_plugins()
        .into_iter()
        .any(|plugin| !unsafe { &*plugin }.decorators.is_empty())
}

pub fn predecorate(channel: u64, rows: &[(u64, u64)]) {
    for (message, user) in rows {
        let context = AstralDecorationContext {
            prefix: c"message.author:".as_ptr(),
            message_id: *message,
            user_id: *user,
            channel_id: channel,
        };

        let mut probe = [AstralTag::zeroed(); DECORATION_CAPACITY];

        if remembered_tags(&context, &mut probe, true).is_none() {
            queue_decoration(&context);
        }
    }
}

pub fn decorations_queued() -> bool {
    DECORATION_WORKER.load(Ordering::Acquire)
}

fn take_queued_decorations() -> Vec<QueuedDecoration> {
    core::mem::take(
        &mut *QUEUED_DECORATIONS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn run_queued_decorations() {
    loop {
        let queued = take_queued_decorations();

        if decorate_queued(&queued) {
            crate::wire::decorate::mark_authors_learned();
        }

        DECORATION_WORKER.store(false, Ordering::Release);
        let more = !QUEUED_DECORATIONS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_empty();

        if !more || DECORATION_WORKER.swap(true, Ordering::AcqRel) {
            return;
        }
    }
}

/// Whether any of the rows has other labels now.
fn decorate_queued(queued: &[QueuedDecoration]) -> bool {
    let mut changed = false;

    for entry in queued {
        let _held = host::lock();

        let context = AstralDecorationContext {
            prefix: c"message.author:".as_ptr(),
            message_id: entry.message,
            user_id: entry.user,
            channel_id: entry.channel,
        };

        let mut tags = [AstralTag::zeroed(); DECORATION_CAPACITY];
        let count = decorate_with_lua(&context, &mut tags);
        changed |= remember_tags(&context, &tags[..count]);
    }

    changed
}

pub fn set_menu_message(channel: u64, message: u64) {
    let _held = host::lock();
    let host = host::host();
    host.menu_channel = channel;
    host.menu_message = message;
    host.menu_media.clear();
}

/// The addresses of the pictures, videos and GIFs that are held.
pub fn set_menu_media(media: Vec<String>) {
    let _held = host::lock();
    host::host().menu_media = media;
}

fn set_media(lua: &mut Lua) {
    let media = &host::host().menu_media;

    if !media.is_empty() {
        lua.push_json(&serde_json::json!(media), 0);
        lua.set_field(-2, "media");
    }
}

pub fn press_inserted_node(identifier: &str) -> bool {
    if let Some(input) = submitting_input(identifier) {
        return submit_inserted_node(&input);
    }

    press_inserted_node_with(identifier, None, Gesture::Tap)
}

fn submitting_input(identifier: &str) -> Option<String> {
    let input = format!(
        "{}{}",
        super::INSERTED_INPUT_PREFIX,
        identifier.strip_prefix("astral.tap.")?
    );
    let _held = host::lock();

    host::host()
        .typed_inputs
        .contains_key(&input)
        .then_some(input)
}

pub fn long_press_inserted_node(identifier: &str) -> bool {
    press_inserted_node_with(identifier, None, Gesture::Hold)
}

/// Tells the addon how far a held node was dragged, where on the screen the finger is once it moved, and
/// whether it has let go.
pub fn drag_inserted_node(
    identifier: &str,
    at: Option<[f64; 2]>,
    [across, offset]: [f64; 2],
    done: bool,
) -> bool {
    let mut drag = json!({ "offset": offset, "across": across, "done": done });

    if let Some([x, y]) = at {
        drag["x"] = json!(x);
        drag["y"] = json!(y);
    }

    press_inserted_node_with(identifier, Some(PressValue::Table(&drag)), Gesture::Drag)
}

pub fn slide_inserted_node(identifier: &str, value: f64) -> bool {
    press_inserted_node_with(identifier, Some(PressValue::Number(value)), Gesture::Tap)
}

/// Gives an addon the touches in its node, as a list of tables.
pub fn touch_inserted_node(identifier: &str, touches: &Value) -> bool {
    press_inserted_node_with(identifier, Some(PressValue::Table(touches)), Gesture::Tap)
}

/// Tells an addon how far its own list is scrolled.
pub fn scroll_inserted_node(identifier: &str, place: &Value) -> bool {
    press_inserted_node_with(identifier, Some(PressValue::Table(place)), Gesture::Tap)
}

pub fn type_in_inserted_node(identifier: &str, text: &str) -> bool {
    if !identifier.starts_with(super::INSERTED_INPUT_PREFIX) {
        return false;
    }

    let _held = host::lock();
    host::host()
        .typed_inputs
        .insert(identifier.to_owned(), text.to_owned());

    let changes = identifier
        .split(':')
        .nth(1)
        .is_some_and(|actions| !chosen_action(actions, Gesture::Hold).is_empty());

    if changes {
        let (identifier, text) = (identifier.to_owned(), text.to_owned());
        crate::support::executor::spawn_in_order("typed".to_owned(), move || {
            press_inserted_node_with(&identifier, Some(PressValue::Text(&text)), Gesture::Hold);
        });
    }

    true
}

pub fn submit_inserted_node(identifier: &str) -> bool {
    if !identifier.starts_with(super::INSERTED_INPUT_PREFIX) {
        return false;
    }

    let text = {
        let _held = host::lock();
        host::host()
            .typed_inputs
            .remove(identifier)
            .unwrap_or_default()
    };

    if text.trim().is_empty() {
        return true;
    }

    press_inserted_node_with(identifier, Some(PressValue::Text(&text)), Gesture::Tap);
    host::platform(super::platform_call::Call::RefreshDecorations);

    true
}

fn keep_typed_text(node: &mut AstralInsertNode) {
    let tap = String::from_utf8_lossy(
        &node.tap[..c_string_length(&node.tap)]
            .iter()
            .map(|byte| *byte as u8)
            .collect::<Vec<u8>>(),
    )
    .into_owned();

    if let Some(text) = host::host().typed_inputs.get(&tap) {
        write_text(&mut node.text, text);
    }
}

#[derive(Clone, Copy)]
enum PressValue<'a> {
    Number(f64),
    Text(&'a str),
    Table(&'a Value),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Gesture {
    Tap,
    Hold,
    Drag,
}

fn node_actions(lua: &mut Lua) -> Option<String> {
    let actions = ["action", "long_action", "drag_action"].map(|field| {
        let action = field_text(lua, field).unwrap_or_default();

        if action.len() < LONGEST_ACTION && !action.contains([LONG_ACTION_SEPARATOR, COLON_IN_ACTION]) {
            action.replace(':', &COLON_IN_ACTION.to_string())
        } else {
            host::developer_log(&format!(
                "astral.ui.insert: {field} is longer than {} letters or has a |, so the node ignores it: {action}",
                LONGEST_ACTION - 1
            ));
            String::new()
        }
    });
    let last = actions.iter().rposition(|action| !action.is_empty())?;

    Some(actions[..=last].join(&LONG_ACTION_SEPARATOR.to_string()))
}

/// The action a gesture sends, from actions written `tap|hold|drag`.
fn chosen_action(actions: &str, gesture: Gesture) -> String {
    actions
        .split(LONG_ACTION_SEPARATOR)
        .nth(gesture as usize)
        .unwrap_or_default()
        .replace(COLON_IN_ACTION, ":")
}

fn press_inserted_node_with(
    identifier: &str,
    value: Option<PressValue<'_>>,
    gesture: Gesture,
) -> bool {
    let _held = host::lock();

    let Some(rest) = identifier
        .strip_prefix(OVERFLOW_INSERT_PREFIX)
        .or_else(|| identifier.strip_prefix("astral.tap."))
        .or_else(|| identifier.strip_prefix(super::INSERTED_SLIDER_PREFIX))
        .or_else(|| identifier.strip_prefix(super::INSERTED_INPUT_PREFIX))
        .or_else(|| identifier.strip_prefix(super::INSERTED_TOUCH_PREFIX))
        .or_else(|| identifier.strip_prefix(super::INSERTED_WATCH_PREFIX))
        .or_else(|| identifier.strip_prefix(super::INSERTED_SCROLL_PREFIX))
    else {
        return false;
    };

    let Some((registration, rest)) = rest.split_once(':') else {
        return false;
    };

    let Some((actions, key)) = rest.split_once(':') else {
        return false;
    };

    let action = chosen_action(actions, gesture);

    if action.is_empty() {
        return true;
    }

    if registration.is_empty() || !registration.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }

    let Ok(registration) = registration.parse::<u64>() else {
        return false;
    };

    for plugin in running_plugins() {
        let Some((prefix, kind, press)) = (unsafe { &*plugin })
            .node_inserts
            .iter()
            .find(|entry| entry.identifier == registration && entry.press != NOREF)
            .map(|entry| (entry.prefix.clone(), entry.kind.clone(), entry.press))
        else {
            continue;
        };

        if prefix.starts_with(CODE_PREFIX) {
            let code = host::host()
                .code_block_code
                .get(key)
                .cloned()
                .unwrap_or_default();

            let (message, index) = match key.rsplit_once('.') {
                Some((message, index)) => (message.to_owned(), index.parse::<i64>().unwrap_or(0)),
                None => (key.to_owned(), 0),
            };

            let channel = snowflake(crate::wire::ids::astral_wire_current_channel());
            let mut lua = plugin_lua(plugin);
            let top = lua.top();
            lua.push_reference(press);
            push_code_target(&mut lua, key, &message, &channel, index, &code);
            lua.push_str(&action);

            if !host::call(plugin, 2, 0, "code block press") {
                lua.set_top(top);
                host::callback_failed(plugin);
                return true;
            }

            lua.set_top(top);
            return true;
        }

        let full = std::ffi::CString::new(format!("{prefix}{key}")).unwrap_or_default();
        let kind = std::ffi::CString::new(kind).unwrap_or_default();
        let message = unsafe { crate::wire::patch::astral_wire_message_of(full.as_ptr()) };

        let target = AstralPatchTarget {
            identifier: full.as_ptr(),
            kind: kind.as_ptr(),
            key: prefix.len(),
            message_id: message,
            author_id: 0,
            channel_id: crate::wire::ids::astral_wire_current_channel(),
            parent: core::ptr::null(),
            node: 0,
            checked: -1,
            label: core::ptr::null(),
        };

        let mut lua = plugin_lua(plugin);
        let top = lua.top();
        lua.push_reference(press);
        push_patch_target(&mut lua, &target, prefix.len(), true);
        lua.push_str(&action);

        match &value {
            Some(PressValue::Number(number)) => lua.push_number(*number),
            Some(PressValue::Text(text)) => lua.push_str(text),
            Some(PressValue::Table(table)) => lua.push_json(table, 0),
            None => {}
        }

        if !host::call(plugin, 2 + c_int::from(value.is_some()), 0, "insert press") {
            lua.set_top(top);
            host::callback_failed(plugin);
            return true;
        }

        lua.set_top(top);
        return true;
    }

    false
}

fn popover_guild(title: &str) -> String {
    let guilds = crate::discord::cache::guilds();
    let matches: Vec<&str> = guilds
        .as_array()
        .into_iter()
        .flatten()
        .filter(|guild| guild.get("name").and_then(Value::as_str) == Some(title))
        .filter_map(|guild| guild.get("id").and_then(Value::as_str))
        .collect();

    if matches.len() == 1 {
        matches[0].to_owned()
    } else {
        String::new()
    }
}

fn channel_sheet_target(title: &str) -> Option<(String, Option<String>)> {
    let rest = title.strip_prefix("channel:")?;
    let mut parts = rest.split(':');
    let channel = parts
        .next()
        .filter(|id| crate::discord::cache::snowflake(id))?
        .to_owned();
    let guild = parts
        .next()
        .filter(|id| crate::discord::cache::snowflake(id))
        .map(str::to_owned);

    Some((channel, guild))
}

fn profile_menu_user(title: &str) -> Option<String> {
    title
        .strip_prefix("user:")
        .filter(|id| crate::discord::cache::snowflake(id))
        .map(str::to_owned)
}

fn user_display_name(user: &str) -> String {
    let cached = crate::discord::cache::user(user);

    let name = |field: &str| {
        cached
            .as_ref()
            .and_then(|value| value.get(field))
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
    };

    name("global_name")
        .or_else(|| name("username"))
        .unwrap_or_default()
}

fn push_popover(lua: &mut Lua) {
    let host = host::host();
    lua.create_table(0, 5);
    set_text(lua, "kind", popover_kind(host));
    set_text(lua, "title", &host.popover_title);
    set_optional(lua, "guild_id", &host.popover_guild);
    set_optional(lua, "channel_id", &host.popover_channel);
    set_optional(lua, "user_id", &host.popover_user);
}

fn popover_kind(host: &host::Host) -> &'static str {
    if !host.popover_channel.is_empty() {
        "channel"
    } else if !host.popover_user.is_empty() {
        "user"
    } else if !host.popover_guild.is_empty() {
        "server"
    } else {
        "menu"
    }
}

fn popover_action_shows(plugin: *mut Plugin, when: c_int) -> bool {
    if when == NOREF {
        return true;
    }

    let mut lua = plugin_lua(plugin);
    let top = lua.top();
    lua.push_reference(when);
    push_popover(&mut lua);

    if !host::call(plugin, 1, 1, "menu.action when") {
        lua.set_top(top);
        return false;
    }

    let shows = lua.to_bool(-1);
    lua.set_top(top);

    shows
}

fn plugins_with_menu_in(channel: &str, guild: &str) -> Vec<*mut Plugin> {
    if !channel.is_empty() || guild.is_empty() {
        return plugins_drawing_in(channel);
    }

    running_plugins()
        .into_iter()
        .filter(|plugin| {
            host::scopes::allows(unsafe { (**plugin).identifier() }, Some(guild), None)
        })
        .collect()
}

pub unsafe fn astral_lua_popover_menu(
    title: *const c_char,
    entries: *mut AstralMenuEntry,
    capacity: usize,
) -> usize {
    if entries.is_null() {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy("popover menus", 0);
    };

    let title = unsafe { c_text(title) };
    let host = host::host();

    host.popover_user = String::new();

    if let Some((channel, guild)) = channel_sheet_target(&title) {
        host.popover_title = crate::discord::cache::channel_name(&channel).unwrap_or_default();
        host.popover_guild = guild
            .unwrap_or_else(|| crate::discord::cache::channel_guild(&channel).unwrap_or_default());
        host.popover_channel = channel;
    } else if let Some(user) = profile_menu_user(&title) {
        host.popover_title = user_display_name(&user);
        host.popover_guild = String::new();
        host.popover_channel = String::new();
        host.popover_user = user;
    } else {
        host.popover_guild = popover_guild(&title);
        host.popover_title = title;
        host.popover_channel = String::new();
    }

    let entries = unsafe { core::slice::from_raw_parts_mut(entries, capacity) };
    let mut count = 0;

    let place = (host.popover_channel.clone(), host.popover_guild.clone());

    for plugin in plugins_with_menu_in(&place.0, &place.1) {
        let actions: Vec<(String, String, String, String, bool, c_int)> = unsafe { &*plugin }
            .menu_actions
            .iter()
            .map(|action| {
                (
                    action.tap_identifier(),
                    action.label.clone(),
                    action.icon.clone(),
                    action.after.clone(),
                    action.danger,
                    action.when,
                )
            })
            .collect();

        for (identifier, label, icon, after, danger, when) in actions {
            if count >= capacity {
                return count;
            }

            if !popover_action_shows(plugin, when) {
                continue;
            }

            let entry = &mut entries[count];
            count += 1;
            write_text(&mut entry.action_id, &identifier);
            write_text(&mut entry.label, &label);
            write_text(&mut entry.icon, &icon);
            write_text(&mut entry.after, &after);
            entry.danger = c_int::from(danger);
        }
    }

    count
}

fn press_menu_action(action: u64) -> bool {
    let Some((owner, reference)) = running_plugins().into_iter().find_map(|plugin| {
        unsafe { &*plugin }
            .menu_actions
            .iter()
            .find(|entry| entry.identifier == action)
            .map(|entry| (plugin, entry.reference))
    }) else {
        return false;
    };

    let mut lua = plugin_lua(owner);
    lua.push_reference(reference);
    push_popover(&mut lua);

    host::call_or_stop(owner, 1, 0, "menu.action");

    true
}

pub fn press_message_action(identifier: &str) -> bool {
    let _held = host::lock();

    let Some(rest) = identifier
        .strip_prefix(host::OVERLAY_ACTION_PREFIX)
        .or_else(|| identifier.strip_prefix("astral.action."))
    else {
        return false;
    };

    if rest.is_empty() || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }

    let Ok(action) = rest.parse::<u64>() else {
        return false;
    };

    if action == 0 {
        return false;
    }

    if press_menu_action(action) {
        return true;
    }

    let (channel_id, message_id) = (host::host().menu_channel, host::host().menu_message);

    if channel_id == 0 || message_id == 0 {
        host::developer_log(&format!(
            "Failed to press message action {action}: no menu message"
        ));
        return false;
    }

    let Some((owner, reference)) = running_plugins().into_iter().find_map(|plugin| {
        unsafe { &*plugin }
            .message_actions
            .iter()
            .find(|entry| entry.identifier == action)
            .map(|entry| (plugin, entry.reference))
    }) else {
        return false;
    };

    let channel = channel_id.to_string();
    let message = message_id.to_string();
    let record = crate::discord::cache::message(&channel, &message);

    if record.is_none() {
        host::developer_log(&format!(
            "Message action {action} found no cached message {message}"
        ));
    }

    let guild = crate::discord::cache::channel_guild(&channel);
    let user = record
        .as_ref()
        .and_then(|record| {
            record
                .get("author")
                .and_then(|author| author.get("id"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let mut lua = plugin_lua(owner);
    lua.push_reference(reference);
    lua.create_table(0, 4);
    set_text(&mut lua, "message_id", &message);
    set_text(&mut lua, "channel_id", &channel);
    set_optional(&mut lua, "user_id", &user);

    if let Some(guild) = &guild {
        set_text(&mut lua, "guild_id", guild);
    }

    set_media(&mut lua);
    host::call_or_stop(owner, 1, 0, "message.action");

    true
}

fn action_shows(plugin: *mut Plugin, when: c_int) -> Option<Option<String>> {
    if when == NOREF {
        return Some(None);
    }

    let (menu_channel, menu_message) = (host::host().menu_channel, host::host().menu_message);

    if menu_message == 0 {
        return None;
    }

    let message = menu_message.to_string();

    let channel = if menu_channel != 0 {
        Some(menu_channel.to_string())
    } else {
        crate::discord::cache::message_channel(&message)
    };

    let channel = channel.filter(|channel| !channel.is_empty())?;
    let mut lua = plugin_lua(plugin);
    let top = lua.top();
    lua.push_reference(when);
    lua.create_table(0, 2);
    set_text(&mut lua, "message_id", &message);
    set_text(&mut lua, "channel_id", &channel);
    set_media(&mut lua);

    if !host::call(plugin, 1, 1, "message.action when") {
        lua.set_top(top);
        return None;
    }

    let label = (lua.kind(-1) == Type::String)
        .then(|| lua.text(-1))
        .flatten()
        .filter(|label| !label.is_empty());
    let shows = label.is_some() || lua.to_bool(-1);
    lua.set_top(top);

    shows.then_some(label)
}

pub unsafe fn astral_lua_message_menu(entries: *mut AstralMenuEntry, capacity: usize) -> usize {
    if entries.is_null() {
        return 0;
    }

    let Some(_held) = host::try_lock() else {
        return busy("message menu", 0);
    };

    arrange::sync_stock_menu();
    let entries = unsafe { core::slice::from_raw_parts_mut(entries, capacity) };
    let mut count = 0;

    let plugins = running_plugins();
    arrange::adopt_label_ids(&plugins);
    let places = arrange::message_places();
    let actions: Vec<MenuRow> = plugins_drawing_in(&snowflake(host::host().menu_channel))
        .into_iter()
        .flat_map(|plugin| {
            let owner = unsafe { &*plugin };

            owner
                .message_actions
                .iter()
                .zip(arrange::action_ids(owner))
                .filter(|(_, id)| !arrange::hidden(&places, id))
                .map(|(action, id)| {
                    let before_delete = arrange::before_delete(&places, &id, action.before_delete);

                    MenuRow {
                        plugin,
                        identifier: action.tap_identifier(),
                        label: action.label.clone(),
                        icon: action.icon.clone(),
                        danger: action.danger,
                        before_delete,
                        when: action.when,
                        id,
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let actions = arrange::arranged(actions, &arrange::order(arrange::MESSAGE_MENU), |action| {
        Some(action.id.clone())
    });

    for MenuRow {
        plugin,
        identifier,
        label,
        icon,
        danger,
        before_delete,
        when,
        ..
    } in actions
    {
        if count >= capacity {
            return count;
        }

        let Some(relabelled) = action_shows(plugin, when) else {
            continue;
        };

        let entry = &mut entries[count];
        count += 1;
        write_text(&mut entry.action_id, &identifier);
        write_text(&mut entry.label, &relabelled.unwrap_or(label));
        write_text(&mut entry.icon, &icon);
        entry.danger = c_int::from(danger);
        entry.before_delete = c_int::from(before_delete);
    }

    count
}

pub unsafe fn astral_lua_message_text(
    message_id: u64,
    text: *mut c_char,
    text_capacity: usize,
    note: *mut c_char,
    note_capacity: usize,
) -> c_int {
    let Some(_held) = host::try_lock() else {
        return busy("message text", 0);
    };

    let Some((displayed, displayed_note, _)) =
        host::host().displayed_texts.get(&message_id).cloned()
    else {
        return 0;
    };

    unsafe {
        write_raw(text, text_capacity, &displayed);
        write_raw(note, note_capacity, &displayed_note);
    }

    1
}

pub unsafe fn astral_lua_send_transform(
    channel_id: u64,
    text: *const c_char,
    rewritten: *mut c_char,
    capacity: usize,
) -> c_int {
    let content = unsafe { c_text(text) };

    let Some(changed) =
        crate::host::events::transform_outgoing_message(&snowflake(channel_id), "send", &content)
    else {
        return 0;
    };

    if changed.len() >= capacity {
        return 0;
    }

    unsafe { write_raw(rewritten, capacity, &changed) };

    1
}
