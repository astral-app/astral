use core::ffi::c_int;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;

use crate::api::{HostFunction, Outcome};
use crate::handle::Lua;
use crate::shared_text::SharedText;

const VIEW_METATABLE: &str = "astral.data.view";
const READ_ONLY: &str = "astral.data views are read-only; astral.data.copy makes a table";

pub enum Frozen {
    Nil,
    Bool(bool),
    Integer(i64),
    Number(f64),
    Text(SharedText),
    List(Vec<Frozen>),
    Map(Vec<(String, Frozen)>),
}

pub struct TooLarge;

impl Frozen {
    pub fn from_json(value: &Value, budget: &mut usize) -> Result<Frozen, TooLarge> {
        let cost = match value {
            Value::String(text) => text.len() + 16,
            Value::Array(items) => items.len() * 16 + 16,
            Value::Object(fields) => fields.keys().map(|key| key.len() + 32).sum::<usize>() + 16,
            _ => 16,
        };

        *budget = budget.checked_sub(cost).ok_or(TooLarge)?;

        Ok(match value {
            Value::Null => Frozen::Nil,
            Value::Bool(flag) => Frozen::Bool(*flag),
            Value::Number(number) => number.as_i64().map_or_else(
                || Frozen::Number(number.as_f64().unwrap_or(0.0)),
                Frozen::Integer,
            ),
            Value::String(text) => Frozen::Text(SharedText::new(text)),
            Value::Array(items) => Frozen::List(
                items
                    .iter()
                    .map(|item| Frozen::from_json(item, budget))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Object(fields) => {
                let mut entries = fields
                    .iter()
                    .map(|(key, item)| Ok((key.clone(), Frozen::from_json(item, budget)?)))
                    .collect::<Result<Vec<_>, _>>()?;
                entries.sort_by(|left, right| left.0.cmp(&right.0));
                Frozen::Map(entries)
            }
        })
    }

    pub fn to_json(&self) -> Value {
        match self {
            Frozen::Nil => Value::Null,
            Frozen::Bool(flag) => Value::Bool(*flag),
            Frozen::Integer(number) => Value::from(*number),
            Frozen::Number(number) => Value::from(*number),
            Frozen::Text(text) => Value::String(text.as_str().to_owned()),
            Frozen::List(items) => Value::Array(items.iter().map(Frozen::to_json).collect()),
            Frozen::Map(entries) => Value::Object(
                entries
                    .iter()
                    .map(|(key, item)| (key.clone(), item.to_json()))
                    .collect(),
            ),
        }
    }

    fn field(&self, key: &str) -> Option<(usize, &Frozen)> {
        let Frozen::Map(entries) = self else {
            return None;
        };

        let position = entries
            .binary_search_by(|(name, _)| name.as_str().cmp(key))
            .ok()?;

        Some((position, &entries[position].1))
    }
}

struct View {
    root: Arc<Frozen>,
    node: *const Frozen,
}

impl View {
    fn node(&self) -> &Frozen {
        unsafe { &*self.node }
    }
}

fn checked_view(lua: &Lua, index: c_int) -> Result<Rc<View>, String> {
    lua.object(index)
        .ok_or_else(|| "expected an astral.data view".to_owned())
}

pub fn to_json_at(lua: &Lua, index: c_int) -> Option<Value> {
    lua.object::<View>(index).map(|view| view.node().to_json())
}

fn push_node(lua: &mut Lua, root: &Arc<Frozen>, node: &Frozen) {
    match node {
        Frozen::Nil => lua.push_nil(),
        Frozen::Bool(flag) => lua.push_bool(*flag),
        Frozen::Integer(number) => lua.push_integer(*number),
        Frozen::Number(number) => lua.push_number(*number),
        Frozen::Text(text) => text.push(lua),
        Frozen::List(_) | Frozen::Map(_) => push_view(
            lua,
            View {
                root: Arc::clone(root),
                node,
            },
        ),
    }
}

fn push_view(lua: &mut Lua, view: View) {
    lua.push_object(view);

    if lua.new_metatable(VIEW_METATABLE) {
        for (name, body) in [
            ("__index", index as HostFunction),
            ("__newindex", new_index),
            ("__len", length),
            ("__pairs", pairs),
            ("__tostring", describe),
        ] {
            lua.push_function(body);
            lua.set_field(-2, name);
        }
    }

    lua.set_metatable(-2);
}

pub fn push_root(lua: &mut Lua, root: &Arc<Frozen>) {
    push_node(lua, root, root);
}

fn child<'a>(lua: &Lua, node: &'a Frozen, key: c_int) -> Option<&'a Frozen> {
    match node {
        Frozen::List(items) if lua.is_integer(key) => {
            let position = usize::try_from(lua.to_integer(key)).ok()?.checked_sub(1)?;
            items.get(position)
        }
        Frozen::Map(_) if lua.is_integer(key) => node
            .field(&lua.to_integer(key).to_string())
            .map(|(_, item)| item),
        Frozen::Map(_) => node.field(&lua.check_text(key).ok()?).map(|(_, item)| item),
        _ => None,
    }
}

fn index(lua: &mut Lua) -> Outcome {
    let view = checked_view(lua, 1)?;

    match child(lua, view.node(), 2) {
        Some(found) => push_node(lua, &view.root, found),
        None => lua.push_nil(),
    }

    Ok(1)
}

fn length(lua: &mut Lua) -> Outcome {
    let view = checked_view(lua, 1)?;

    let count = match view.node() {
        Frozen::List(items) => items.len(),
        _ => 0,
    };

    lua.push_integer(i64::try_from(count).unwrap_or(i64::MAX));

    Ok(1)
}

fn next_position(lua: &Lua, node: &Frozen) -> Option<usize> {
    if lua.is_none_or_nil(2) {
        return Some(0);
    }

    match node {
        Frozen::List(_) => usize::try_from(lua.to_integer(2)).ok(),
        Frozen::Map(_) => node
            .field(&lua.check_text(2).ok()?)
            .map(|(position, _)| position + 1),
        _ => None,
    }
}

fn next(lua: &mut Lua) -> Outcome {
    let view = checked_view(lua, 1)?;
    let node = view.node();
    let position = next_position(lua, node);

    let entry = match (node, position) {
        (Frozen::List(items), Some(position)) => items
            .get(position)
            .map(|item| (None, i64::try_from(position + 1).unwrap_or(i64::MAX), item)),
        (Frozen::Map(entries), Some(position)) => entries
            .get(position)
            .map(|(key, item)| (Some(key.as_str()), 0, item)),
        _ => None,
    };

    let Some((name, number, item)) = entry else {
        lua.push_nil();
        return Ok(1);
    };

    match name {
        Some(name) => lua.push_str(name),
        None => lua.push_integer(number),
    }

    push_node(lua, &view.root, item);

    Ok(2)
}

fn pairs(lua: &mut Lua) -> Outcome {
    checked_view(lua, 1)?;
    lua.push_function(next);
    lua.push_value(1);
    lua.push_nil();

    Ok(3)
}

fn new_index(_: &mut Lua) -> Outcome {
    Err(READ_ONLY.to_owned())
}

fn describe(lua: &mut Lua) -> Outcome {
    let view = checked_view(lua, 1)?;

    let label = match view.node() {
        Frozen::List(items) => format!("astral.data view (list of {})", items.len()),
        Frozen::Map(entries) => format!("astral.data view ({} fields)", entries.len()),
        _ => "astral.data view".to_owned(),
    };

    lua.push_str(&label);

    Ok(1)
}
