use std::cell::RefCell;
use std::collections::HashMap;

use astral_layout::draw::labels;
use astral_layout::{Frame, Request, Text, Tree, child_path, layout, visible_children};
use astral_text::Shaper;
use serde_json::Value;

const CHAT: &str = "chat-body";
const GUESSED_WIDTH: f64 = 9.0;

type Guess = fn(&str, &str) -> f64;

thread_local! {
    static SHAPER: RefCell<Shaper<Guess>> = RefCell::new(Shaper::new(guessed));
}

fn guessed(text: &str, _font: &str) -> f64 {
    text.chars().count() as f64 * GUESSED_WIDTH
}

/// One row of the open chat and how tall it is, with the message's number as its key.
pub struct Row {
    pub key: Option<String>,
    pub height: f64,
}

/// The rows of the open chat and how much of them the screen shows at once.
pub struct Chat {
    pub rows: Vec<Row>,
    pub length: f64,
    pub view: f64,
}

fn measured(tree: &Tree) -> HashMap<String, Text> {
    SHAPER.with(|shaper| {
        let mut shaper = shaper.borrow_mut();

        labels(tree)
            .into_iter()
            .filter_map(|(path, label)| {
                let label = serde_json::from_value(serde_json::to_value(label).ok()?).ok()?;
                let text = astral_text::measured(&label, &mut *shaper);

                Some((
                    path,
                    serde_json::from_value(serde_json::to_value(text).ok()?).ok()?,
                ))
            })
            .collect()
    })
}

fn is_chat(tree: &Tree) -> bool {
    tree.props.get("accessibilityId").and_then(Value::as_str) == Some(CHAT)
}

fn list_in<'t>(tree: &'t Tree, path: String, is_inside: bool) -> Option<(&'t Tree, String)> {
    let is_inside = is_inside || is_chat(tree);

    if is_inside && tree.kind == "list" {
        return Some((tree, path));
    }

    visible_children(tree)
        .iter()
        .enumerate()
        .find_map(|(index, child)| list_in(child, child_path(&path, index), is_inside))
}

/// Lays a whole screen out as the phone does and reads the rows of its chat.
pub fn chat_of(screen: &Value, width: f64, height: f64) -> Option<Chat> {
    let tree: Tree = serde_json::from_value(screen.clone()).ok()?;
    let texts = measured(&tree);

    let request = Request {
        tree,
        width: width as f32,
        height: Some(height as f32),
        texts,
        scale: None,
        right_to_left: false,
    };

    let frames = layout(&request);
    let (list, path) = list_in(&request.tree, String::new(), false)?;
    let shown: Vec<(&Tree, Frame)> = visible_children(list)
        .iter()
        .enumerate()
        .filter_map(|(index, row)| Some((row, *frames.get(&child_path(&path, index))?)))
        .collect();
    let top = shown.iter().map(|(_, [_, y, ..])| *y).reduce(f32::min)?;
    let end = shown
        .iter()
        .map(|(_, [_, y, _, height])| y + height)
        .reduce(f32::max)?;

    Some(Chat {
        length: f64::from(end - top),
        view: f64::from(frames.get(&path)?[3]),
        rows: shown
            .iter()
            .map(|(row, [.., height])| Row {
                key: row
                    .props
                    .get("key")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                height: f64::from(*height),
            })
            .collect(),
    })
}
