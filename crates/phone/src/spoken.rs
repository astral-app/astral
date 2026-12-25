//! What a screen reader is told about a screen of the phone, from its node tree.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Alert,
    Button,
    Checkbox,
    Dialog,
    Group,
    Heading,
    Img,
    Link,
    Menu,
    MenuItem,
    ProgressBar,
    Radio,
    RadioGroup,
    Slider,
    Switch,
    Tab,
    TabList,
    Toolbar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Range {
    pub value: f64,
    pub steps: f64,
}

/// What a screen reader is told about one node, and whether the keyboard stops at it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Said {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub busy: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slider: Option<Range>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub stop: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<usize>,
}

/// What a whole screen says, by node ID. A node it leaves out is hidden or covered.
pub type Spoken = BTreeMap<i64, Said>;

#[derive(Clone, Copy, Default)]
struct Around {
    stop: bool,
    named: bool,
}

struct Screen {
    taps: HashSet<i64>,
    holds: HashSet<i64>,
    covers: HashSet<i64>,
}

fn id(node: &Value) -> i64 {
    node["id"].as_i64().unwrap_or_default()
}

fn kind(node: &Value) -> &str {
    node["kind"].as_str().unwrap_or_default()
}

fn children(node: &Value) -> &[Value] {
    node["children"].as_array().map_or(&[], Vec::as_slice)
}

fn words<'a>(node: &'a Value, prop: &str) -> &'a str {
    node["props"][prop].as_str().unwrap_or_default().trim()
}

fn flag(node: &Value, prop: &str) -> Option<bool> {
    node["props"][prop].as_bool()
}

fn is_silent(node: &Value) -> bool {
    flag(node, "accessibilityHidden") == Some(true) || flag(node, "hidden") == Some(true)
}

fn span_words(node: &Value) -> String {
    node["props"]["spans"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|span| span["text"].as_str())
        .collect()
}

fn own_words(node: &Value) -> String {
    [words(node, "accessibilityLabel"), words(node, "text")]
        .into_iter()
        .find(|text| !text.is_empty())
        .map_or_else(|| span_words(node).trim().to_owned(), str::to_owned)
}

/// A node's own label or text, else what is inside it, in order.
fn words_in(node: &Value) -> String {
    if is_silent(node) {
        return String::new();
    }

    let own = own_words(node);

    if !own.is_empty() {
        return own;
    }

    children(node)
        .iter()
        .map(words_in)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn is_cover(node: &Value) -> bool {
    matches!(kind(node), "sheet" | "popover")
        || matches!(words(node, "presentation"), "pageSheet" | "modal")
}

fn shown_children(node: &Value) -> &[Value] {
    let all = children(node);

    if kind(node) != "navigator" {
        return all;
    }

    let shown = node["props"]["index"]
        .as_u64()
        .map_or(all.len(), |index| all.len().min(index as usize + 1));

    &all[shown.saturating_sub(1)..shown]
}

fn find_covers(node: &Value, found: &mut HashSet<i64>) -> bool {
    let mut covers = is_cover(node);

    for child in shown_children(node) {
        covers |= find_covers(child, found);
    }

    if covers {
        found.insert(id(node));
    }

    covers
}

fn links(node: &Value) -> bool {
    node["props"]["on"]
        .as_array()
        .is_some_and(|events| events.iter().any(|event| event == "linkPress"))
}

fn given_role(node: &Value) -> &str {
    match words(node, "role") {
        "" => words(node, "accessibilityRole"),
        role => role,
    }
}

fn known_role(name: &str) -> Option<Role> {
    Some(match name {
        "adjustable" => Role::Slider,
        "alert" => Role::Alert,
        "button" | "imagebutton" | "keyboardkey" => Role::Button,
        "checkbox" | "togglebutton" => Role::Checkbox,
        "header" | "summary" => Role::Heading,
        "image" => Role::Img,
        "link" => Role::Link,
        "menu" => Role::Menu,
        "menuitem" => Role::MenuItem,
        "progressbar" => Role::ProgressBar,
        "radio" => Role::Radio,
        "radiogroup" => Role::RadioGroup,
        "switch" => Role::Switch,
        "tab" => Role::Tab,
        "tablist" => Role::TabList,
        "toolbar" => Role::Toolbar,
        _ => return None,
    })
}

fn is_pressed(role: Option<Role>) -> bool {
    matches!(
        role,
        Some(
            Role::Button
                | Role::Checkbox
                | Role::Link
                | Role::MenuItem
                | Role::Radio
                | Role::Slider
                | Role::Switch
                | Role::Tab
        )
    )
}

fn role_of(node: &Value, answers: bool, named: bool) -> Option<Role> {
    let given = given_role(node);
    let role = known_role(given);
    let has_state = flag(node, "accessibilityChecked").is_some();

    match kind(node) {
        "slider" => return Some(Role::Slider),
        "input" => return None,
        _ => {}
    }

    if (answers && !is_pressed(role)) || role == Some(Role::Button) {
        return Some(if has_state {
            Role::Checkbox
        } else {
            Role::Button
        });
    }

    if role.is_some() || matches!(given, "none" | "presentation" | "text" | "list" | "grid") {
        return role;
    }

    if is_cover(node) {
        return Some(Role::Dialog);
    }

    match kind(node) {
        _ if !named => None,
        "text" => None,
        "image" | "player" => Some(Role::Img),
        _ => Some(Role::Group),
    }
}

impl Screen {
    fn answers(&self, node: &Value) -> bool {
        self.taps.contains(&id(node)) || self.holds.contains(&id(node))
    }

    /// The children nothing in front of them covers.
    fn uncovered<'a>(&self, node: &'a Value) -> &'a [Value] {
        let shown = shown_children(node);
        let front = shown
            .iter()
            .rposition(|child| self.covers.contains(&id(child)));

        &shown[front.unwrap_or_default()..]
    }

    fn is_inside(&self, node: &Value) -> bool {
        children(node).iter().any(|child| {
            self.answers(child)
                || is_pressed(known_role(given_role(child)))
                || self.is_inside(child)
        })
    }

    fn is_backdrop(&self, node: &Value) -> bool {
        !self.holds.contains(&id(node))
            && given_role(node).is_empty()
            && words(node, "accessibilityLabel").is_empty()
            && self.is_inside(node)
    }

    fn said(&self, node: &Value, around: Around) -> Said {
        let is_input = kind(node) == "input";
        let answers = self.answers(node) && !self.is_backdrop(node);
        let label = words(node, "accessibilityLabel");
        let role = role_of(node, answers, !label.is_empty());
        let stop = is_input || is_pressed(role);

        let name = if !label.is_empty() {
            label.to_owned()
        } else if is_input {
            words(node, "placeholder").to_owned()
        } else if stop || role == Some(Role::Heading) {
            words_in(node)
        } else {
            String::new()
        };

        let selected = flag(node, "accessibilitySelected");
        let hint = words(node, "accessibilityHint");

        Said {
            role,
            name: (!name.is_empty()).then_some(name),
            hint: (!hint.is_empty()).then(|| hint.to_owned()),
            hidden: kind(node) == "text" && !stop && !links(node) && (around.stop || around.named),
            checked: matches!(role, Some(Role::Checkbox | Role::Radio | Role::Switch))
                .then(|| flag(node, "accessibilityChecked").unwrap_or(selected == Some(true))),
            selected,
            disabled: flag(node, "accessibilityDisabled"),
            expanded: flag(node, "accessibilityExpanded"),
            busy: flag(node, "accessibilityBusy"),
            slider: (role == Some(Role::Slider)).then(|| Range {
                value: node["props"]["value"].as_f64().unwrap_or(0.0),
                steps: node["props"]["steps"].as_f64().unwrap_or(1.0),
            }),
            stop,
            order: None,
        }
    }

    fn listen(&self, node: &Value, around: Around, spoken: &mut Spoken, heard: &mut usize) {
        if is_silent(node) {
            return;
        }

        let mut said = self.said(node, around);
        let speaks_for_all =
            said.name.is_some() && flag(node, "accessibilityKeepsChildren") != Some(true);

        let within = Around {
            stop: around.stop || said.stop,
            named: around.named || (speaks_for_all && said.role != Some(Role::Dialog)),
        };

        if said.stop || links(node) {
            said.order = Some(*heard);
        }

        *heard += 1;
        spoken.insert(id(node), said);

        for child in self.uncovered(node) {
            self.listen(child, within, spoken, heard);
        }
    }
}

/// What a screen tells a screen reader. Only the front page, sheet or menu speaks.
pub fn spoken(tree: &Value, taps: &[i32], holds: &[i32]) -> Spoken {
    let mut covers = HashSet::new();
    find_covers(tree, &mut covers);

    let screen = Screen {
        taps: taps.iter().copied().map(i64::from).collect(),
        holds: holds.iter().copied().map(i64::from).collect(),
        covers,
    };

    let mut spoken = Spoken::new();
    screen.listen(tree, Around::default(), &mut spoken, &mut 0);
    spoken
}
