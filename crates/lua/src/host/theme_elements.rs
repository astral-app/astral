use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};

use serde_json::{Map, Value, json};

use crate::wire::abi::{
    AstralNodePatch, PATCH_BACKGROUND, PATCH_BORDER, PATCH_HIDDEN, PATCH_MARGIN, PATCH_OPACITY,
    PATCH_PADDING, PATCH_PROPS, PATCH_RADIUS, PATCH_TEXT_COLOR, PATCH_TEXT_SCALE,
};

pub const THEME_OWNER: &str = "theme";
const MAX_RULES: usize = 65;
const GLASS_BLUR: &str = "ultraThin";
const WITHIN_PREFIX: &str = "within:";
const WITHIN_SEPARATOR: char = '\u{1d}';

#[derive(Clone, Default)]
pub struct Styled {
    patch: AstralNodePatch,
}

#[derive(Clone)]
pub struct ElementRule {
    pub prefix: String,
    pub kind: String,
    pub exact: bool,
    pub style: Styled,
}

impl ElementRule {
    fn covers(&self, identifier: &str, kind: &str) -> bool {
        let named = if self.exact {
            identifier == self.prefix
        } else {
            identifier.starts_with(&self.prefix)
        };

        named && (self.kind.is_empty() || self.kind == kind)
    }
}

static GLASS_ALLOWED: AtomicBool = AtomicBool::new(false);
static RULES: RwLock<Vec<ElementRule>> = RwLock::new(Vec::new());
static OWN_RULES: RwLock<Vec<ElementRule>> = RwLock::new(Vec::new());

fn color(rule: &Value, key: &str) -> Option<u32> {
    rule.get(key)
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .filter(|value| *value != 0)
}

fn number(rule: &Value, key: &str, minimum: f64, maximum: f64) -> Option<f64> {
    rule.get(key)
        .and_then(Value::as_f64)
        .filter(|value| (minimum..=maximum).contains(value))
}

fn flag(rule: &Value, key: &str) -> bool {
    rule.get(key).and_then(Value::as_bool) == Some(true)
}

fn edges(rule: &Value, key: &str) -> Option<[f32; 4]> {
    let value = rule.get(key)?;

    if let Some(all) = value.as_f64().filter(|all| (-64.0..=64.0).contains(all)) {
        return Some([all as f32; 4]);
    }

    let list: Vec<f32> = value
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .filter(|edge| (-64.0..=64.0).contains(edge))
        .map(|edge| edge as f32)
        .collect();

    <[f32; 4]>::try_from(list).ok()
}

/// Lets rules with `glass` blur what is behind their element, on phones that draw real glass.
pub fn allow_glass(allowed: bool) {
    GLASS_ALLOWED.store(allowed, Ordering::Release);
}

fn glass_props(tint: u32) -> Map<String, Value> {
    let mut props = Map::new();
    props.insert("background".into(), json!(0));
    props.insert(
        "blur".into(),
        json!({ "style": GLASS_BLUR, "theme": "default", "amount": 1.0, "tint": tint }),
    );
    props
}

fn styled(rule: &Value) -> Styled {
    let mut patch = AstralNodePatch::default();

    if flag(rule, "glass") && GLASS_ALLOWED.load(Ordering::Acquire) {
        let tint = color(rule, "background").unwrap_or(0);
        super::patch_props::add(&mut patch, &glass_props(tint));
        patch.fields |= PATCH_PROPS;
    } else if let Some(background) = color(rule, "background") {
        patch.background = background;
        patch.fields |= PATCH_BACKGROUND;
    }

    if let Some(text) = color(rule, "text_color") {
        patch.text_color = text;
        patch.fields |= PATCH_TEXT_COLOR;
    }

    if let Some(border) = color(rule, "border_color") {
        patch.border_color = border;
        patch.border_width = number(rule, "border_width", 0.0, 8.0).unwrap_or(1.0);
        patch.fields |= PATCH_BORDER;
    }

    if let Some(radius) = number(rule, "radius", 0.0, 64.0) {
        patch.radius = radius;
        patch.fields |= PATCH_RADIUS;
    }

    if let Some(opacity) = number(rule, "opacity", 0.0, 1.0) {
        patch.opacity = opacity;
        patch.fields |= PATCH_OPACITY;
    }

    if let Some(scale) = number(rule, "text_scale", 0.5, 3.0) {
        patch.text_scale = scale;
        patch.fields |= PATCH_TEXT_SCALE;
    }

    if let Some(padding) = edges(rule, "padding") {
        patch.padding = padding;
        patch.fields |= PATCH_PADDING;
    }

    if let Some(margin) = edges(rule, "margin") {
        patch.margin = margin;
        patch.fields |= PATCH_MARGIN;
    }

    if flag(rule, "hidden") {
        patch.fields |= PATCH_HIDDEN;
    }

    Styled { patch }
}

fn text<'a>(rule: &'a Value, key: &str) -> &'a str {
    rule.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn rule_prefix(rule: &Value) -> Option<String> {
    let id = text(rule, "id");

    if id.is_empty() {
        return None;
    }

    let within = text(rule, "within");

    Some(if within.is_empty() {
        id.to_owned()
    } else {
        format!("{WITHIN_PREFIX}{within}{WITHIN_SEPARATOR}{id}")
    })
}

pub fn parse(rules: &Value) -> Vec<ElementRule> {
    rules
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|rule| {
            let style = styled(rule);

            (style.patch.fields != 0).then_some(())?;

            Some(ElementRule {
                prefix: rule_prefix(rule)?,
                kind: text(rule, "type").to_owned(),
                exact: flag(rule, "exact"),
                style,
            })
        })
        .take(MAX_RULES)
        .collect()
}

fn replace(layer: &RwLock<Vec<ElementRule>>, rules: Vec<ElementRule>) -> bool {
    let has_rules = !rules.is_empty();
    let before = core::mem::replace(
        &mut *layer.write().unwrap_or_else(PoisonError::into_inner),
        rules,
    );
    let touched = has_rules || !before.is_empty();

    if touched {
        super::sync_patch_prefixes();
        crate::wire::patch::refresh_all_node_patches();
    }

    touched
}

/// Takes a theme's rules, and says whether elements on screen need drawing again.
pub fn set(rules: Vec<ElementRule>) -> bool {
    replace(&RULES, rules)
}

/// Takes the user's own rules, which stay whatever the theme and win over it.
pub fn set_own(rules: Vec<ElementRule>) -> bool {
    replace(&OWN_RULES, rules)
}

pub fn prefixes() -> Vec<String> {
    let prefixes = |layer: &RwLock<Vec<ElementRule>>| -> Vec<String> {
        layer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|rule| rule.prefix.clone())
            .collect()
    };

    [prefixes(&RULES), prefixes(&OWN_RULES)].concat()
}

fn merge(into: &mut AstralNodePatch, from: &AstralNodePatch) {
    let fields = from.fields;
    let copy = |flag: u32| fields & flag != 0;

    if copy(PATCH_BACKGROUND) {
        into.background = from.background;
    }

    if copy(PATCH_TEXT_COLOR) {
        into.text_color = from.text_color;
    }

    if copy(PATCH_BORDER) {
        into.border_color = from.border_color;
        into.border_width = from.border_width;
    }

    if copy(PATCH_RADIUS) {
        into.radius = from.radius;
    }

    if copy(PATCH_OPACITY) {
        into.opacity = from.opacity;
    }

    if copy(PATCH_TEXT_SCALE) {
        into.text_scale = from.text_scale;
    }

    if copy(PATCH_PADDING) {
        into.padding = from.padding;
    }

    if copy(PATCH_MARGIN) {
        into.margin = from.margin;
    }

    if let Some(props) = &from.props {
        super::patch_props::add(into, props);
    }

    into.fields |= fields;
}

pub fn apply(identifier: &str, kind: &str, patch: &mut AstralNodePatch) -> bool {
    let mut applied = false;

    for layer in [&RULES, &OWN_RULES] {
        let rules = layer.read().unwrap_or_else(PoisonError::into_inner);

        for rule in rules.iter().filter(|rule| rule.covers(identifier, kind)) {
            merge(patch, &rule.style.patch);
            applied = true;
        }
    }

    applied
}
