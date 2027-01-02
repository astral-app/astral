use serde_json::{Value, json};

const CONTROLS_HEIGHT: f64 = 793.0;
const SHOWN_CONTROLS: f64 = 114.0;
const SCRIM: &str = "#131b20b3";
const PICKER_HEIGHT: f64 = 253.0;
const TALL_PICKER_HEIGHT: f64 = 737.0;
const SCREEN_BOTTOM: f64 = 737.0;
const HOME_INDICATOR_GAP: f64 = 24.0;
const TABS_INSET: f64 = 4.0;
const SEGMENT: &str = "xp-tabs-control:segment:";
const PICKED_TAB: &str = "#fbfbfbff";
const OTHER_TAB: &str = "#96979eff";

fn id_of(node: &Value) -> &str {
    node["props"]["accessibilityId"]
        .as_str()
        .unwrap_or_default()
}

pub fn visit(node: &mut Value, change: &dyn Fn(&mut Value)) {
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

fn open_emoji_picker(node: &mut Value, height: f64) {
    match id_of(node) {
        "keyboard-slot" => set(node, &[("height", PICKER_HEIGHT - HOME_INDICATOR_GAP)]),
        "xp-layer" => set(
            node,
            &[("height", height), ("translateY", SCREEN_BOTTOM - height)],
        ),
        _ => {}
    }

    let Some(children) = node["children"].as_array_mut() else {
        return;
    };
    let is_segment = |tab: &Value| id_of(tab).starts_with(SEGMENT);
    let Some(picked) = children
        .iter()
        .filter(|tab| is_segment(tab))
        .position(|tab| tab["props"]["accessibilitySelected"] == true)
    else {
        return;
    };
    let mut width = 0.0;

    for (place, tab) in children
        .iter_mut()
        .filter(|tab| is_segment(tab))
        .enumerate()
    {
        width = tab["props"]["minWidth"].as_f64().unwrap_or(width);
        paint_text(
            tab,
            if place == picked {
                PICKED_TAB
            } else {
                OTHER_TAB
            },
        );
    }

    set(
        &mut children[0],
        &[("width", width), ("translateX", width * picked as f64)],
    );
}

fn is_tab(node: &Value) -> bool {
    node["props"]["role"] == "tab" && id_of(node).contains(":segment:")
}

fn paint_text(node: &mut Value, color: &str) {
    visit(node, &|node| {
        if node["kind"] == "text" {
            node["props"]["color"] = json!(color);
        }
    });
}

fn place_picked_tab(node: &mut Value) {
    let Some([under, row]) = node["children"]
        .as_array_mut()
        .and_then(|children| children.first_chunk_mut::<2>())
    else {
        return;
    };
    let Some(tabs) = row["children"]
        .as_array_mut()
        .filter(|tabs| !tabs.is_empty() && tabs.iter().all(is_tab))
    else {
        return;
    };
    let Some(picked) = tabs
        .iter()
        .position(|tab| tab["props"]["accessibilitySelected"] == true)
    else {
        return;
    };
    let total: f64 = tabs
        .iter()
        .filter_map(|tab| tab["props"]["minWidth"].as_f64())
        .sum();
    let width = (total - 2.0 * TABS_INSET) / tabs.len() as f64;

    for (place, tab) in tabs.iter_mut().enumerate() {
        paint_text(
            tab,
            if place == picked {
                PICKED_TAB
            } else {
                OTHER_TAB
            },
        );
    }

    if let Some(pill) = under["children"].get_mut(0) {
        set(
            pill,
            &[("width", width), ("translateX", width * picked as f64)],
        );
    }
}

fn is_page_sheet(node: &Value) -> bool {
    node["props"]["presentation"] == "pageSheet"
}

pub fn keep_pushed_in_sheets(tree: &mut Value) {
    visit(tree, &keep_pushed_in_sheet);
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

fn is_cover(node: &Value) -> bool {
    node["kind"] == "sheet"
        || matches!(
            node["props"]["presentation"].as_str(),
            Some("pageSheet" | "modal")
        )
}

pub fn uncover(node: &mut Value) -> bool {
    if node["kind"] == "navigator" {
        let wanted = node["props"]["index"]
            .as_u64()
            .and_then(|index| usize::try_from(index).ok());

        if let Some(children) = node["children"].as_array_mut() {
            let last = children.len().saturating_sub(1);
            children.truncate(wanted.unwrap_or(last).min(last) + 1);
            children.drain(..children.len().saturating_sub(1));
        }
    }

    let mut covers = is_cover(node);

    if let Some(children) = node["children"].as_array_mut() {
        let covering = children
            .iter_mut()
            .map(uncover)
            .collect::<Vec<bool>>()
            .iter()
            .rposition(|covers| *covers);

        if let Some(covering) = covering {
            children.drain(..covering);
            covers = true;
        }
    }

    covers
}

pub fn drop_page_sheets(tree: &mut Value) {
    if let Some(children) = tree["children"].as_array_mut() {
        children.retain(|child| !is_page_sheet(child));

        for child in children {
            drop_page_sheets(child);
        }
    }
}

pub fn shade_under_sheet(tree: &mut Value) {
    visit(tree, &|node| {
        if node["kind"] == "sheet" && node["props"]["scrimColor"].is_null() {
            node["props"]["scrimColor"] = json!(SCRIM);
        }
    });
}

pub fn raise_keyboard(tree: &mut Value, height: f64) {
    let slot = (height - HOME_INDICATOR_GAP).max(0.0);

    visit(tree, &|node| {
        if id_of(node) == "keyboard-slot" {
            set(node, &[("height", slot)]);
        }
    });
}

pub fn raise_picker(tree: &mut Value, is_tall: bool) {
    let height = if is_tall {
        TALL_PICKER_HEIGHT
    } else {
        PICKER_HEIGHT
    };

    visit(tree, &|node| open_emoji_picker(node, height));
}

pub fn settle(capture: &str, tree: &mut Value) {
    visit(tree, &keep_pushed_in_sheet);

    match capture {
        "voice" => visit(tree, &open_voice_panel),
        "pages" => visit(tree, &place_picked_tab),
        _ => {}
    }
}
