use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::{Tree, child_path, draw, visible_children};

type Props = Map<String, Value>;

struct Rules(Vec<String>);

impl Rules {
    fn add(&mut self, name: &str, value: Option<String>) {
        if let Some(value) = value {
            self.0.push(format!("{name}:{value}"));
        }
    }

    fn set(&mut self, name: &str, value: &str) {
        self.0.push(format!("{name}:{value}"));
    }
}

fn number(props: &Props, name: &str) -> Option<f64> {
    props.get(name).and_then(Value::as_f64)
}

fn text<'a>(props: &'a Props, name: &str) -> Option<&'a str> {
    props.get(name).and_then(Value::as_str)
}

fn flag(props: &Props, name: &str) -> bool {
    props.get(name) == Some(&Value::Bool(true))
}

fn pixels(props: &Props, name: &str) -> Option<String> {
    number(props, name).map(|value| format!("{value}px"))
}

fn edges(value: Option<&Value>) -> [f64; 4] {
    match value.and_then(Value::as_array) {
        Some(items) if items.len() == 4 => {
            std::array::from_fn(|index| items[index].as_f64().unwrap_or(f64::NAN))
        }
        _ => [0.0; 4],
    }
}

fn quad(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::Number(number) => number.as_f64().map(|value| format!("{value}px")),
        Value::Array(items) if items.len() == 4 => {
            let [left, top, right, bottom] = edges(value);
            Some(format!("{top}px {right}px {bottom}px {left}px"))
        }
        _ => None,
    }
}

fn size(props: &Props, name: &str) -> Option<String> {
    if text(props, name) == Some("fill") {
        Some("100%".to_owned())
    } else {
        pixels(props, name)
    }
}

fn centered(gravity: &str) -> bool {
    gravity.split('|').any(|part| part.starts_with("center"))
}

pub fn is_text(tree: &Tree) -> bool {
    tree.kind == "text" || tree.kind == "input"
}

pub fn is_picture(tree: &Tree) -> bool {
    tree.kind == "image" || tree.kind == "player"
}

fn absolute(props: &Props, rules: &mut Rules) {
    let [left, top, right, bottom] = edges(props.get("margin"));
    let gravity = text(props, "gravity").unwrap_or("top|start");
    let fills_width = text(props, "width") == Some("fill");
    let fills_height = text(props, "height") == Some("fill");
    let at_end = gravity.contains("end");
    let at_bottom = gravity.contains("bottom");

    rules.set("position", "absolute");

    if fills_width || !at_end {
        rules.set("left", &format!("{left}px"));
    }

    if fills_width || at_end {
        rules.set("right", &format!("{right}px"));
    }

    if fills_height || !at_bottom {
        rules.set("top", &format!("{top}px"));
    }

    if fills_height || at_bottom {
        rules.set("bottom", &format!("{bottom}px"));
    }

    if !fills_width && centered(gravity) && !at_end {
        rules.set("left", "50%");
        rules.set("translate", "-50% 0");
    }
}

fn transform(props: &Props) -> Option<String> {
    let mut parts = Vec::new();
    let translate_x = number(props, "translateX");
    let translate_y = number(props, "translateY");

    if translate_x.is_some() || translate_y.is_some() {
        parts.push(format!(
            "translate({}px, {}px)",
            translate_x.unwrap_or(0.0),
            translate_y.unwrap_or(0.0)
        ));
    }

    if let Some(scale) = number(props, "scaleFactor").filter(|scale| *scale != 1.0) {
        parts.push(format!("scale({scale})"));
    }

    if let Some(rotation) = number(props, "rotation").filter(|rotation| *rotation != 0.0) {
        parts.push(format!("rotate({rotation}deg)"));
    }

    (!parts.is_empty()).then(|| parts.join(" "))
}

fn corners(props: &Props, rules: &mut Rules) {
    rules.add("border-top-left-radius", pixels(props, "radiusTopLeft"));
    rules.add("border-top-right-radius", pixels(props, "radiusTopRight"));
    rules.add(
        "border-bottom-left-radius",
        pixels(props, "radiusBottomLeft"),
    );
    rules.add(
        "border-bottom-right-radius",
        pixels(props, "radiusBottomRight"),
    );
}

fn border(props: &Props, rules: &mut Rules) {
    let Some(width) = number(props, "borderWidth").filter(|width| *width > 0.0) else {
        return;
    };

    let line = format!(
        "{width}px solid {}",
        text(props, "borderColor").unwrap_or("transparent")
    );

    if !props.get("borderSides").is_some_and(Value::is_array) {
        rules.set("border", &line);
        return;
    }

    let [top, right, bottom, left] = edges(props.get("borderSides"));

    for (side, value) in [
        ("left", left),
        ("top", top),
        ("right", right),
        ("bottom", bottom),
    ] {
        if value != 0.0 && !value.is_nan() {
            rules.set(&format!("border-{side}"), &line);
        }
    }
}

fn self_alignment(props: &Props, rules: &mut Rules) {
    let Some(gravity) = text(props, "gravity").filter(|gravity| !gravity.is_empty()) else {
        return;
    };

    if flag(props, "absolute") {
        return;
    }

    let along = |end: &str| {
        if gravity.contains(end) {
            "end"
        } else if centered(gravity) {
            "center"
        } else {
            "start"
        }
    };

    rules.set("justify-self", along("end"));
    rules.set("align-self", along("bottom"));
}

fn gradient_color(value: &Value) -> String {
    let Some(packed) = value.as_f64() else {
        return match value {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
    };

    let packed = packed as i64 as u32;
    let [alpha, red, green, blue] = packed.to_be_bytes();

    format!("rgb({red} {green} {blue} / {})", f64::from(alpha) / 255.0)
}

fn gradient(props: &Props) -> Option<String> {
    let gradient = props.get("backgroundGradient")?;

    let (colors, angle) = match gradient {
        Value::Array(colors) => (Some(colors), None),
        Value::Object(details) => (
            details.get("colors").and_then(Value::as_array),
            number(details, "angle"),
        ),
        _ => return None,
    };

    let colors: Vec<String> = colors.into_iter().flatten().map(gradient_color).collect();

    if colors.len() < 2 {
        return None;
    }

    let across = text(props, "backgroundGradientAxis") == Some("horizontal");
    let angle = angle.unwrap_or(if across { 90.0 } else { 180.0 });

    Some(format!(
        "linear-gradient({angle}deg, {})",
        colors.join(", ")
    ))
}

fn layout(tree: &Tree, rules: &mut Rules) {
    if tree.kind == "stack" || tree.kind == "navigator" {
        rules.set("display", "grid");
    } else if !is_text(tree) {
        let row = text(&tree.props, "direction") == Some("row") || tree.kind == "hscroll";
        rules.set("display", "flex");
        rules.set("flex-direction", if row { "row" } else { "column" });
    }

    if tree.kind == "list" || tree.kind == "scroll" {
        rules.set("overflow-y", "auto");
    }

    if tree.kind == "hscroll" {
        rules.set("overflow-x", "auto");
    }

    if tree.kind == "flow" {
        rules.set("flex-wrap", "wrap");
    }
}

fn justify(value: &str) -> Option<&'static str> {
    Some(match value {
        "start" => "flex-start",
        "end" => "flex-end",
        "center" => "center",
        "between" | "space-between" => "space-between",
        "around" | "space-around" => "space-around",
        "evenly" => "space-evenly",
        _ => return None,
    })
}

fn align(value: &str) -> Option<&'static str> {
    Some(match value {
        "start" => "flex-start",
        "end" => "flex-end",
        "center" => "center",
        "stretch" => "stretch",
        "baseline" => "baseline",
        _ => return None,
    })
}

fn sizing(props: &Props, rules: &mut Rules) {
    let [left, top, right, bottom] = edges(props.get("margin"));
    let absolute = flag(props, "absolute");

    rules.add(
        "justify-content",
        text(props, "justify").and_then(justify).map(str::to_owned),
    );
    rules.add(
        "align-items",
        text(props, "align").and_then(align).map(str::to_owned),
    );
    rules.add(
        "flex",
        number(props, "flex")
            .filter(|flex| *flex > 0.0)
            .map(|flex| {
                let basis = if text(props, "flexBasis") == Some("auto") {
                    "auto"
                } else {
                    "0"
                };

                format!("{flex} 1 {basis}")
            }),
    );

    if absolute && text(props, "width") == Some("fill") {
        rules.set("width", &format!("calc(100% - {}px)", left + right));
    } else {
        rules.add("width", size(props, "width"));
    }

    if absolute && text(props, "height") == Some("fill") {
        rules.set("height", &format!("calc(100% - {}px)", top + bottom));
    } else {
        rules.add("height", size(props, "height"));
    }
}

fn is_animated_dimmer(props: &Props) -> bool {
    props.contains_key("worklet")
        && flag(props, "absolute")
        && text(props, "pointerEvents") == Some("none")
}

fn paint(tree: &Tree, rules: &mut Rules) {
    let props = &tree.props;

    if is_picture(tree) {
        let fit = match text(props, "scale") {
            Some("fit") => "contain",
            Some("stretch") => "fill",
            _ => "cover",
        };

        rules.set("object-fit", fit);

        if draw::blurs(props) {
            rules.add(
                "filter",
                pixels(props, "contentBlur").map(|radius| format!("blur({radius})")),
            );
        }
    }

    if !is_animated_dimmer(props) {
        rules.add(
            "background-color",
            text(props, "background")
                .or_else(|| text(props, "bg"))
                .map(str::to_owned),
        );
    }

    rules.add("background-image", gradient(props));
    rules.add(
        "border-radius",
        number(props, "radius").map(|radius| format!("{}px", radius.min(9999.0))),
    );
    corners(props, rules);
    border(props, rules);
    rules.add("transform", transform(props));
    rules.add(
        "z-index",
        number(props, "zIndex").map(|value| value.to_string()),
    );
    rules.add(
        "opacity",
        number(props, "opacity").map(|value| value.to_string()),
    );
    rules.add("font-size", pixels(props, "fontSize"));
    rules.add(
        "font-weight",
        number(props, "fontWeight").map(|value| value.to_string()),
    );
    rules.add("color", text(props, "color").map(str::to_owned));
}

pub fn style(tree: &Tree) -> String {
    let props = &tree.props;
    let absolute = flag(props, "absolute");
    let mut rules = Rules(Vec::new());

    layout(tree, &mut rules);
    rules.set("flex-shrink", if flag(props, "shrink") { "1" } else { "0" });
    self_alignment(props, &mut rules);
    rules.set("position", "relative");

    if absolute {
        self::absolute(props, &mut rules);
    }

    if flag(props, "clip") {
        rules.set("overflow", "hidden");
    }

    if tree
        .children
        .iter()
        .any(|child| number(&child.props, "zIndex").is_some())
    {
        rules.set("isolation", "isolate");
    }

    rules.set(
        "min-width",
        &pixels(props, "minWidth").unwrap_or_else(|| "0".to_owned()),
    );
    rules.set(
        "min-height",
        &pixels(props, "minHeight").unwrap_or_else(|| "0".to_owned()),
    );
    rules.add("line-height", pixels(props, "lineHeight"));
    rules.add("gap", pixels(props, "gap"));
    rules.add("padding", quad(props.get("padding")));

    if !absolute {
        rules.add("margin", quad(props.get("margin")));
    }

    sizing(props, &mut rules);
    paint(tree, &mut rules);

    if let Some(lines) = number(props, "maxLines").filter(|lines| *lines > 0.0) {
        rules.set("display", "-webkit-box");
        rules.set("-webkit-box-orient", "vertical");
        rules.set("-webkit-line-clamp", &lines.to_string());
        rules.set("overflow", "hidden");
    }

    rules.0.join(";")
}

fn collect(tree: &Tree, path: &str, styles: &mut BTreeMap<String, String>) {
    styles.insert(path.to_owned(), style(tree));

    for (index, child) in visible_children(tree).iter().enumerate() {
        collect(child, &child_path(path, index), styles);
    }
}

pub fn styles(tree: &Tree) -> BTreeMap<String, String> {
    let mut styles = BTreeMap::new();
    collect(tree, "", &mut styles);
    styles
}
