use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

#[derive(Serialize, Deserialize)]
enum Node {
    Null,
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    Text(String),
    List(Vec<Node>),
    Table(Vec<(String, Node)>),
}

#[derive(Serialize, Deserialize)]
struct Cached {
    source: [u8; 32],
    root: Node,
}

fn node(value: &Value) -> Node {
    match value {
        Value::Null => Node::Null,
        Value::Bool(flag) => Node::Bool(*flag),
        Value::Number(number) => number
            .as_i64()
            .map(Node::Signed)
            .or_else(|| number.as_u64().map(Node::Unsigned))
            .unwrap_or_else(|| Node::Float(number.as_f64().unwrap_or_default())),
        Value::String(text) => Node::Text(text.clone()),
        Value::Array(items) => Node::List(items.iter().map(node).collect()),
        Value::Object(fields) => Node::Table(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), node(value)))
                .collect(),
        ),
    }
}

fn value(node: Node) -> Value {
    match node {
        Node::Null => Value::Null,
        Node::Bool(flag) => Value::Bool(flag),
        Node::Signed(number) => Value::from(number),
        Node::Unsigned(number) => Value::from(number),
        Node::Float(number) => Number::from_f64(number).map_or(Value::Null, Value::Number),
        Node::Text(text) => Value::String(text),
        Node::List(items) => Value::Array(items.into_iter().map(value).collect()),
        Node::Table(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, field)| (key, value(field)))
                .collect::<Map<_, _>>(),
        ),
    }
}

pub fn encode(source: [u8; 32], root: &Value) -> Vec<u8> {
    postcard::to_stdvec(&Cached {
        source,
        root: node(root),
    })
    .unwrap_or_default()
}

pub fn decode(source: [u8; 32], bytes: &[u8]) -> Option<Value> {
    postcard::from_bytes::<Cached>(bytes)
        .ok()
        .filter(|cached| cached.source == source)
        .map(|cached| value(cached.root))
}
