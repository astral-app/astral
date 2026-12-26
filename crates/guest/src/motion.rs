use std::collections::BTreeMap;

const SET: u32 = 1;
const ANIMATE: u32 = 2;
const DECLARE: u32 = 8;
const RELEASE: u32 = 9;
const LINK: u32 = 21;
const START_EFFECT: u32 = 22;
const STOP_EFFECT: u32 = 23;
const OPEN: u32 = 31;
const OPENED: u32 = 1;

const EFFECT_HEADER: usize = 4;
const EFFECT_COUNT: usize = 3;

const LINK_HEADER: usize = 5;
const LINK_CURVE: usize = 4;

const TIMING: u32 = 1;
const SPRING: u32 = 2;
const DELAY: u32 = 4;
const TRACKED: u32 = 7;
const CURVE_HEADER: usize = 3;
const DEEPEST_CURVE: usize = 8;

/// The numbers Phoenix animates on the phone's own thread, as its last instructions left them. An animation counts as
/// finished, because a recording doesn't say how far it got.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Motion {
    levels: BTreeMap<u32, u32>,
    links: BTreeMap<u32, Vec<u32>>,
    effects: BTreeMap<u32, Vec<u32>>,
    is_open: bool,
}

/// How many words a curve takes, and the value it ends at.
fn curve(words: &[u32], depth: usize) -> Option<(usize, u32)> {
    if depth == 0 {
        return None;
    }

    let nested = |header: usize| {
        let (length, target) = curve(words.get(header..)?, depth - 1)?;
        Some((header + length, target))
    };

    match *words.first()? {
        TIMING => Some((8, *words.get(1)?)),
        SPRING => Some((9, *words.get(2)?)),
        DELAY => nested(2),
        TRACKED => nested(1),
        _ => None,
    }
}

impl Motion {
    /// Follows one instruction and returns how many words it took.
    fn step(&mut self, words: &[u32]) -> Option<usize> {
        let id = *words.get(1)?;

        Some(match words[0] {
            SET | DECLARE => {
                self.levels.insert(id, *words.get(2)?);
                3
            }
            ANIMATE => {
                let (length, target) = curve(words.get(CURVE_HEADER..)?, DEEPEST_CURVE)?;
                self.levels.insert(id, target);
                CURVE_HEADER + length
            }
            RELEASE => {
                self.levels.remove(&id);
                self.links.remove(&id);
                2
            }
            LINK => {
                let length = LINK_HEADER
                    + match *words.get(LINK_CURVE)? {
                        0 => 0,
                        _ => curve(words.get(LINK_HEADER..)?, DEEPEST_CURVE)?.0,
                    };
                self.links.insert(id, words.get(..length)?.to_vec());
                length
            }
            START_EFFECT => {
                let length = EFFECT_HEADER + *words.get(EFFECT_COUNT)? as usize;
                self.effects.insert(id, words.get(..length)?.to_vec());
                length
            }
            STOP_EFFECT => {
                self.effects.remove(&id);
                2
            }
            OPEN => {
                self.is_open = true;
                2
            }
            _ => return None,
        })
    }

    /// Follows a list of instructions. Returns what is left from the first one it doesn't know.
    pub fn follow<'a>(&mut self, words: &'a [u32]) -> Result<(), &'a [u32]> {
        let mut rest = words;

        while !rest.is_empty() {
            let Some(left) = self.step(rest).and_then(|length| rest.get(length..)) else {
                return Err(rest);
            };
            rest = left;
        }

        Ok(())
    }

    /// The instructions that lead from these numbers to the wanted ones.
    pub fn toward(&self, wanted: &Motion) -> Vec<u32> {
        let mut words = Vec::new();

        if wanted.is_open && !self.is_open {
            words.extend([OPEN, OPENED]);
        }

        for id in self.effects.keys() {
            if self.effects.get(id) != wanted.effects.get(id) {
                words.extend([STOP_EFFECT, *id]);
            }
        }

        for (id, level) in &wanted.levels {
            let is_unlinked = self.links.contains_key(id) && !wanted.links.contains_key(id);

            if is_unlinked {
                words.extend([RELEASE, *id]);
            }

            match self.levels.get(id).filter(|_| !is_unlinked) {
                None => words.extend([DECLARE, *id, *level]),
                Some(shown) if shown != level => words.extend([SET, *id, *level]),
                Some(_) => {}
            }

            if let Some(link) = wanted.links.get(id)
                && self.links.get(id) != Some(link)
            {
                words.extend(link);
            }
        }

        for (id, effect) in &wanted.effects {
            if self.effects.get(id) != Some(effect) {
                words.extend(effect);
            }
        }

        for id in self.levels.keys() {
            if !wanted.levels.contains_key(id) {
                words.extend([RELEASE, *id]);
            }
        }

        words
    }
}
