use serde::Deserialize;
use serde_json::Value;

use super::rename;
use super::text::{self, TextPart};
use crate::syntax::tree::{Block, Expression};
use crate::syntax::{parse, parse_expression, print};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    Set {
        pointer: String,
        lua: String,
    },
    Text {
        pointer: String,
        text: String,
    },
    /// Text with values put into it.
    Phrase {
        pointer: String,
        parts: Vec<TextPart>,
    },
    Name {
        pointer: String,
        name: String,
    },
    Insert {
        block: String,
        index: usize,
        lua: String,
    },
    Field {
        pointer: String,
        lua: String,
    },
    Argument {
        pointer: String,
        lua: String,
    },
    Remove {
        pointer: String,
    },
    Unwrap {
        pointer: String,
    },
    Move {
        pointer: String,
        block: String,
        index: usize,
    },
    Replace {
        pointer: String,
        lua: String,
    },
    Otherwise {
        pointer: String,
    },
    OrIf {
        pointer: String,
    },
}

fn tree_of(source: &str) -> Result<Value, String> {
    serde_json::to_value(parse(source)?).map_err(|error| error.to_string())
}

fn printed(tree: Value, source: &str) -> Result<String, String> {
    let block: Block = serde_json::from_value(tree).map_err(|error| error.to_string())?;
    Ok(print(&block, Some(source)))
}

pub fn apply(source: &str, edits: &[Edit]) -> Result<String, String> {
    let mut source = source.to_owned();
    let mut tree = tree_of(&source)?;
    let mut changed = false;

    for edit in edits {
        if let Edit::Name { pointer, name } = edit
            && let Some((statement, index)) = rename::binding(pointer)
        {
            if changed {
                source = printed(tree, &source)?;
                tree = tree_of(&source)?;
            }

            source = rename::local(&source, slot(&mut tree, statement)?, index, name)?;
            tree = tree_of(&source)?;
            changed = false;
        } else {
            apply_one(&mut tree, edit)?;
            changed = true;
        }
    }

    if changed {
        printed(tree, &source)
    } else {
        Ok(source)
    }
}

fn expression(lua: &str) -> Result<Value, String> {
    let parsed = parse_expression(lua).map_err(|error| format!("{lua}: {error}"))?;
    let mut value = serde_json::to_value(parsed).map_err(|error| error.to_string())?;
    strip_spans(&mut value);
    Ok(value)
}

fn shifted_after_removal(block: &str, parent: &str, removed: usize) -> String {
    let Some(rest) = block
        .strip_prefix(parent)
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return block.to_owned();
    };

    let (head, tail) = rest.split_once('/').unwrap_or((rest, ""));

    match head.parse::<usize>() {
        Ok(position) if position > removed => {
            let separator = if tail.is_empty() { "" } else { "/" };
            format!("{parent}/{}{separator}{tail}", position - 1)
        }
        _ => block.to_owned(),
    }
}

fn statements(lua: &str) -> Result<Vec<Value>, String> {
    let parsed = parse(lua).map_err(|error| format!("{lua}: {error}"))?;
    parsed
        .statements
        .into_iter()
        .map(|statement| {
            let mut value = serde_json::to_value(statement).map_err(|error| error.to_string())?;
            strip_spans(&mut value);
            Ok(value)
        })
        .collect()
}

fn strip_spans(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("span");
            object.values_mut().for_each(strip_spans);
        }
        Value::Array(items) => items.iter_mut().for_each(strip_spans),
        _ => {}
    }
}

fn split(pointer: &str) -> Result<(&str, usize), String> {
    let (parent, last) = pointer
        .rsplit_once('/')
        .ok_or_else(|| format!("{pointer}: not inside a list"))?;
    let index = last
        .parse()
        .map_err(|_| format!("{pointer}: not inside a list"))?;
    Ok((parent, index))
}

fn slot<'a>(tree: &'a mut Value, pointer: &str) -> Result<&'a mut Value, String> {
    tree.pointer_mut(pointer)
        .ok_or_else(|| format!("{pointer}: nothing there"))
}

fn list<'a>(tree: &'a mut Value, pointer: &str) -> Result<&'a mut Vec<Value>, String> {
    slot(tree, pointer)?
        .as_array_mut()
        .ok_or_else(|| format!("{pointer}: not a list"))
}

fn is_return(statement: &Value) -> bool {
    statement["kind"] == "return"
}

fn end_with_return(statements: &mut Vec<Value>) -> Result<(), String> {
    let mut returns = (0..statements.len()).filter(|index| is_return(&statements[*index]));
    let first = returns.next();

    if returns.next().is_some() {
        return Err(
            "These steps already finish with a result, and they can only do that once.".into(),
        );
    }

    if let Some(at) = first {
        let last = statements.remove(at);
        statements.push(last);
    }

    Ok(())
}

fn forget_spans(tree: &mut Value, pointer: &str) {
    let parts: Vec<&str> = pointer.split('/').collect();

    for end in 1..=parts.len() {
        if end >= 2 && parts[end - 2] == "statements" {
            let prefix = parts[..end].join("/");

            if let Some(Value::Object(statement)) = tree.pointer_mut(&prefix) {
                statement.remove("span");
            }
        }
    }
}

fn says(written: &Value, parts: &[TextPart]) -> bool {
    serde_json::from_value(written.clone())
        .ok()
        .and_then(|written| text::parts(&written))
        .is_some_and(|current| current == parts)
}

fn write_text(tree: &mut Value, pointer: &str, parts: &[TextPart]) -> Result<(), String> {
    let written = slot(tree, pointer)?;

    if !says(written, parts) {
        *written = expression(&text::phrase(parts))?;
        forget_spans(tree, pointer);
    }

    Ok(())
}

fn apply_one(tree: &mut Value, edit: &Edit) -> Result<(), String> {
    match edit {
        Edit::Set { pointer, lua } => {
            *slot(tree, pointer)? = expression(lua)?;
            forget_spans(tree, pointer);
        }
        Edit::Text { pointer, text } => {
            write_text(tree, pointer, &[TextPart::Text { text: text.clone() }])?;
        }
        Edit::Phrase { pointer, parts } => write_text(tree, pointer, parts)?,
        Edit::Name { pointer, name } => {
            *slot(tree, pointer)? = Value::String(name.clone());
            forget_spans(tree, pointer);
        }
        Edit::Insert { block, index, lua } => {
            let added = statements(lua)?;
            let target = list(tree, &format!("{block}/statements"))?;
            let at = (*index).min(target.len());
            target.splice(at..at, added);
            end_with_return(target)?;
            forget_spans(tree, block);
        }
        Edit::Field { pointer, lua } => {
            let table = expression(&format!("{{{lua}}}"))?;
            let fields = table["fields"].as_array().cloned().unwrap_or_default();
            list(tree, pointer)?.extend(fields);
            forget_spans(tree, pointer);
        }
        Edit::Argument { pointer, lua } => {
            let (parent, index) = split(pointer)?;
            let value = expression(lua)?;
            let arguments = list(tree, parent)?;
            let nil = serde_json::to_value(Expression::Nil).map_err(|error| error.to_string())?;

            while arguments.len() < index {
                arguments.push(nil.clone());
            }

            if index < arguments.len() {
                arguments[index] = value;
            } else {
                arguments.push(value);
            }

            forget_spans(tree, pointer);
        }
        Edit::Remove { pointer } => {
            let (parent, index) = split(pointer)?;
            let items = list(tree, parent)?;

            if index >= items.len() {
                return Err(format!("{pointer}: nothing there"));
            }

            items.remove(index);
            forget_spans(tree, parent);
        }
        Edit::Unwrap { pointer } => {
            let inner = slot(tree, &format!("{pointer}/object"))?.take();
            *slot(tree, pointer)? = inner;
            forget_spans(tree, pointer);
        }
        Edit::Move {
            pointer,
            block,
            index,
        } => {
            let (parent, from) = split(pointer)?;

            let moved = {
                let items = list(tree, parent)?;

                if from >= items.len() {
                    return Err(format!("{pointer}: nothing there"));
                }

                items.remove(from)
            };

            forget_spans(tree, parent);
            let block = shifted_after_removal(block, parent, from);
            let destination = format!("{block}/statements");
            let mut at = *index;

            if destination == parent && at > from {
                at -= 1;
            }

            let target = list(tree, &destination)?;
            let at = at.min(target.len());
            target.insert(at, moved);
            end_with_return(target)?;
            forget_spans(tree, &block);
        }
        Edit::Replace { pointer, lua } => {
            let added = statements(lua)?;
            let (parent, index) = split(pointer)?;
            let items = list(tree, parent)?;

            if index >= items.len() {
                return Err(format!("{pointer}: nothing there"));
            }

            items.splice(index..=index, added);
            end_with_return(items)?;
            forget_spans(tree, parent);
        }
        Edit::Otherwise { pointer } => {
            let empty =
                serde_json::to_value(Block::default()).map_err(|error| error.to_string())?;
            slot(tree, pointer)?
                .as_object_mut()
                .ok_or_else(|| format!("{pointer}: not a check"))?
                .insert("otherwise".into(), empty);
            forget_spans(tree, pointer);
        }
        Edit::OrIf { pointer } => {
            let branch = serde_json::json!({
                "condition": expression("true")?,
                "body": serde_json::to_value(Block::default()).map_err(|error| error.to_string())?,
            });
            list(tree, &format!("{pointer}/branches"))?.push(branch);
            forget_spans(tree, pointer);
        }
    }

    Ok(())
}
