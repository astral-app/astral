use serde_json::{Value, json};

use crate::api as lua;
use crate::enums::{Fact, TextKind};
use crate::handle::Lua;
use crate::host::hooks::read_patch;
use crate::host::text_style::{Field, TextStyle};
use crate::host::{self as host, Plugin};
use crate::plugins::capability::Capability;

use crate::wire::abi::{
    AstralNodePatch, PATCH_BACKGROUND, PATCH_BORDER, PATCH_GRADIENT, PATCH_LABEL_COLOR,
    PATCH_LABEL_TEXT, PATCH_LABEL_TINT, PATCH_MARGIN, PATCH_OPACITY, PATCH_PADDING, PATCH_RADIUS,
    PATCH_SIZE_SCALE, PATCH_TEXT_COLOR, PATCH_TEXT_SCALE,
};

const MOST_CONDITIONS: i64 = 16;

const BOUND: [(&str, u32, f64, f64); 4] = [
    ("radius", PATCH_RADIUS, 0.0, 64.0),
    ("opacity", PATCH_OPACITY, 0.0, 1.0),
    ("text_scale", PATCH_TEXT_SCALE, 0.5, 3.0),
    ("size_scale", PATCH_SIZE_SCALE, 0.25, 3.0),
];

#[derive(Debug, PartialEq)]
enum Subject {
    Setting { key: String, fallback: Value },
    Fact(Fact),
}

#[derive(Debug, PartialEq)]
enum Check {
    Is(Value),
    IsNot(Value),
    Contains(String),
}

#[derive(Debug, PartialEq)]
pub struct Condition {
    subject: Subject,
    check: Check,
}

struct Binding {
    field: u32,
    lowest: f64,
    highest: f64,
    setting: String,
    fallback: Option<f64>,
    times: f64,
}

pub struct PatchRule {
    when: Vec<Condition>,
    patch: AstralNodePatch,
    bindings: Vec<Binding>,
}

pub struct TextRule {
    kind: Option<TextKind>,
    when: Vec<Condition>,
    style: TextStyle,
}

#[derive(Default)]
pub struct Row<'a> {
    pub key: &'a str,
    pub replies_to_me: bool,
}

fn scalar(lua: &mut Lua, field: &str) -> Option<Value> {
    lua.get_field(-1, field);

    let found = match lua.kind(-1) {
        lua::Type::Boolean => Some(json!(lua.to_bool(-1))),
        lua::Type::Number => Some(json!(lua.to_number(-1))),
        lua::Type::String => lua.text(-1).map(Value::String),
        _ => None,
    };

    lua.pop(1);

    found
}

fn word(lua: &mut Lua, field: &str) -> Option<String> {
    scalar(lua, field).and_then(|value| value.as_str().map(str::to_owned))
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())
        .filter(|number: &f64| number.is_finite())
}

fn same(one: &Value, other: &Value) -> bool {
    match (one.as_f64(), other.as_f64()) {
        (Some(one), Some(other)) => one == other,
        _ => one == other,
    }
}

fn read_condition(lua: &mut Lua, plugin: &Plugin) -> Result<Condition, String> {
    let subject = match (word(lua, "setting"), word(lua, "fact")) {
        (Some(setting), None) => Subject::Setting {
            key: host::setting_key(plugin, &setting),
            fallback: scalar(lua, "default").unwrap_or(Value::Null),
        },
        (None, Some(fact)) => Subject::Fact(
            Fact::parse(&fact).ok_or_else(|| format!("when: there is no fact '{fact}'"))?,
        ),
        _ => return Err("when: a condition names either a setting or a fact".into()),
    };

    let check = match (
        scalar(lua, "is"),
        scalar(lua, "is_not"),
        word(lua, "contains"),
    ) {
        (Some(wanted), None, None) => Check::Is(wanted),
        (None, Some(unwanted), None) => Check::IsNot(unwanted),
        (None, None, Some(part)) => Check::Contains(part),
        _ => return Err("when: a condition has one of is, is_not or contains".into()),
    };

    if subject == Subject::Fact(Fact::ReplyToMe) {
        lua.require_permission(Capability::DiscordMessages)?;
    }

    Ok(Condition { subject, check })
}

fn read_conditions(lua: &mut Lua, plugin: &Plugin) -> Result<Vec<Condition>, String> {
    let top = lua.top();
    lua.get_field(-1, "when");

    if lua.kind(-1) == lua::Type::Nil {
        lua.set_top(top);
        return Ok(Vec::new());
    }

    if !lua.is_table(-1) || lua.len(-1) > MOST_CONDITIONS {
        lua.set_top(top);
        return Err(format!(
            "when: a list of at most {MOST_CONDITIONS} conditions"
        ));
    }

    let conditions = (1..=lua.len(-1))
        .map(|index| {
            lua.raw_get_index(-1, index);

            let condition = if lua.is_table(-1) {
                read_condition(lua, plugin)
            } else {
                Err("when: every condition is a table".into())
            };

            lua.pop(1);

            condition
        })
        .collect();
    lua.set_top(top);

    conditions
}

fn read_binding(lua: &mut Lua, plugin: &Plugin, name: &str) -> Option<(String, Option<f64>, f64)> {
    lua.get_field(-1, name);
    let bound = lua
        .is_table(-1)
        .then(|| {
            Some((
                host::setting_key(plugin, &word(lua, "setting")?),
                scalar(lua, "default").as_ref().and_then(number),
                scalar(lua, "times")
                    .as_ref()
                    .and_then(number)
                    .unwrap_or(1.0),
            ))
        })
        .flatten();
    lua.pop(1);

    bound
}

impl PatchRule {
    pub fn read(lua: &mut Lua, plugin: &Plugin) -> Result<PatchRule, String> {
        let when = read_conditions(lua, plugin)?;
        let mut patch = AstralNodePatch::default();
        read_patch(plugin, lua, &mut patch);
        let bindings: Vec<Binding> = BOUND
            .iter()
            .filter_map(|&(name, field, lowest, highest)| {
                let (setting, fallback, times) = read_binding(lua, plugin, name)?;

                Some(Binding {
                    field,
                    lowest,
                    highest,
                    setting,
                    fallback,
                    times,
                })
            })
            .collect();

        if patch.fields == 0 && bindings.is_empty() {
            return Err("the table changes nothing".into());
        }

        Ok(PatchRule {
            when,
            patch,
            bindings,
        })
    }

    pub fn apply(&self, row: &Row, onto: &mut AstralNodePatch) -> bool {
        if !holds(&self.when, row) {
            return false;
        }

        let before = onto.clone();
        overlay(&self.patch, onto);

        for binding in &self.bindings {
            if let Some(value) = binding.value() {
                binding.set(value, onto);
            }
        }

        *onto != before
    }
}

impl Binding {
    fn value(&self) -> Option<f64> {
        let chosen = host::setting_value(&self.setting)
            .as_ref()
            .and_then(number)
            .or(self.fallback)?;
        let value = chosen * self.times;
        let is_scale = matches!(self.field, PATCH_TEXT_SCALE | PATCH_SIZE_SCALE);

        ((self.lowest..=self.highest).contains(&value) && !(is_scale && value == 1.0))
            .then_some(value)
    }

    fn set(&self, value: f64, onto: &mut AstralNodePatch) {
        let slot = match self.field {
            PATCH_RADIUS => &mut onto.radius,
            PATCH_OPACITY => &mut onto.opacity,
            PATCH_TEXT_SCALE => &mut onto.text_scale,
            _ => &mut onto.size_scale,
        };

        *slot = value;
        onto.fields |= self.field;
    }
}

impl TextRule {
    pub fn read(lua: &mut Lua, plugin: &Plugin) -> Result<TextRule, String> {
        let when = read_conditions(lua, plugin)?;
        let kind = word(lua, "kind")
            .map(|name| {
                TextKind::parse(&name).ok_or_else(|| format!("kind: there is no text '{name}'"))
            })
            .transpose()?;
        let mut style = TextStyle::default();
        style.read(lua, plugin);

        if style == TextStyle::default() {
            return Err("the table changes nothing".into());
        }

        Ok(TextRule { kind, when, style })
    }

    pub fn style(&self, kind: TextKind, fields: &[(&str, Field)]) -> Option<&TextStyle> {
        let row = Row {
            key: "",
            replies_to_me: fields
                .iter()
                .any(|(_, field)| matches!(field, Field::RepliesToMe(true))),
        };

        (self.kind.is_none_or(|own| own == kind) && holds(&self.when, &row)).then_some(&self.style)
    }

    pub fn asks_about_replies(&self) -> bool {
        self.when
            .iter()
            .any(|condition| condition.subject == Subject::Fact(Fact::ReplyToMe))
    }
}

fn holds(conditions: &[Condition], row: &Row) -> bool {
    conditions.iter().all(|condition| {
        let found = match &condition.subject {
            Subject::Setting { key, fallback } => {
                host::setting_value(key).unwrap_or_else(|| fallback.clone())
            }
            Subject::Fact(Fact::Key) => json!(row.key),
            Subject::Fact(Fact::ReplyToMe) => json!(row.replies_to_me),
        };

        match &condition.check {
            Check::Is(wanted) => same(&found, wanted),
            Check::IsNot(unwanted) => !same(&found, unwanted),
            Check::Contains(part) => found.as_str().is_some_and(|text| text.contains(part)),
        }
    })
}

fn overlay(from: &AstralNodePatch, onto: &mut AstralNodePatch) {
    let sets = |field: u32| from.fields & field != 0;

    if sets(PATCH_BACKGROUND) {
        onto.background = from.background;
    }

    if sets(PATCH_RADIUS) {
        onto.radius = from.radius;
    }

    if sets(PATCH_OPACITY) {
        onto.opacity = from.opacity;
    }

    if sets(PATCH_PADDING) {
        onto.padding = from.padding;
    }

    if sets(PATCH_MARGIN) {
        onto.margin = from.margin;
    }

    if sets(PATCH_BORDER) {
        onto.border_color = from.border_color;
        onto.border_width = from.border_width;
    }

    if sets(PATCH_TEXT_COLOR) {
        onto.text_color = from.text_color;
    }

    if sets(PATCH_TEXT_SCALE) {
        onto.text_scale = from.text_scale;
    }

    if sets(PATCH_SIZE_SCALE) {
        onto.size_scale = from.size_scale;
    }

    if sets(PATCH_GRADIENT) {
        onto.gradient_angle = from.gradient_angle;
        onto.gradient_stops = from.gradient_stops;
        onto.gradient_count = from.gradient_count;
    }

    if sets(PATCH_LABEL_TEXT) {
        onto.label_text = from.label_text;
    }

    if sets(PATCH_LABEL_COLOR) {
        onto.label_color = from.label_color;
    }

    if sets(PATCH_LABEL_TINT) {
        onto.label_tint = from.label_tint;
    }

    if let Some(props) = &from.props {
        super::patch_props::add(onto, props);
    }

    onto.fields |= from.fields;
}
