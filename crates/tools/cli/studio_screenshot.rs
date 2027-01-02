use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use astral_layout::draw::{draw, labels};
use astral_layout::{Request, Tree, layout};
use astral_paint::scene::{place_layers, steps};
use astral_paint::{Canvas, Sheet};
use astral_phone::Device;
use resvg::tiny_skia::{IntSize, Pixmap};
use serde_json::{Map, Value, json};

use crate::flags::Flags;
use crate::studio_ink::{NativeInk, shaper, text_label};

const SCALE: f32 = 3.0;
const BACKGROUND: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const BANNER: &str = "banner";
const SHADER: &str = "shader";
const SHADER_PICTURE: &str = "shader://";
const DEFAULTS: &str = include_str!("../../../apps/web/src/studio/sim/phoenix-defaults.toml");
const DEFAULT_OUTPUT: &str = "studio-screenshot.png";

static KIND_DEFAULTS: LazyLock<Map<String, Value>> =
    LazyLock::new(|| toml::from_str(DEFAULTS).unwrap_or_default());

fn with_kind_defaults(node: &mut Value) {
    let defaults = node["kind"]
        .as_str()
        .and_then(|kind| KIND_DEFAULTS.get(kind))
        .and_then(Value::as_object);

    if let (Some(defaults), Some(props)) = (defaults, node["props"].as_object_mut()) {
        for (name, value) in defaults {
            props.entry(name).or_insert_with(|| value.clone());
        }
    }

    for child in node["children"].as_array_mut().into_iter().flatten() {
        with_kind_defaults(child);
    }
}

fn floating() -> Value {
    json!({ "width": "fill", "height": "fill", "pointerEvents": "box-none" })
}

pub fn stacked(node: &Value) -> Vec<Value> {
    let Some(children) = node["children"].as_array() else {
        return vec![node.clone()];
    };
    let (banners, below): (Vec<Value>, Vec<Value>) = children
        .iter()
        .cloned()
        .partition(|child| child["kind"] == BANNER);

    if !banners.is_empty() {
        let mut under = node.clone();
        under["children"] = Value::Array(below);
        let mut over = node.clone();
        over["props"] = floating();
        over["children"] = Value::Array(banners);
        let mut layers = stacked(&under);
        layers.push(over);

        return layers;
    }

    let fills =
        |child: &Value| child["props"]["height"] == "fill" && child["props"]["absolute"] != true;

    if node["kind"] == "view" && children.len() > 1 && children.iter().all(fills) {
        children.iter().flat_map(stacked).collect()
    } else {
        vec![node.clone()]
    }
}

fn parsed(node: &Value) -> Result<Tree, String> {
    serde_json::from_value(node.clone()).map_err(|error| error.to_string())
}

fn with_shaders_painted(
    canvas: &Canvas,
    node: &mut Value,
    pictures: &mut Vec<(String, Sheet)>,
) -> Result<(), String> {
    if node["kind"] == SHADER {
        let source = node["props"]["shaderSource"].as_str().unwrap_or_default();
        let inputs: Vec<f32> = node["props"]["uniforms"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .map(|input| input as f32)
            .collect();
        let uri = format!("{SHADER_PICTURE}{}", pictures.len());
        pictures.push((uri.clone(), canvas.shaded(source, &inputs)?));
        node["kind"] = json!("image");
        node["props"]["uri"] = json!(uri);
    }

    node["children"]
        .as_array_mut()
        .into_iter()
        .flatten()
        .try_for_each(|child| with_shaders_painted(canvas, child, pictures))
}

fn paint_layer(canvas: &Canvas, node: &Value, offline: bool) -> Result<Vec<String>, String> {
    let mut node = node.clone();
    let mut shaders = Vec::new();
    with_shaders_painted(canvas, &mut node, &mut shaders)?;
    let node = &node;
    let device = Device::default();
    let tree = parsed(&astral_layout::shown::shown(&parsed(node)?, node))?;
    let mut shaper = shaper();
    let mut texts = HashMap::new();

    for (path, label) in labels(&tree) {
        let label = text_label(&label).ok_or_else(|| format!("{path} has an unreadable label"))?;
        let measured = serde_json::to_value(astral_text::measured(&label, &mut shaper))
            .and_then(serde_json::from_value)
            .map_err(|error| error.to_string())?;
        texts.insert(path, measured);
    }

    let request = Request {
        tree,
        width: device.width as f32,
        height: Some(device.height as f32),
        texts,
        scale: Some(SCALE),
        right_to_left: false,
    };
    let drawing = draw(&request.tree, &layout(&request));
    let mut ink = NativeInk::new(offline);

    for (uri, picture) in shaders {
        ink.bring(&uri, picture);
    }

    let steps = steps(&drawing.shapes, &[], &mut ink, SCALE);
    let layers = place_layers(&drawing.scrollers, &[], SCALE);
    let (sheets, missing) = ink.finished();

    canvas.scene(steps, &layers, &sheets);

    Ok(missing.into_iter().collect())
}

pub struct Shot {
    pub png: Vec<u8>,
    pub missing: Vec<String>,
}

pub fn paint(tree: &Value, offline: bool) -> Result<Shot, String> {
    let device = Device::default();
    let [width, height] = [device.width, device.height].map(|side| (side as f32 * SCALE) as u32);
    let canvas = Canvas::new(width, height, SCALE, BACKGROUND)?;
    let mut tree = tree.clone();
    let mut missing = Vec::new();
    with_kind_defaults(&mut tree);

    for layer in stacked(&tree) {
        missing.extend(paint_layer(&canvas, &layer, offline)?);
    }

    let size = IntSize::from_wh(width, height).ok_or("the screen has no size")?;
    let png = Pixmap::from_vec(canvas.read()?, size)
        .ok_or("the screen has no pixels")?
        .encode_png()
        .map_err(|error| format!("Failed to encode the screenshot: {error}"))?;
    missing.sort_unstable();
    missing.dedup();

    Ok(Shot { png, missing })
}

fn shown_tree(moment: &str) -> Result<Value, String> {
    let moment = if moment.is_empty() {
        u64::MAX.to_string()
    } else {
        moment.to_owned()
    };
    let reply = crate::dev::Dev::studio().request(
        "GET",
        &format!("/studio/history?moment={moment}"),
        None,
    )?;
    let mut look: Value = serde_json::from_str(&reply)
        .map_err(|error| format!("Failed to read the simulated phone's answer: {error}"))?;

    match look["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(look["frame"]["tree"].take()),
    }
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let flags = Flags::new("studio screenshot")
        .string("moment", "")
        .boolean("offline")
        .parse(arguments)?;
    let output = flags.rest.first().map_or(DEFAULT_OUTPUT, String::as_str);
    let shot = paint(&shown_tree(&flags.get("moment"))?, flags.flag("offline"))?;

    std::fs::write(Path::new(output), &shot.png)
        .map_err(|error| format!("Failed to write {output}: {error}"))?;

    for uri in &shot.missing {
        eprintln!("not drawn: {uri}");
    }

    println!("{output}");

    Ok(())
}
