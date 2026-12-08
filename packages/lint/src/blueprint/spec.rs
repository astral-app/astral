use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Map, Value, json};

use super::graph::{count, flag, text};

pub type Api = BTreeMap<String, Vec<String>>;

const FLOW: &str = "#6b7280";
const CONTROL: &str = "#0891b2";
const CALL: &str = "#2563eb";
const API_CALL: &str = "#c2410c";
const FUNCTION: &str = "#7c3aed";
const DATA: &str = "#059669";
const ROOT: &str = "#5865f2";

pub const COMPOUND_OPERATORS: [&str; 12] = [
    "+=", "-=", "*=", "/=", "//=", "%=", "^=", "..=", "|=", "&=", "<<=", "??=",
];
pub const BINARY_OPERATORS: [&str; 23] = [
    "+", "-", "*", "/", "//", "%", "^", "..", "==", "!=", "~=", "<", "<=", ">", ">=", "and", "or",
    "??", "&", "|", "<<", ">>", "~",
];
pub const UNARY_OPERATORS: [&str; 5] = ["not", "-", "#", "~", "!"];

#[derive(Debug, Clone, Serialize)]
pub struct Control {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub default: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub rerender: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Pin {
    pub name: String,
    pub label: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldSpec {
    pub name: String,
    pub label: String,
    pub control: Control,
}

#[derive(Debug, Clone, Serialize)]
pub struct Spec {
    pub title: String,
    pub color: &'static str,
    pub role: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub fields: Vec<FieldSpec>,
    pub inputs: Vec<Pin>,
    pub outputs: Vec<Pin>,
}

fn code() -> Option<Control> {
    Some(Control {
        kind: "code",
        default: json!(""),
        options: Vec::new(),
        rerender: false,
    })
}

fn data(name: &str, label: &str) -> Pin {
    Pin {
        name: name.to_owned(),
        label: label.to_owned(),
        kind: "any",
        control: code(),
    }
}

fn exec(name: &str, label: &str) -> Pin {
    Pin {
        name: name.to_owned(),
        label: label.to_owned(),
        kind: "exec",
        control: None,
    }
}

fn value_out() -> Pin {
    Pin {
        name: "value".to_owned(),
        label: String::new(),
        kind: "any",
        control: None,
    }
}

fn field(name: &str, label: &str, kind: &'static str, rerender: bool) -> FieldSpec {
    let default = match kind {
        "number" => json!(0),
        "boolean" => json!(false),
        _ => json!(""),
    };
    FieldSpec {
        name: name.to_owned(),
        label: label.to_owned(),
        control: Control {
            kind,
            default,
            options: Vec::new(),
            rerender,
        },
    }
}

fn select(name: &str, label: &str, options: &[&str]) -> FieldSpec {
    FieldSpec {
        name: name.to_owned(),
        label: label.to_owned(),
        control: Control {
            kind: "select",
            default: json!(options[0]),
            options: options.iter().map(|option| (*option).to_owned()).collect(),
            rerender: false,
        },
    }
}

fn numbered(prefix: &str, label: &str, total: usize) -> Vec<Pin> {
    (1..=total)
        .map(|index| data(&format!("{prefix}{index}"), &format!("{label} {index}")))
        .collect()
}

fn labelled(prefix: &str, labels: &[String], total: usize) -> Vec<Pin> {
    (1..=total)
        .map(|index| {
            let label = labels
                .get(index - 1)
                .cloned()
                .unwrap_or_else(|| format!("argument {index}"));
            data(&format!("{prefix}{index}"), &label)
        })
        .collect()
}

pub fn api_callee<'a>(
    values: &Map<String, Value>,
    linked: bool,
    api: &'a Api,
) -> Option<(String, &'a Vec<String>)> {
    if linked {
        return None;
    }
    let callee = text(values, "callee");
    api.get(callee.trim())
        .map(|parameters| (callee.trim().to_owned(), parameters))
}

fn statement(mut spec: Spec, terminal: bool) -> Spec {
    spec.inputs.insert(0, exec("exec", ""));
    if !terminal {
        spec.outputs.push(exec("next", ""));
    }
    spec
}

fn spec(title: &str, color: &'static str, role: &'static str) -> Spec {
    Spec {
        title: title.to_owned(),
        color,
        role,
        note: None,
        fields: Vec::new(),
        inputs: Vec::new(),
        outputs: Vec::new(),
    }
}

fn call_spec(kind: &str, values: &Map<String, Value>, callee_linked: bool, api: &Api) -> Spec {
    let total = count(values, "count");
    let mut built = if kind.starts_with("method") {
        let mut built = spec(&format!(":{}", text(values, "name")), CALL, "data");
        built.fields.push(field("name", "Method", "text", false));
        built.inputs.push(data("object", "object"));
        built.inputs.extend(numbered("a", "argument", total));
        built
    } else if let Some((path, parameters)) = api_callee(values, callee_linked, api) {
        let mut built = spec(&path, API_CALL, "data");
        built.inputs.extend(labelled("a", parameters, total));
        built
    } else {
        let mut built = spec("Call", CALL, "data");
        built.inputs.push(data("callee", "function"));
        built.inputs.extend(numbered("a", "argument", total));
        built
    };
    built
        .fields
        .push(field("count", "Arguments", "number", true));
    built
}

fn table_pins(keys: &str) -> Vec<Pin> {
    let mut pins = Vec::new();
    let mut position = 0;
    for (index, key) in table_keys(keys).iter().enumerate() {
        let number = index + 1;
        match key.as_str() {
            "#" => {
                position += 1;
                pins.push(data(&format!("f{number}"), &format!("[{position}]")));
            }
            "[]" => {
                pins.push(data(&format!("k{number}"), "key"));
                pins.push(data(&format!("f{number}"), "value"));
            }
            name => pins.push(data(&format!("f{number}"), name)),
        }
    }
    pins
}

pub fn table_keys(keys: &str) -> Vec<String> {
    if keys.trim().is_empty() {
        return Vec::new();
    }
    keys.split(',').map(|key| key.trim().to_owned()).collect()
}

pub fn template_holes(template: &str) -> usize {
    template.matches("{}").count()
}

pub fn spec_of(kind: &str, values: &Map<String, Value>, callee_linked: bool, api: &Api) -> Spec {
    let total = count(values, "count");
    match kind {
        "chunk" => {
            let mut built = spec("main.lua", ROOT, "root");
            built.outputs.push(exec("body", ""));
            built
        }
        "local" => {
            let mut built = spec(
                &format!("local {}", text(values, "names")),
                FLOW,
                "statement",
            );
            built.fields.push(field("names", "Names", "text", false));
            built.fields.push(field("count", "Values", "number", true));
            built.inputs.extend(numbered("v", "value", total));
            statement(built, false)
        }
        "assign" => {
            let mut built = spec("Set", FLOW, "statement");
            built
                .fields
                .push(field("targets", "Targets", "number", true));
            built.fields.push(field("count", "Values", "number", true));
            built
                .inputs
                .extend(numbered("t", "target", count(values, "targets")));
            built.inputs.extend(numbered("v", "value", total));
            statement(built, false)
        }
        "compound" => {
            let mut built = spec(
                &format!("Update {}", text(values, "operator")),
                FLOW,
                "statement",
            );
            built
                .fields
                .push(select("operator", "Operator", &COMPOUND_OPERATORS));
            built.inputs.push(data("target", "target"));
            built.inputs.push(data("value", "value"));
            statement(built, false)
        }
        "call" | "method" => {
            let mut built = call_spec(kind, values, callee_linked, api);
            built.role = "statement";
            statement(built, false)
        }
        "call_value" | "method_value" => {
            let mut built = call_spec(kind, values, callee_linked, api);
            built.outputs.push(value_out());
            built
        }
        "do" => {
            let mut built = spec("Do", CONTROL, "statement");
            built.outputs.push(exec("body", "body"));
            statement(built, false)
        }
        "while" => {
            let mut built = spec("While", CONTROL, "statement");
            built.inputs.push(data("condition", "condition"));
            built.outputs.push(exec("body", "loop"));
            statement(built, false)
        }
        "repeat" => {
            let mut built = spec("Repeat until", CONTROL, "statement");
            built.inputs.push(data("condition", "until"));
            built.outputs.push(exec("body", "loop"));
            statement(built, false)
        }
        "if" => {
            let mut built = spec("If", CONTROL, "statement");
            built
                .fields
                .push(field("count", "Conditions", "number", true));
            built
                .fields
                .push(field("otherwise", "Else", "boolean", true));
            built.inputs.extend(numbered("c", "condition", total));
            for index in 1..=total {
                let label = if index == 1 {
                    "then".to_owned()
                } else {
                    format!("elseif {index}")
                };
                built.outputs.push(exec(&format!("then{index}"), &label));
            }
            if flag(values, "otherwise") {
                built.outputs.push(exec("else", "else"));
            }
            statement(built, false)
        }
        "numeric_for" => {
            let mut built = spec(
                &format!("For {}", text(values, "variable")),
                CONTROL,
                "statement",
            );
            built
                .fields
                .push(field("variable", "Variable", "text", false));
            built.inputs.push(data("start", "from"));
            built.inputs.push(data("finish", "to"));
            built.inputs.push(data("step", "step"));
            built.outputs.push(exec("body", "loop"));
            statement(built, false)
        }
        "generic_for" => {
            let mut built = spec(
                &format!("For {} in", text(values, "names")),
                CONTROL,
                "statement",
            );
            built.fields.push(field("names", "Names", "text", false));
            built.fields.push(field("count", "Values", "number", true));
            built.inputs.extend(numbered("v", "value", total));
            built.outputs.push(exec("body", "loop"));
            statement(built, false)
        }
        "as_for" => {
            let mut built = spec(
                &format!("For each {}", text(values, "name")),
                CONTROL,
                "statement",
            );
            built.fields.push(field("name", "Name", "text", false));
            built.inputs.push(data("list", "list"));
            built.outputs.push(exec("body", "loop"));
            statement(built, false)
        }
        "class" => {
            let prefix = if flag(values, "local") {
                "local class"
            } else {
                "class"
            };
            let mut built = spec(
                &format!("{prefix} {}", text(values, "name")),
                FUNCTION,
                "statement",
            );
            built.fields.push(field("name", "Name", "text", false));
            built.fields.push(field("local", "Local", "boolean", false));
            built.inputs.push(data("parent", "extends"));
            built.outputs.push(exec("body", "members"));
            statement(built, false)
        }
        "function" | "local_function" => {
            let prefix = if kind == "local_function" {
                "local fn"
            } else {
                "fn"
            };
            let mut built = spec(
                &format!("{prefix} {}", text(values, "name")),
                FUNCTION,
                "statement",
            );
            built.fields.push(field("name", "Name", "text", false));
            built
                .fields
                .push(field("params", "Parameters", "text", false));
            built.outputs.push(exec("body", "body"));
            statement(built, false)
        }
        "return" => {
            let mut built = spec("Return", CONTROL, "statement");
            built.fields.push(field("count", "Values", "number", true));
            built.inputs.extend(numbered("v", "value", total));
            statement(built, true)
        }
        "break" => statement(spec("Break", CONTROL, "statement"), true),
        "continue" => statement(spec("Continue", CONTROL, "statement"), true),
        "goto" | "label" => {
            let title = if kind == "goto" { "Go to" } else { "Label" };
            let mut built = spec(title, CONTROL, "statement");
            built.fields.push(field("label", "Label", "text", false));
            statement(built, kind == "goto")
        }
        "closure" => {
            let mut built = spec("Function", FUNCTION, "data");
            built
                .fields
                .push(field("params", "Parameters", "text", false));
            built.outputs.push(value_out());
            built.outputs.push(exec("body", "body"));
            built
        }
        "lambda" => {
            let mut built = spec(
                &format!("|{}| ->", text(values, "params")),
                FUNCTION,
                "data",
            );
            built
                .fields
                .push(field("params", "Parameters", "text", false));
            built.inputs.push(data("result", "result"));
            built.outputs.push(value_out());
            built
        }
        "table" => {
            let mut built = spec("Table", DATA, "data");
            built.fields.push(field("keys", "Keys", "text", true));
            built.inputs.extend(table_pins(&text(values, "keys")));
            built.outputs.push(value_out());
            built
        }
        "binary" => {
            let mut built = spec(&text(values, "operator"), DATA, "data");
            built
                .fields
                .push(select("operator", "Operator", &BINARY_OPERATORS));
            built.inputs.push(data("left", "left"));
            built.inputs.push(data("right", "right"));
            built.outputs.push(value_out());
            built
        }
        "unary" => {
            let mut built = spec(&text(values, "operator"), DATA, "data");
            built
                .fields
                .push(select("operator", "Operator", &UNARY_OPERATORS));
            built.inputs.push(data("operand", "value"));
            built.outputs.push(value_out());
            built
        }
        "index" => {
            let mut built = spec("Index", DATA, "data");
            built.inputs.push(data("object", "table"));
            built.inputs.push(data("key", "key"));
            built.outputs.push(value_out());
            built
        }
        "member" => {
            let mut built = spec(&format!(".{}", text(values, "name")), DATA, "data");
            built.fields.push(field("name", "Field", "text", false));
            built.inputs.push(data("object", "table"));
            built.outputs.push(value_out());
            built
        }
        "interpolated" => {
            let template = text(values, "template");
            let mut built = spec("Text", DATA, "data");
            built
                .fields
                .push(field("template", "Template ({} = value)", "text", true));
            built
                .inputs
                .extend(numbered("p", "value", template_holes(&template)));
            built.outputs.push(value_out());
            built
        }
        "new" => {
            let mut built = spec("new", CALL, "data");
            built
                .fields
                .push(field("count", "Arguments", "number", true));
            built.inputs.push(data("class", "class"));
            built.inputs.extend(numbered("a", "argument", total));
            built.outputs.push(value_out());
            built
        }
        "paren" => {
            let mut built = spec("( )", DATA, "data");
            built.inputs.push(data("inner", "value"));
            built.outputs.push(value_out());
            built
        }
        _ => spec(kind, FLOW, "unknown"),
    }
}
