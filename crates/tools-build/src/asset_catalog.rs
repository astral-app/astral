//! Adds the entries of one compiled asset catalog (`Assets.car`) to another, without Xcode.
//!
//! A catalog is a BOM store: numbered blocks, and trees that map keys to blocks. Existing blocks
//! keep their place, so a patch between two builds stays small.

use std::collections::{BTreeMap, BTreeSet};

const MAGIC: &[u8] = b"BOMStore";
const HEADER_BYTES: usize = 32;
const TREE_MAGIC: &[u8] = b"tree";
const NODE_HEADER_BYTES: usize = 12;
const KEY_BYTES_AT: usize = 21;
const NO_KEY_SIZE: u32 = u32::MAX;
const EVERY_VALUE: u32 = u32::MAX;
const RENDITION_COUNT_AT: usize = 16;
const RENDITION_LAYERS_AT: usize = 168;
const RENDITION_ENTRIES_AT: usize = 184;
const LAYER_LIST: u32 = 1012;
const LAYER_KEY_LENGTH_AT: usize = 28;

const APPEARANCE: u32 = 7;
const IDIOM: u32 = 15;
const IDENTIFIER: u32 = 17;
const ELEMENT: u32 = 1;
const PART: u32 = 2;
/// Attributes the masks say nothing about.
const UNMASKED: [u32; 4] = [APPEARANCE, IDENTIFIER, ELEMENT, PART];

pub const IPHONE: u16 = 1;
pub const ANY_DEVICE: u16 = 0;

/// The attributes that pick one picture, such as its scale, device and appearance.
type Key = Vec<u16>;

pub struct AssetCatalog {
    bytes: Vec<u8>,
    blocks: Vec<(u32, u32)>,
    variables: BTreeMap<String, u32>,
    format: Vec<u32>,
    /// The blocks that hold keys and values, by their contents.
    stored: BTreeMap<Vec<u8>, u32>,
    renditions: BTreeMap<Vec<u8>, Vec<u8>>,
    facets: BTreeMap<Vec<u8>, Vec<u8>>,
}

fn big(bytes: &[u8], at: usize) -> Result<u32, String> {
    bytes
        .get(at..at + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_be_bytes)
        .ok_or_else(|| "the asset catalog ends early".to_owned())
}

fn little(bytes: &[u8], at: usize) -> Result<u32, String> {
    big(bytes, at).map(u32::swap_bytes)
}

fn shorts(bytes: &[u8]) -> Key {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect()
}

fn short_bytes(values: &[u16]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

/// The position of the identifier in a facet's list of attributes.
fn facet_identifier_at(facet: &[u8]) -> Result<usize, String> {
    facet
        .get(6..)
        .unwrap_or_default()
        .as_chunks::<4>()
        .0
        .iter()
        .position(|pair| u32::from(u16::from_le_bytes([pair[0], pair[1]])) == IDENTIFIER)
        .map(|index| 6 + index * 4 + 2)
        .ok_or_else(|| "a name in the asset catalog has no identifier".to_owned())
}

fn facet_identifier(facet: &[u8]) -> Result<u16, String> {
    let at = facet_identifier_at(facet)?;

    Ok(u16::from_le_bytes([facet[at], facet[at + 1]]))
}

/// Points the layers of a layered icon at the identifiers they have in the other catalog.
fn renumber_layers(rendition: &mut [u8], renumbered: &BTreeMap<u16, u16>) -> Result<(), String> {
    let end = RENDITION_ENTRIES_AT + little(rendition, RENDITION_LAYERS_AT)? as usize;
    let mut entry = RENDITION_ENTRIES_AT;

    while entry + 8 <= end {
        let kind = little(rendition, entry)?;
        let length = little(rendition, entry + 4)? as usize;

        if kind == LAYER_LIST {
            let mut layer = entry + 16;

            for _ in 0..little(rendition, entry + 8)? {
                let key_length = little(rendition, layer + LAYER_KEY_LENGTH_AT)? as usize;
                let key = layer + LAYER_KEY_LENGTH_AT + 4;
                renumber_key(
                    rendition
                        .get_mut(key..key + key_length)
                        .ok_or("a layer of the asset catalog ends early")?,
                    renumbered,
                );
                layer = key + key_length;
            }
        }

        entry += 8 + length;
    }

    Ok(())
}

fn renumber_key(key: &mut [u8], renumbered: &BTreeMap<u16, u16>) {
    for pair in key.as_chunks_mut::<4>().0 {
        let attribute = u16::from_le_bytes([pair[0], pair[1]]);
        let value = u16::from_le_bytes([pair[2], pair[3]]);

        if u32::from(attribute) == IDENTIFIER
            && let Some(new) = renumbered.get(&value)
        {
            pair[2..].copy_from_slice(&new.to_le_bytes());
        }
    }
}

impl AssetCatalog {
    pub fn read(bytes: Vec<u8>) -> Result<Self, String> {
        if !bytes.starts_with(MAGIC) {
            return Err("not a compiled asset catalog".to_owned());
        }

        let index = big(&bytes, 16)? as usize;
        let blocks = (0..big(&bytes, index)? as usize)
            .map(|block| {
                let at = index + 4 + block * 8;

                Ok((big(&bytes, at)?, big(&bytes, at + 4)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mut at = big(&bytes, 24)? as usize;
        let mut variables = BTreeMap::new();
        let count = big(&bytes, at)?;
        at += 4;

        for _ in 0..count {
            let block = big(&bytes, at)?;
            let length = usize::from(*bytes.get(at + 4).ok_or("the asset catalog ends early")?);
            let name = bytes
                .get(at + 5..at + 5 + length)
                .ok_or("the asset catalog ends early")?;
            variables.insert(String::from_utf8_lossy(name).into_owned(), block);
            at += 5 + length;
        }

        let mut catalog = Self {
            bytes,
            blocks,
            variables,
            format: Vec::new(),
            stored: BTreeMap::new(),
            renditions: BTreeMap::new(),
            facets: BTreeMap::new(),
        };
        let format = catalog.variable("KEYFORMAT")?;
        catalog.format = (0..little(format, 8)? as usize)
            .map(|index| little(format, 12 + index * 4))
            .collect::<Result<_, _>>()?;
        catalog.renditions = catalog.tree("RENDITIONS")?;
        catalog.facets = catalog.tree("FACETKEYS")?;

        Ok(catalog)
    }

    fn block(&self, number: u32) -> Result<&[u8], String> {
        self.blocks
            .get(number as usize)
            .and_then(|&(at, length)| self.bytes.get(at as usize..at as usize + length as usize))
            .ok_or_else(|| format!("the asset catalog has no block {number}"))
    }

    fn variable_block(&self, name: &str) -> Result<u32, String> {
        self.variables
            .get(name)
            .copied()
            .ok_or_else(|| format!("the asset catalog has no {name}"))
    }

    fn variable(&self, name: &str) -> Result<&[u8], String> {
        self.block(self.variable_block(name)?)
    }

    fn tree(&mut self, name: &str) -> Result<BTreeMap<Vec<u8>, Vec<u8>>, String> {
        let tree = self.variable(name)?;
        let mut node = self.block(big(tree, 8)?)?;

        while big(node, 0)? >> 16 == 0 {
            node = self.block(big(node, NODE_HEADER_BYTES)?)?;
        }

        let mut entries = BTreeMap::new();
        let mut stored = Vec::new();

        loop {
            for index in 0..(big(node, 0)? & 0xFFFF) as usize {
                let at = NODE_HEADER_BYTES + index * 8;
                let numbers = [big(node, at)?, big(node, at + 4)?];
                let [value, key] = numbers.map(|number| self.block(number));
                let (value, key) = (value?.to_vec(), key?.to_vec());
                stored.push((value.clone(), numbers[0]));
                stored.push((key.clone(), numbers[1]));
                entries.insert(key, value);
            }

            match big(node, 4)? {
                0 => break,
                next => node = self.block(next)?,
            }
        }

        self.stored.extend(stored);

        Ok(entries)
    }

    fn position(&self, attribute: u32) -> Option<usize> {
        self.format.iter().position(|&known| known == attribute)
    }

    fn attribute(&self, key: &[u16], attribute: u32) -> u16 {
        self.position(attribute)
            .and_then(|index| key.get(index).copied())
            .unwrap_or_default()
    }

    /// Every name in the catalog.
    pub fn names(&self) -> Vec<String> {
        self.facets
            .keys()
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect()
    }

    /// The names each layered icon and group is made of.
    pub fn layers(&self, name: &str) -> Result<BTreeSet<String>, String> {
        let facet = self
            .facets
            .get(name.as_bytes())
            .ok_or_else(|| format!("the asset catalog has no {name}"))?;
        let wanted = facet_identifier(facet)?;
        let owners = self
            .facets
            .iter()
            .map(|(name, facet)| {
                Ok((
                    facet_identifier(facet)?,
                    String::from_utf8_lossy(name).into_owned(),
                ))
            })
            .collect::<Result<BTreeMap<u16, String>, String>>()?;
        let mut found = BTreeSet::new();

        for (key, rendition) in &self.renditions {
            if self.attribute(&shorts(key), IDENTIFIER) != wanted {
                continue;
            }

            for (&identifier, owner) in &owners {
                let mut moved = rendition.clone();
                renumber_layers(&mut moved, &BTreeMap::from([(identifier, !identifier)]))?;

                if moved != *rendition {
                    found.insert(owner.clone());
                }
            }
        }

        Ok(found)
    }

    /// Keeps the pictures made for one device, and only the names that still have one.
    pub fn keep_device(&mut self, device: u16) -> Result<(), String> {
        let mut renditions = std::mem::take(&mut self.renditions);
        renditions.retain(|key, _| self.attribute(&shorts(key), IDIOM) == device);
        self.renditions = renditions;
        let used: BTreeSet<u16> = self
            .renditions
            .keys()
            .map(|key| self.attribute(&shorts(key), IDENTIFIER))
            .collect();
        let mut kept = BTreeMap::new();

        for (name, facet) in std::mem::take(&mut self.facets) {
            if used.contains(&facet_identifier(&facet)?) {
                kept.insert(name, facet);
            }
        }

        self.facets = kept;

        Ok(())
    }

    /// Adds everything in `other`. A name both have keeps its own pictures and gains the new ones.
    pub fn add(&mut self, other: &Self) -> Result<(), String> {
        let mut taken = BTreeSet::new();

        for facet in self.facets.values().chain(other.facets.values()) {
            taken.insert(facet_identifier(facet)?);
        }

        let own: BTreeSet<u16> = self
            .facets
            .values()
            .map(|facet| facet_identifier(facet))
            .collect::<Result<_, _>>()?;
        let mut free = (1..u16::MAX).filter(|number| !taken.contains(number));
        let mut renumbered = BTreeMap::new();

        for (name, facet) in &other.facets {
            let identifier = facet_identifier(facet)?;

            if let Some(known) = self.facets.get(name) {
                renumbered.insert(identifier, facet_identifier(known)?);
                continue;
            }

            let new = if own.contains(&identifier) {
                free.next().ok_or("the asset catalog has no free number")?
            } else {
                identifier
            };
            let at = facet_identifier_at(facet)?;
            let mut facet = facet.clone();
            facet[at..at + 2].copy_from_slice(&new.to_le_bytes());
            renumbered.insert(identifier, new);
            self.facets.insert(name.clone(), facet);
        }

        for (key, rendition) in &other.renditions {
            let key = self.translated(other, &shorts(key), &renumbered)?;
            let mut rendition = rendition.clone();
            renumber_layers(&mut rendition, &renumbered)?;
            self.renditions.insert(short_bytes(&key), rendition);
        }

        Ok(())
    }

    fn translated(
        &self,
        other: &Self,
        key: &[u16],
        renumbered: &BTreeMap<u16, u16>,
    ) -> Result<Key, String> {
        let mut translated = vec![0; self.format.len()];

        for (&attribute, &value) in other.format.iter().zip(key) {
            let value = if attribute == IDENTIFIER {
                renumbered.get(&value).copied().unwrap_or(value)
            } else {
                value
            };

            match self.position(attribute) {
                Some(index) => translated[index] = value,
                None if value == 0 => {}
                None => {
                    return Err(format!(
                        "the asset catalog does not tell pictures apart by attribute {attribute}"
                    ));
                }
            }
        }

        Ok(translated)
    }

    /// Which values each attribute takes, for every identifier.
    fn masks(&self) -> BTreeMap<u32, Vec<u8>> {
        let mut masks: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

        for key in self.renditions.keys() {
            let key = shorts(key);
            let identifier = u32::from(self.attribute(&key, IDENTIFIER));

            if identifier == 0 {
                continue;
            }

            let mask = masks
                .entry(identifier)
                .or_insert_with(|| vec![0; self.format.len()]);

            for ((mask, attribute), value) in mask.iter_mut().zip(&self.format).zip(&key) {
                *mask |= if UNMASKED.contains(attribute) {
                    EVERY_VALUE
                } else {
                    1_u32.checked_shl(u32::from(*value)).unwrap_or(EVERY_VALUE)
                };
            }
        }

        masks
            .into_iter()
            .map(|(identifier, mask)| {
                let head = [1, 0, 4 + 4 * mask.len() as u32, mask.len() as u32];
                let bytes = head.iter().chain(&mask).flat_map(|word| word.to_le_bytes());

                (identifier, bytes.collect())
            })
            .collect()
    }

    pub fn write(mut self) -> Result<Vec<u8>, String> {
        let header = self.variable_block("CARHEADER")?;
        let mut text = self.block(header)?.to_vec();
        text.get_mut(RENDITION_COUNT_AT..RENDITION_COUNT_AT + 4)
            .ok_or("the asset catalog's header ends early")?
            .copy_from_slice(&(self.renditions.len() as u32).to_le_bytes());
        self.replace(header, &text);

        let mut known = std::mem::take(&mut self.stored);

        for (name, entries) in [
            ("RENDITIONS", self.renditions.clone()),
            ("FACETKEYS", self.facets.clone()),
        ] {
            let entries: Vec<_> = entries
                .iter()
                .map(|(key, value)| {
                    (
                        self.stored(&mut known, key),
                        self.stored(&mut known, value),
                        key.clone(),
                    )
                })
                .collect();
            self.write_tree(name, &entries)?;
        }

        let masks: Vec<_> = self
            .masks()
            .into_iter()
            .map(|(identifier, mask)| (identifier, self.stored(&mut known, &mask), Vec::new()))
            .collect();
        self.write_tree("BITMAPKEYS", &masks)?;
        self.finish()
    }

    fn append(&mut self, bytes: &[u8]) -> (u32, u32) {
        self.bytes.resize(self.bytes.len().next_multiple_of(16), 0);
        let at = self.bytes.len() as u32;
        self.bytes.extend_from_slice(bytes);

        (at, bytes.len() as u32)
    }

    fn replace(&mut self, block: u32, bytes: &[u8]) {
        self.blocks[block as usize] = self.append(bytes);
    }

    fn new_block(&mut self, bytes: &[u8]) -> u32 {
        let place = self.append(bytes);
        self.blocks.push(place);

        self.blocks.len() as u32 - 1
    }

    fn stored(&mut self, known: &mut BTreeMap<Vec<u8>, u32>, bytes: &[u8]) -> u32 {
        if let Some(&block) = known.get(bytes) {
            return block;
        }

        let block = self.new_block(bytes);
        known.insert(bytes.to_vec(), block);

        block
    }

    /// Writes leaves of sorted entries, under one parent when they do not fit in a single node.
    fn write_tree(&mut self, name: &str, entries: &[(u32, u32, Vec<u8>)]) -> Result<(), String> {
        let tree = self.variable_block(name)?;
        let mut text = self.block(tree)?.to_vec();

        if !text.starts_with(TREE_MAGIC) {
            return Err(format!("{name} is not a tree"));
        }

        let node_bytes = big(&text, 12)? as usize;
        let key_bytes = big(&text, KEY_BYTES_AT)?;
        let stores_keys = key_bytes != 0 && key_bytes != NO_KEY_SIZE;
        let room = (node_bytes - NODE_HEADER_BYTES) / 8 - 1;
        let leaves: Vec<&[(u32, u32, Vec<u8>)]> = entries.chunks(room).collect();

        if leaves.len() > room {
            return Err(format!("{name} has too many entries"));
        }

        let first = self.blocks.len() as u32;
        let last = first + leaves.len() as u32 - 1;
        let mut parents = Vec::new();

        for (index, leaf) in leaves.iter().enumerate() {
            let number = first + index as u32;
            let next = if number < last { number + 1 } else { 0 };
            let previous = if index > 0 { number - 1 } else { 0 };
            let pairs: Vec<(u32, u32)> =
                leaf.iter().map(|(key, value, _)| (*value, *key)).collect();
            let copies = leaf
                .iter()
                .filter(|_| stores_keys)
                .map(|(_, _, key)| key.as_slice())
                .collect();
            let node = Node {
                is_leaf: true,
                next,
                previous,
                pairs,
                last_child: 0,
                copies,
            };
            self.new_block(&node.text(node_bytes));
            let (key, _, bytes) = &leaf[leaf.len() - 1];
            parents.push((number, *key, bytes));
        }

        let root = if leaves.len() == 1 {
            first
        } else {
            let (last_child, _, _) = parents[leaves.len() - 1];
            let parents = &parents[..leaves.len() - 1];
            let node = Node {
                is_leaf: false,
                next: 0,
                previous: 0,
                pairs: parents
                    .iter()
                    .map(|(number, key, _)| (*number, *key))
                    .collect(),
                last_child,
                copies: parents
                    .iter()
                    .filter(|_| stores_keys)
                    .map(|(_, _, key)| key.as_slice())
                    .collect(),
            };
            self.new_block(&node.text(node_bytes))
        };
        text[8..12].copy_from_slice(&root.to_be_bytes());
        text[16..20].copy_from_slice(&(entries.len() as u32).to_be_bytes());
        self.replace(tree, &text);

        Ok(())
    }

    fn finish(mut self) -> Result<Vec<u8>, String> {
        let mut index = (self.blocks.len() as u32).to_be_bytes().to_vec();

        for (at, length) in &self.blocks {
            index.extend(at.to_be_bytes());
            index.extend(length.to_be_bytes());
        }

        index.extend([0; 20]);
        let mut variables = (self.variables.len() as u32).to_be_bytes().to_vec();
        let mut ordered: Vec<(&String, &u32)> = self.variables.iter().collect();
        ordered.sort_by_key(|(_, block)| **block);

        for (name, block) in ordered {
            variables.extend(block.to_be_bytes());
            variables.push(name.len() as u8);
            variables.extend(name.as_bytes());
        }

        let last_block = self.blocks.len() as u32 - 1;
        let variables = self.append(&variables);
        let index = self.append(&index);
        let header: Vec<u8> = [last_block, index.0, index.1, variables.0, variables.1]
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect();
        self.bytes[12..HEADER_BYTES].copy_from_slice(&header);

        Ok(self.bytes)
    }
}

struct Node<'a> {
    is_leaf: bool,
    next: u32,
    previous: u32,
    /// Blocks and the keys that lead to them.
    pairs: Vec<(u32, u32)>,
    last_child: u32,
    copies: Vec<&'a [u8]>,
}

impl Node<'_> {
    fn text(&self, bytes: usize) -> Vec<u8> {
        let mut text = Vec::with_capacity(bytes);
        text.extend(u16::from(self.is_leaf).to_be_bytes());
        text.extend((self.pairs.len() as u16).to_be_bytes());
        text.extend(self.next.to_be_bytes());
        text.extend(self.previous.to_be_bytes());

        for (block, key) in &self.pairs {
            text.extend(block.to_be_bytes());
            text.extend(key.to_be_bytes());
        }

        text.extend(self.last_child.to_be_bytes());
        text.extend(self.copies.iter().copied().flatten());
        text.resize(bytes + self.copies.concat().len(), 0);

        text
    }
}
