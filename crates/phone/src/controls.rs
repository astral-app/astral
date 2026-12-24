use std::collections::BTreeMap;

use serde_json::{Value, json};

const BRAND: &str = "#5865f2ff";
const CLEAR: &str = "#00000000";
const TRACK_OFF: &str = "#0000001f";
const EDGE_ON: &str = "#97979f1f";
const EDGE_OFF: &str = "#97979f33";
const RING_OFF: &str = "#97979fa3";
const THUMB_TRAVEL: f64 = 28.0;
const DOT_HIDDEN_SCALE: f64 = 0.5;
const BOX_OFF: &str = "res://rn_ic_radio_square_24px";
const BOX_ON: &str = "res://rn_ic_radio_square_checked_24px";

#[derive(Clone, Default)]
pub struct Controls {
    flipped: BTreeMap<String, bool>,
    picked: BTreeMap<String, String>,
}

const PERMISSION: &str = "perm";

pub fn first_text(node: &Value) -> Option<&str> {
    if node["kind"] == "text" {
        return node["props"]["text"].as_str();
    }

    node["children"].as_array()?.iter().find_map(first_text)
}

fn name_of(node: &Value) -> &str {
    let name = node["props"]["accessibilityId"]
        .as_str()
        .unwrap_or_default();

    if name == PERMISSION {
        first_text(node).unwrap_or(name)
    } else {
        name
    }
}

pub fn switch(node: &Value) -> Option<&str> {
    (node["props"]["role"] == "switch")
        .then(|| name_of(node))
        .filter(|name| !name.is_empty())
}

fn is_box(node: &Value) -> bool {
    node["kind"] == "image"
        && [BOX_OFF, BOX_ON].contains(&node["props"]["uri"].as_str().unwrap_or_default())
}

fn find_box(node: &Value) -> Option<&Value> {
    if is_box(node) {
        return Some(node);
    }

    node["children"].as_array()?.iter().find_map(find_box)
}

pub fn checkbox(node: &Value) -> Option<&str> {
    (node["props"]["role"] == "button" && find_box(node).is_some())
        .then(|| name_of(node))
        .filter(|name| !name.is_empty())
}

fn is_ticked(node: &Value) -> bool {
    find_box(node).is_some_and(|image| image["props"]["uri"] == BOX_ON)
}

fn draw_box(node: &mut Value, on: bool) {
    node["props"]["accessibilityChecked"] = json!(on);
    set_props(
        find(node, &is_box),
        json!({ "uri": if on { BOX_ON } else { BOX_OFF } }),
    );
}

pub fn option(node: &Value) -> Option<(&str, &str)> {
    let props = &node["props"];

    if props["accessibilityChecked"].is_null() || props["accessibilitySelected"].is_null() {
        return None;
    }

    let name = name_of(node);
    let (group, place) = name.rsplit_once('-')?;
    place.parse::<u32>().ok()?;

    Some((group, name))
}

pub fn radio<'a>(group: &'a Value, node: &'a Value) -> Option<(&'a str, &'a str)> {
    if group["props"]["role"] != "radiogroup" || node["props"]["accessibilityChecked"].is_null() {
        return None;
    }

    let first = group["children"]
        .as_array()?
        .iter()
        .map(name_of)
        .find(|name| !name.is_empty())?;

    Some((first, name_of(node))).filter(|(_, name)| !name.is_empty())
}

fn set_props(node: Option<&mut Value>, props: Value) {
    if let (Some(node), Value::Object(props)) = (node, props) {
        for (name, value) in props {
            node["props"][name] = value;
        }
    }
}

fn find<'a>(node: &'a mut Value, wanted: &dyn Fn(&Value) -> bool) -> Option<&'a mut Value> {
    if wanted(node) {
        return Some(node);
    }

    node["children"]
        .as_array_mut()?
        .iter_mut()
        .find_map(|child| find(child, wanted))
}

fn draw_switch(node: &mut Value, on: bool) {
    node["props"]["accessibilityChecked"] = json!(on);
    let Some(track) = find(node, &|node| node["props"]["exactHitArea"] == true) else {
        return;
    };
    set_props(
        Some(track),
        json!({
            "background": if on { BRAND } else { TRACK_OFF },
            "borderColor": if on { EDGE_ON } else { EDGE_OFF },
        }),
    );
    set_props(
        track["children"].get_mut(0),
        json!({ "translateX": if on { THUMB_TRAVEL } else { 0.0 } }),
    );
}

pub fn pick_one(tree: &mut Value, prefix: &str, picked: &str) {
    let name = tree["props"]["accessibilityId"]
        .as_str()
        .unwrap_or_default();

    if name.starts_with(prefix) {
        let is_picked = name == picked;
        draw_option(tree, is_picked);
    }

    for child in tree["children"].as_array_mut().into_iter().flatten() {
        pick_one(child, prefix, picked);
    }
}

fn draw_option(node: &mut Value, picked: bool) {
    node["props"]["accessibilityChecked"] = json!(picked);
    node["props"]["accessibilitySelected"] = json!(picked);
    let is_ring = |node: &Value| {
        node["props"]["borderWidth"].is_number()
            && node["props"]["width"] == node["props"]["height"]
            && node["props"]["width"].is_number()
    };
    let Some(ring) = find(node, &is_ring) else {
        return;
    };
    set_props(
        Some(ring),
        json!({
            "background": if picked { BRAND } else { CLEAR },
            "borderColor": if picked { BRAND } else { RING_OFF },
        }),
    );
    let Some(dot) = ring["children"].get_mut(0) else {
        return;
    };
    set_props(Some(dot), json!({ "opacity": u8::from(picked) }));
    set_props(
        dot["children"].get_mut(0),
        json!({ "scaleFactor": if picked { 1.0 } else { DOT_HIDDEN_SCALE } }),
    );
}

impl Controls {
    pub fn flip(&mut self, node: &Value) -> bool {
        let Some(name) = switch(node) else {
            return false;
        };
        let on = node["props"]["accessibilityChecked"] != true;
        self.flipped.insert(name.to_owned(), on);

        true
    }

    pub fn tick(&mut self, node: &Value) -> bool {
        let Some(name) = checkbox(node) else {
            return false;
        };
        let ticked = self
            .flipped
            .get(name)
            .copied()
            .unwrap_or_else(|| is_ticked(node));
        self.flipped.insert(name.to_owned(), !ticked);

        true
    }

    pub fn pick(&mut self, node: &Value) -> bool {
        let Some((group, name)) = option(node) else {
            return false;
        };
        self.picked.insert(group.to_owned(), name.to_owned());

        true
    }

    pub fn set(&mut self, name: &str, on: bool) {
        self.flipped.insert(name.to_owned(), on);
    }

    pub fn choose(&mut self, group: &str, name: &str) {
        self.picked.insert(group.to_owned(), name.to_owned());
    }

    pub fn chosen(&self, group: &str) -> Option<&str> {
        self.picked.get(group).map(String::as_str)
    }

    fn draw_radios(&self, group: &mut Value) {
        let picked: Vec<Option<bool>> = group["children"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|child| {
                let (first, name) = radio(group, child)?;

                Some(self.picked.get(first)? == name)
            })
            .collect();

        for (child, picked) in group["children"]
            .as_array_mut()
            .into_iter()
            .flatten()
            .zip(picked)
        {
            if let Some(picked) = picked {
                draw_option(child, picked);
            }
        }
    }

    pub fn is_off(&self, name: &str) -> bool {
        self.flipped.get(name) == Some(&false)
    }

    pub fn draw(&self, tree: &mut Value) {
        if !self.flipped.is_empty() || !self.picked.is_empty() {
            self.draw_node(tree);
        }
    }

    fn draw_node(&self, node: &mut Value) {
        if let Some(on) = switch(node)
            .and_then(|name| self.flipped.get(name))
            .copied()
        {
            draw_switch(node, on);
        } else if let Some(on) = checkbox(node)
            .and_then(|name| self.flipped.get(name))
            .copied()
        {
            draw_box(node, on);
        } else if let Some(picked) =
            option(node).and_then(|(group, name)| Some(self.picked.get(group)? == name))
        {
            draw_option(node, picked);
        }

        if node["props"]["role"] == "radiogroup" {
            self.draw_radios(node);
        }

        for child in node["children"].as_array_mut().into_iter().flatten() {
            self.draw_node(child);
        }
    }
}
