use std::collections::HashMap;
use std::sync::OnceLock;

pub const BASES: [&str; 4] = ["ash", "dark", "light", "onyx"];
const RGBA_HEX_DIGITS: usize = 8;

pub type Rgba = [u8; 4];

pub struct SlotList {
    pub source: String,
    pub names: Vec<String>,
    pub colors: [Vec<Rgba>; 4],
    indices: HashMap<String, usize>,
}

const SHIPPED: [&str; 2] = [
    include_str!("../../../../../docs/themes/palettes/phoenix-tokens-android.toml"),
    include_str!("../../../../../docs/themes/palettes/phoenix-tokens.toml"),
];

impl SlotList {
    pub fn parse(text: &str) -> Option<SlotList> {
        let table: toml::Table = text.parse().ok()?;
        let source = table.get("source")?.as_str()?.to_owned();
        let entries = table.get("colors")?.as_table()?;
        let count = entries.len();
        let mut names = vec![String::new(); count];
        let mut colors: [Vec<Rgba>; 4] = std::array::from_fn(|_| vec![[0; 4]; count]);

        for (name, entry) in entries {
            let index = usize::try_from(entry.get("index")?.as_integer()?).ok()?;
            let slot = names.get_mut(index)?;

            if !slot.is_empty() {
                return None;
            }

            slot.clone_from(name);

            for (base, column) in BASES.iter().zip(colors.iter_mut()) {
                column[index] = hex(entry.get(*base)?.as_str()?)?;
            }
        }

        let indices = names
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), index))
            .collect();
        Some(SlotList {
            source,
            names,
            colors,
            indices,
        })
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn index(&self, name: &str) -> Option<usize> {
        self.indices.get(name).copied()
    }
}

pub fn base_index(name: &str) -> Option<usize> {
    BASES.iter().position(|base| *base == name)
}

fn hex(text: &str) -> Option<Rgba> {
    let digits = text.strip_prefix('#')?;

    if digits.len() != RGBA_HEX_DIGITS {
        return None;
    }

    let value = u32::from_str_radix(digits, 16).ok()?;
    Some(value.to_be_bytes())
}

pub fn shipped() -> &'static [SlotList] {
    static LISTS: OnceLock<Vec<SlotList>> = OnceLock::new();
    LISTS.get_or_init(|| {
        SHIPPED
            .iter()
            .filter_map(|text| SlotList::parse(text))
            .collect()
    })
}
