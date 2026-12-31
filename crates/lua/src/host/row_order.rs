use crate::handle::Lua;
use crate::host::api::Outcome;
use crate::host::{self as host, Plugin};
use crate::plugins::capability::Capability;
use crate::wire::row_order::{RowOrder, set_row_orders};

const MOST_ORDERS: usize = 8;
const MOST_KEYS: usize = 1000;
const PREFIX_LENGTH: core::ops::RangeInclusive<usize> = 3..=95;

fn me(lua: &Lua) -> &'static mut Plugin {
    unsafe { &mut *host::plugin_of(lua) }
}

pub fn sync_row_orders() {
    let orders = host::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| plugin.running())
        .flat_map(|plugin| plugin.row_orders.iter().cloned())
        .collect();

    if set_row_orders(orders) {
        host::refresh_decorations();
    }
}

fn keys_at(lua: &mut Lua, index: core::ffi::c_int) -> Option<Vec<String>> {
    let given = lua.to_json(index, 0)?;

    if given.as_object().is_some_and(serde_json::Map::is_empty) {
        return Some(Vec::new());
    }

    given
        .as_array()?
        .iter()
        .map(|key| key.as_str().map(str::to_owned))
        .collect::<Option<Vec<String>>>()
        .filter(|keys| keys.len() <= MOST_KEYS)
}

fn prefix_at(lua: &mut Lua, function: &str) -> Result<String, String> {
    lua.require_permission(Capability::UiPatch)?;
    let prefix = lua.check_text(1)?;

    if PREFIX_LENGTH.contains(&prefix.len()) {
        Ok(prefix)
    } else {
        Err(format!("{function}: prefix must be 3 to 95 characters"))
    }
}

pub fn row_keys(lua: &mut Lua) -> Outcome {
    let prefix = prefix_at(lua, "astral.ui.row_keys")?;
    lua.new_table();

    for (index, key) in (1..).zip(crate::wire::row_order::drawn_keys(&prefix)) {
        lua.push_str(&key);
        lua.raw_set_index(-2, index);
    }

    Ok(1)
}

pub fn order_rows(lua: &mut Lua) -> Outcome {
    let prefix = prefix_at(lua, "astral.ui.order_rows")?;

    let keys = keys_at(lua, 2).ok_or_else(|| {
        format!("astral.ui.order_rows: keys must be a list of at most {MOST_KEYS} strings")
    })?;
    let orders = &mut me(lua).row_orders;
    orders.retain(|order| order.prefix != prefix);

    if !keys.is_empty() {
        if orders.len() >= MOST_ORDERS {
            return Err(format!(
                "astral.ui.order_rows: at most {MOST_ORDERS} per plugin"
            ));
        }

        orders.push(RowOrder { prefix, keys });
    }

    sync_row_orders();

    Ok(0)
}
