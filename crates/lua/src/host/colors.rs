use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde_json::json;

use crate::api::Outcome;
use crate::handle::Lua;
use crate::render::look_alike::{USUAL_POINTS, apart_from, from_hsl};

const FULL_TURN: u64 = 360;
const SATURATION: f64 = 100.0;
const LIGHTNESS: f64 = 70.0;
const MOST_IDS: usize = 200;
const MOST_KEPT: usize = 2000;

type Given = HashMap<String, u32>;

static GIVEN: Mutex<BTreeMap<(String, String), Given>> = Mutex::new(BTreeMap::new());

#[derive(Default, Deserialize)]
#[serde(default)]
struct Wishes {
    preferred: HashMap<String, u32>,
    saturation: Option<f64>,
    lightness: Option<f64>,
    size: Option<f64>,
    group: String,
}

fn given() -> MutexGuard<'static, BTreeMap<(String, String), Given>> {
    GIVEN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn hue_of(id: &str) -> f64 {
    let mixed = id.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    });

    ((mixed ^ mixed >> 32) % FULL_TURN) as f64
}

impl Wishes {
    fn wanted(&self, id: &str) -> u32 {
        self.preferred.get(id).copied().unwrap_or_else(|| {
            from_hsl(
                hue_of(id),
                self.saturation.unwrap_or(SATURATION).clamp(0.0, 100.0),
                self.lightness.unwrap_or(LIGHTNESS).clamp(0.0, 100.0),
            )
        }) | 0xFF00_0000
    }
}

fn spread(ids: &[String], wishes: &Wishes, kept: &mut Given) -> Given {
    if kept.len() > MOST_KEPT {
        kept.retain(|id, _| ids.contains(id));
    }

    let mut taken: Vec<u32> = ids.iter().filter_map(|id| kept.get(id).copied()).collect();

    ids.iter()
        .map(|id| {
            let color = *kept.entry(id.clone()).or_insert_with(|| {
                let color = apart_from(
                    wishes.wanted(id),
                    &taken,
                    wishes.size.unwrap_or(USUAL_POINTS),
                );
                taken.push(color);

                color
            });

            (id.clone(), color)
        })
        .collect()
}

pub fn distinct(lua: &mut Lua) -> Outcome {
    let ids: Vec<String> = serde_json::from_value(lua.to_json(1, 0).unwrap_or_default())
        .map_err(|_| "astral.colors.distinct: ids is a list of texts".to_owned())?;
    let options = lua.to_json(2, 0).unwrap_or_default();

    let wishes: Wishes = if options.as_object().is_none_or(serde_json::Map::is_empty) {
        Wishes::default()
    } else {
        serde_json::from_value(options)
            .map_err(|error| format!("astral.colors.distinct: {error}"))?
    };

    if ids.len() > MOST_IDS {
        return Err(format!(
            "astral.colors.distinct: at most {MOST_IDS} ids at once"
        ));
    }

    let plugin = super::identifier_of(lua);
    let colors = spread(
        &ids,
        &wishes,
        given().entry((plugin, wishes.group.clone())).or_default(),
    );
    lua.push_json(&json!(colors), 0);

    Ok(1)
}

pub(super) fn forget(plugin: &str) {
    given().retain(|(owner, _), _| owner != plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_color_once_given_stays_and_newcomers_step_aside() {
        let mut kept = Given::new();

        let wishes = Wishes {
            preferred: HashMap::from([
                ("mara".to_owned(), 0xFFFF_6666),
                ("theo".to_owned(), 0xFFFF_6A66),
            ]),
            ..Wishes::default()
        };

        let first = spread(&ids(&["mara"]), &wishes, &mut kept);
        let both = spread(&ids(&["theo", "mara"]), &wishes, &mut kept);

        assert_eq!(first["mara"], 0xFFFF_6666);
        assert_eq!(both["mara"], first["mara"]);
        assert_ne!(both["theo"], 0xFFFF_6A66);
        assert_eq!(spread(&ids(&["mara", "theo"]), &wishes, &mut kept), both);
    }
}
