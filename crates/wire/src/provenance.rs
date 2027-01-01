use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

const MAX_ANSWERS: usize = 4096;
const MAX_CLAIMS: usize = 20_000;
const SHORTEST_TEXT: usize = 2;

/// Where in an addon's code something was made, in bytes from the start.
pub type Place = usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub owner: String,
    pub place: Option<Place>,
    /// The number of the note that tells where its text came from, or 0.
    pub origin: u32,
    pub way: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Text(String),
    Color(u32),
}

type Maker = (String, Option<Place>, u32);

#[derive(Default)]
struct Ledger {
    owners: Vec<Maker>,
    numbers: HashMap<Maker, u32>,
    claims: BTreeMap<i32, Vec<Claim>>,
    answers: VecDeque<(Claim, Answer)>,
    shown: BTreeSet<String>,
}

static ON: AtomicBool = AtomicBool::new(false);
static LEDGER: Mutex<Option<Ledger>> = Mutex::new(None);

fn with_ledger<T>(work: impl FnOnce(&mut Ledger) -> T) -> T {
    let mut ledger = LEDGER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    work(ledger.get_or_insert_default())
}

pub fn start() {
    with_ledger(|ledger| *ledger = Ledger::default());
    ON.store(true, Ordering::Release);
}

pub fn is_on() -> bool {
    ON.load(Ordering::Acquire)
}

pub fn owner_number(owner: &str, place: Option<Place>, origin: u32) -> u32 {
    if !is_on() {
        return 0;
    }

    with_ledger(|ledger| {
        let maker = (owner.to_owned(), place, origin);

        if let Some(number) = ledger.numbers.get(&maker) {
            return *number;
        }

        ledger.owners.push(maker.clone());
        let number = u32::try_from(ledger.owners.len()).unwrap_or(0);
        ledger.numbers.insert(maker, number);

        number
    })
}

pub fn claim_made(node: i32, owner: u32, way: &str) {
    if owner == 0 || !is_on() {
        return;
    }

    with_ledger(|ledger| {
        let Some((owner, place, origin)) = ledger.owners.get(owner as usize - 1).cloned() else {
            return;
        };

        ledger.claim(
            node,
            Claim {
                owner,
                place,
                origin,
                way: way.to_owned(),
            },
        );
    });
}

pub fn claim_patch(node: i32, owner: &str, target: &str, origin: u32) {
    if !is_on() {
        return;
    }

    with_ledger(|ledger| {
        ledger.claim(
            node,
            Claim {
                owner: owner.to_owned(),
                place: None,
                origin,
                way: format!("astral.ui.patch {target}"),
            },
        );
    });
}

pub fn forget(node: i32) {
    if is_on() {
        with_ledger(|ledger| ledger.claims.remove(&node));
    }
}

pub fn answered(owner: &str, way: &str, answer: Answer, origin: u32) {
    if !is_on() || matches!(&answer, Answer::Text(text) if text.chars().count() < SHORTEST_TEXT) {
        return;
    }

    let entry = (
        Claim {
            owner: owner.to_owned(),
            place: None,
            origin,
            way: way.to_owned(),
        },
        answer,
    );

    with_ledger(|ledger| {
        ledger.show(owner);
        ledger.answers.retain(|known| *known != entry);

        if ledger.answers.len() == MAX_ANSWERS {
            ledger.answers.pop_front();
        }

        ledger.answers.push_back(entry);
    });
}

/// The addons that made or changed something on screen since `start`.
pub fn shown() -> BTreeSet<String> {
    with_ledger(|ledger| ledger.shown.clone())
}

pub fn claims_on(node: i32) -> Vec<Claim> {
    with_ledger(|ledger| ledger.claims.get(&node).cloned().unwrap_or_default())
}

pub fn who_answered(shown: &Value) -> Option<Claim> {
    with_ledger(|ledger| {
        ledger
            .answers
            .iter()
            .rev()
            .filter(|(_, answer)| answer.explains(shown))
            .max_by_key(|(_, answer)| answer.weight())
            .map(|(claim, _)| claim.clone())
    })
}

impl Ledger {
    fn show(&mut self, owner: &str) {
        if !self.shown.contains(owner) {
            self.shown.insert(owner.to_owned());
        }
    }

    fn claim(&mut self, node: i32, claim: Claim) {
        self.show(&claim.owner);

        if self.claims.len() >= MAX_CLAIMS && !self.claims.contains_key(&node) {
            self.claims.pop_first();
        }

        let claims = self.claims.entry(node).or_default();

        if !claims.contains(&claim) {
            claims.push(claim);
        }
    }
}

impl Answer {
    fn weight(&self) -> usize {
        match self {
            Answer::Text(text) => text.len(),
            Answer::Color(_) => 0,
        }
    }

    fn explains(&self, shown: &Value) -> bool {
        match (self, shown) {
            (_, Value::Array(values)) => values.iter().any(|value| self.explains(value)),
            (_, Value::Object(values)) => values.values().any(|value| self.explains(value)),
            (Answer::Text(text), Value::String(shown)) => shown.contains(text.as_str()),
            (Answer::Color(color), Value::String(shown)) => {
                shown.eq_ignore_ascii_case(&css_color(*color))
            }
            (Answer::Color(color), Value::Number(shown)) => {
                shown.as_i64().is_some_and(|shown| shown as u32 == *color)
            }
            _ => false,
        }
    }
}

fn css_color(argb: u32) -> String {
    format!("#{:06x}{:02x}", argb & 0x00FF_FFFF, argb >> 24)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_value_leads_back_to_the_addon_that_answered_it() {
        start();
        answered("one", "style_text", Answer::Color(0xFF11_2233), 0);
        answered("two", "text transform", Answer::Text("hello".to_owned()), 0);
        answered("three", "text transform", Answer::Text("x".to_owned()), 0);

        let who = |shown: Value| who_answered(&shown).map(|claim| claim.owner);
        assert_eq!(who(json!("#112233ff")).as_deref(), Some("one"));
        assert_eq!(who(json!([{ "text": "oh hello" }])).as_deref(), Some("two"));
        assert_eq!(who(json!("x")), None);

        let owner = owner_number("one", Some(12), 0);
        claim_made(7, owner, "astral.ui.insert");
        claim_made(7, owner, "astral.ui.insert");
        assert_eq!(claims_on(7).len(), 1);
        assert_eq!(claims_on(7)[0].place, Some(12));
        assert_eq!(owner_number("one", Some(12), 0), owner);
        assert_ne!(owner_number("one", Some(13), 0), owner);
        forget(7);
        assert!(claims_on(7).is_empty());
    }
}
