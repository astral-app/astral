use serde_json::{Value, json};

const CONTROLS_HEIGHT: f64 = 793.0;
const SHOWN_CONTROLS: f64 = 114.0;
const PICKER_HEIGHT: f64 = 262.0;
const PICKER_TOP: f64 = 475.0;
const HOME_INDICATOR_GAP: f64 = 23.0;
const SEGMENT: &str = "xp-tabs-control:segment:";

fn id_of(node: &Value) -> &str {
    node["props"]["accessibilityId"]
        .as_str()
        .unwrap_or_default()
}

fn visit(node: &mut Value, change: &dyn Fn(&mut Value)) {
    change(node);

    for child in node["children"].as_array_mut().into_iter().flatten() {
        visit(child, change);
    }
}

fn set(node: &mut Value, props: &[(&str, f64)]) {
    for (name, value) in props {
        node["props"][*name] = json!(value);
    }
}

fn open_voice_panel(node: &mut Value) {
    match id_of(node) {
        "voice-panel-drawer" => set(node, &[("translateY", 0.0)]),
        "voice-panel-shade" => set(node, &[("opacity", 1.0)]),
        "voice-panel-controls-pan" => {
            set(node, &[("translateY", CONTROLS_HEIGHT - SHOWN_CONTROLS)]);
        }
        _ => {}
    }
}

fn open_emoji_picker(node: &mut Value) {
    match id_of(node) {
        "keyboard-slot" => set(node, &[("height", PICKER_HEIGHT - HOME_INDICATOR_GAP)]),
        "xp-layer" => set(
            node,
            &[("height", PICKER_HEIGHT), ("translateY", PICKER_TOP)],
        ),
        _ => {}
    }

    let selected = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .skip(1)
        .find(|tab| {
            id_of(tab).starts_with(SEGMENT) && tab["props"]["accessibilitySelected"] == true
        })
        .map(|tab| tab["props"]["minWidth"].clone());

    if let Some(width) = selected {
        node["children"][0]["props"]["width"] = width;
    }
}

fn is_page_sheet(node: &Value) -> bool {
    node["props"]["presentation"] == "pageSheet"
}

fn keep_pushed_in_sheet(node: &mut Value) {
    if node["kind"] != "navigator" {
        return;
    }

    let wanted = node["props"]["index"].as_u64();
    let Some(children) = node["children"].as_array_mut() else {
        return;
    };
    let Some(last) = children.len().checked_sub(1) else {
        return;
    };
    let index = wanted
        .and_then(|index| usize::try_from(index).ok())
        .map_or(last, |index| index.min(last));

    if children[index]["props"]["uikitPush"] != true || is_page_sheet(&children[index]) {
        return;
    }

    let Some(sheet) = children[..index].iter().rposition(is_page_sheet) else {
        return;
    };

    children[index]["props"]["presentation"] = json!("pageSheet");
    children.drain(sheet..index);
    node["props"]["index"] = json!(sheet);
}

pub fn settle(capture: &str, tree: &mut Value) {
    visit(tree, &keep_pushed_in_sheet);

    match capture {
        "voice" => visit(tree, &open_voice_panel),
        "emoji" => visit(tree, &open_emoji_picker),
        _ => {}
    }
}
