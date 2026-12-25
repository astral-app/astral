use core::ffi::c_int;

use crate::api as lua;
use crate::enums::TextKind;
use crate::handle::Lua;
use crate::host::drawing::Part;
use crate::host::hooks::{opaque, plugins_drawing_in, running_plugins};
use crate::host::{self as host, Plugin, drawing};
use crate::plugins::capability::Capability;

pub enum Field<'a> {
    Text(&'a str),
    Integer(i64),
    RepliesToMe(bool),
    Flag(bool),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub color: Option<u32>,
    pub image: Option<String>,
    pub round: Option<bool>,
    pub hide_at: bool,
    pub after: bool,
    pub still: bool,
}

pub fn wanted() -> bool {
    running_plugins()
        .into_iter()
        .any(|plugin| unsafe { (*plugin).styles_text() })
}

fn push_fields(lua: &mut Lua, plugin: *mut Plugin, kind: TextKind, fields: &[(&str, Field)]) {
    lua.create_table(0, c_int::try_from(fields.len() + 1).unwrap_or(0));
    set_text(lua, "kind", kind.value());

    for (name, field) in fields {
        match field {
            Field::Text(text) if !text.is_empty() => set_text(lua, name, text),
            Field::Text(_) => {}
            Field::Integer(number) => {
                lua.push_integer(*number);
                lua.set_field(-2, name);
            }
            Field::Flag(flag) => {
                lua.push_bool(*flag);
                lua.set_field(-2, name);
            }
            Field::RepliesToMe(replies) => {
                if unsafe { (*plugin).permissions.contains(&Capability::DiscordMessages) } {
                    lua.push_bool(*replies);
                    lua.set_field(-2, name);
                }
            }
        }
    }
}

fn set_text(lua: &mut Lua, key: &str, value: &str) {
    lua.push_str(value);
    lua.set_field(-2, key);
}

fn merge(plugin: &Plugin, lua: &mut Lua, style: &mut TextStyle) -> bool {
    if !lua.is_table(-1) {
        return false;
    }

    lua.get_field(-1, "color");

    if style.color.is_none() && lua.is_integer(-1) {
        style.color = Some(opaque(lua.to_integer(-1)));
    }

    lua.pop(1);
    lua.get_field(-1, "image");

    let image = if super::private_text::may_draw(plugin, lua, -1, "astral.ui.style_text") {
        lua.text(-1).unwrap_or_default()
    } else {
        String::new()
    };

    lua.pop(1);

    if style.image.is_none()
        && (image.starts_with("https://") || image.starts_with("res://astral_tinted_"))
    {
        lua.get_field(-1, "round");
        style.round = Some(lua.kind(-1) == lua::Type::Nil || lua.to_bool(-1));
        lua.pop(1);
        style.image = Some(image);
    }

    for (name, slot) in [
        ("hide_at", &mut style.hide_at),
        ("after", &mut style.after),
        ("still", &mut style.still),
    ] {
        lua.get_field(-1, name);
        *slot |= lua.to_bool(-1);
        lua.pop(1);
    }

    true
}

impl TextStyle {
    pub fn read(&mut self, lua: &mut Lua, plugin: &Plugin) -> bool {
        merge(plugin, lua, self)
    }

    fn absorb(&mut self, other: &TextStyle) {
        self.color = self.color.or(other.color);

        if self.image.is_none() {
            self.image.clone_from(&other.image);
            self.round = other.round;
        }

        self.hide_at |= other.hide_at;
        self.after |= other.after;
        self.still |= other.still;
    }
}

fn channel_of<'a>(fields: &'a [(&str, Field)]) -> &'a str {
    fields
        .iter()
        .find_map(|(name, field)| match field {
            Field::Text(channel) if *name == "channel_id" => Some(*channel),
            _ => None,
        })
        .unwrap_or_default()
}

pub fn style(kind: TextKind, fields: &[(&str, Field)]) -> Option<TextStyle> {
    let mut style = TextStyle::default();
    let mut styled = false;

    for plugin in plugins_drawing_in(channel_of(fields)) {
        for rule in &unsafe { &*plugin }.text_rules {
            if let Some(found) = rule.style(kind, fields) {
                style.absorb(found);
                styled = true;
            }
        }

        let stylers = unsafe { &*plugin }.text_stylers.clone();

        for reference in stylers {
            let mut lua = unsafe { Lua::from_raw((*plugin).state()) };
            lua.push_reference(reference);
            push_fields(&mut lua, plugin, kind, fields);

            if drawing::call(plugin, reference, 1, Part::StyleText) != host::Stage::Failed {
                styled |= merge(unsafe { &*plugin }, &mut lua, &mut style);
                lua.pop(1);
            }

            if unsafe { (*plugin).failed } {
                break;
            }
        }

        if unsafe { (*plugin).failed } {
            host::draw_failed(plugin);
        }
    }

    styled.then_some(style)
}
