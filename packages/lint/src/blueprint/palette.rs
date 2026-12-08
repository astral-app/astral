use serde::Serialize;
use serde_json::{Map, Value, json};

use super::spec::Api;

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub label: String,
    pub description: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub values: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Category {
    pub name: String,
    pub items: Vec<Item>,
}

fn item(label: &str, description: &str, kind: &str, values: Value) -> Item {
    Item {
        label: label.to_owned(),
        description: description.to_owned(),
        kind: kind.to_owned(),
        values: values.as_object().cloned().unwrap_or_default(),
    }
}

fn category(name: &str, items: Vec<Item>) -> Category {
    Category {
        name: name.to_owned(),
        items,
    }
}

pub fn palette(api: &Api) -> Vec<Category> {
    let statements = vec![
        item(
            "Local variable",
            "local name = value",
            "local",
            json!({ "names": "value", "count": 1 }),
        ),
        item(
            "Set",
            "target = value",
            "assign",
            json!({ "targets": 1, "count": 1 }),
        ),
        item(
            "Update",
            "target += value",
            "compound",
            json!({ "operator": "+=" }),
        ),
        item("Call", "Calls a function", "call", json!({ "count": 0 })),
        item(
            "Call method",
            "object:method(...)",
            "method",
            json!({ "name": "method", "count": 0 }),
        ),
        item("Return", "Returns values", "return", json!({ "count": 1 })),
    ];
    let control = vec![
        item(
            "If",
            "Runs a branch when a condition holds",
            "if",
            json!({ "count": 1, "otherwise": false }),
        ),
        item("While", "Loops while a condition holds", "while", json!({})),
        item(
            "Repeat until",
            "Loops until a condition holds",
            "repeat",
            json!({}),
        ),
        item(
            "For range",
            "for i = 1, 10",
            "numeric_for",
            json!({ "variable": "i", "start": "1", "finish": "10" }),
        ),
        item(
            "For in",
            "for key, value in pairs(t)",
            "generic_for",
            json!({ "names": "key, value", "count": 1, "v1": "pairs(t)" }),
        ),
        item(
            "For each",
            "for list as item",
            "as_for",
            json!({ "name": "item" }),
        ),
        item("Do", "A block of its own", "do", json!({})),
        item("Break", "Leaves the loop", "break", json!({})),
        item(
            "Continue",
            "Skips to the next loop round",
            "continue",
            json!({}),
        ),
    ];
    let functions = vec![
        item(
            "Local function",
            "local fn name()",
            "local_function",
            json!({ "name": "helper", "params": "" }),
        ),
        item(
            "Function",
            "fn table.name()",
            "function",
            json!({ "name": "M.name", "params": "" }),
        ),
        item(
            "Function value",
            "fn() ... end",
            "closure",
            json!({ "params": "" }),
        ),
        item(
            "Class",
            "class Name ... end",
            "class",
            json!({ "name": "Thing", "local": false }),
        ),
        item(
            "Lambda",
            "|x| -> x",
            "lambda",
            json!({ "params": "x", "result": "x" }),
        ),
    ];
    let values = vec![
        item(
            "Call value",
            "A call whose result you use",
            "call_value",
            json!({ "count": 0 }),
        ),
        item(
            "Method value",
            "object:method(...) as a value",
            "method_value",
            json!({ "name": "method", "count": 0 }),
        ),
        item(
            "Table",
            "{ key = value }",
            "table",
            json!({ "keys": "key" }),
        ),
        item(
            "Operator",
            "a + b, a == b, a and b",
            "binary",
            json!({ "operator": "+" }),
        ),
        item(
            "Not / negate / length",
            "not a, -a, #a",
            "unary",
            json!({ "operator": "not" }),
        ),
        item("Field", "table.field", "member", json!({ "name": "field" })),
        item("Index", "table[key]", "index", json!({})),
        item("New", "new Class(...)", "new", json!({ "count": 0 })),
        item(
            "Text",
            "$\"Hello {}\"",
            "interpolated",
            json!({ "template": "Hello {}" }),
        ),
    ];
    let sdk = api
        .iter()
        .map(|(path, parameters)| {
            item(
                path.strip_prefix("astral.").unwrap_or(path),
                &format!("{path}({})", parameters.join(", ")),
                "call",
                json!({ "callee": path, "count": parameters.len() }),
            )
        })
        .collect();
    vec![
        category("Statements", statements),
        category("Control", control),
        category("Functions", functions),
        category("Values", values),
        category("astral API", sdk),
    ]
}
