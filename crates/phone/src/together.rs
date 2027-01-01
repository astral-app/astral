//! Lets phones of different platforms do the same thing, and finds what an addon does differently on them.

use std::collections::BTreeSet;

use astral_core::wire::provenance;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::bridge_log::LastAnswer;
use crate::input::Input;
use crate::routes::{self, Pressed, Touch};
use crate::session::{hearing, identified_by};
use crate::silence::{Again, act};
use crate::simulator::{Simulator, is_discords, label_of, locate, name_of};

const FARTHEST: usize = 24;
const ADDON_CONTROL: &str = "astral.tap.";
const SNOWFLAKE_DIGITS: usize = 17;
const MOMENT_SHIFT: u32 = 22;
const MOST_SEQUENCE: u64 = 4096;
const SHOWN: [&str; 2] = ["text", "accessibilityLabel"];
const CLOCK_PARTS: usize = 3;

/// Something done on one phone that the others do too, with the name of what it was done to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub deed: Again,
    pub label: String,
}

/// The steps of a phone that others follow.
#[derive(Debug, Default)]
pub(crate) struct Together {
    is_on: bool,
    taken: Vec<Value>,
}

/// Something an addon put on the screen, below the nearest of Discord's own named elements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub anchor: String,
    pub kind: String,
    pub text: String,
    pub label: String,
    pub pressable: bool,
}

/// What an addon added to a phone's screen, and what the phone answered to each kind of request.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Added {
    pub anchors: BTreeSet<String>,
    pub parts: Vec<Part>,
    pub answers: Vec<LastAnswer>,
}

/// A request that two phones answered differently.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AnsweredDifferently {
    pub call: String,
    pub left: String,
    pub right: String,
}

/// The first thing an addon does on only one of two phones.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Difference {
    pub anchor: String,
    pub left: Option<Part>,
    pub right: Option<Part>,
    pub call: Option<AnsweredDifferently>,
}

/// An identifier without the moment its new messages were made at, which differs between phones.
pub fn general(identifier: &str) -> String {
    identifier
        .split(':')
        .map(|part| match made_here(part) {
            Some(sequence) => format!("~{sequence}"),
            None if is_addon_control(part) => format!("{ADDON_CONTROL}~"),
            None => part.to_owned(),
        })
        .collect::<Vec<_>>()
        .join(":")
}

/// An addon's buttons are numbered in the order it asked for them, which can differ between platforms.
fn is_addon_control(part: &str) -> bool {
    part.strip_prefix(ADDON_CONTROL)
        .is_some_and(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
}

fn made_here(part: &str) -> Option<u64> {
    if part.len() < SNOWFLAKE_DIGITS {
        return None;
    }

    let sequence = part.parse::<u64>().ok()? & ((1 << MOMENT_SHIFT) - 1);

    (sequence < MOST_SEQUENCE).then_some(sequence)
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn number(node: &Value) -> Option<i32> {
    i32::try_from(node["id"].as_i64()?).ok()
}

/// The text inside the element called `identifier` that holds `words`.
pub(crate) fn link_in(simulator: &mut Simulator, identifier: &str, words: &str) -> Option<i32> {
    let tree = simulator.phone().tree()?;
    let wanted = general(identifier);
    let around = hearing(&tree, "", |own| general(own) == wanted)?;
    let mut waiting = vec![locate(&tree, i64::from(around), &mut Vec::new())?];

    while let Some(node) = waiting.pop() {
        if node["props"]["text"].to_string().contains(words) {
            return number(node);
        }

        waiting.extend(children(node));
    }

    None
}

/// This phone's own identifier of a message that another phone made at the same step.
pub(crate) fn message_like(simulator: &mut Simulator, message: &str) -> Option<String> {
    let tree = simulator.phone().tree()?;
    let wanted = general(message);
    let mut waiting = vec![&tree];

    while let Some(node) = waiting.pop() {
        let found = routes::id_of(node)
            .split(':')
            .find(|part| part.len() >= SNOWFLAKE_DIGITS && general(part) == wanted);

        if let Some(found) = found {
            return Some(found.to_owned());
        }

        waiting.extend(children(node));
    }

    None
}

fn with_pressed<T>(tree: &Value, node: i32, look: impl FnOnce(&Pressed<'_>) -> T) -> Option<T> {
    let mut above = Vec::new();
    let node = locate(tree, i64::from(node), &mut above)?;
    above.reverse();

    Some(look(&Pressed {
        node,
        above: &above,
    }))
}

fn holder(pressed: &Pressed<'_>) -> Option<String> {
    std::iter::once(&pressed.node)
        .chain(pressed.above)
        .map(|node| routes::id_of(node))
        .find(|identifier| !identifier.is_empty())
        .map(general)
}

fn press_on(tree: &Value, node: i32, hold: bool) -> Option<Step> {
    let (label, holder) = with_pressed(tree, node, |pressed| (called(pressed), holder(pressed)))?;
    let place = holder.and_then(|identifier| {
        (0..=FARTHEST)
            .find(|after| {
                identified_by(tree, *after, |own| general(own) == identifier) == Some(node)
            })
            .map(|after| (identifier, after))
    });

    let deed = match place {
        Some((identifier, after)) => Again::Press {
            identifier,
            after,
            hold,
        },
        None => Again::PressNamed {
            label: label.clone(),
            hold,
        },
    };

    Some(Step { deed, label })
}

/// What a person calls the control. An addon's button has an identifier of astral's, so its words are used.
fn called(pressed: &Pressed<'_>) -> String {
    let words = &pressed.node["props"]["accessibilityLabel"];

    match words.as_str() {
        Some(words) if routes::id_of(pressed.node).starts_with(ADDON_CONTROL) => words.to_owned(),
        _ => name_of(pressed),
    }
}

fn pressed_node(tree: &Value, nodes: &[i32], touch: Touch) -> Option<i32> {
    let event = match touch {
        Touch::Tap => "press",
        Touch::Hold => "longPress",
    };

    nodes.iter().copied().find(|node| {
        with_pressed(tree, *node, |pressed| {
            routes::looks_pressable(pressed.node, event) || routes::act(pressed, touch).is_some()
        })
        .unwrap_or_default()
    })
}

fn step_of(tree: &Value, input: &Input) -> Option<Step> {
    let named = |node: i32| {
        with_pressed(tree, node, |pressed| {
            (label_of(pressed.node).to_owned(), holder(pressed))
        })
        .unwrap_or_default()
    };

    let within = |node: i32| named(node).1.unwrap_or_default();

    let nameless = |deed: Again| Step {
        deed,
        label: String::new(),
    };

    Some(match input {
        Input::Tap { nodes } => {
            return press_on(tree, pressed_node(tree, nodes, Touch::Tap)?, false);
        }
        Input::Hold { nodes } => {
            return press_on(tree, pressed_node(tree, nodes, Touch::Hold)?, true);
        }
        Input::Row { nodes, twice } => {
            let node = *nodes.first()?;

            Step {
                deed: Again::Row {
                    identifier: within(node),
                    twice: *twice,
                },
                label: named(node).0,
            }
        }
        Input::Link { node, link, text } => Step {
            deed: Again::Link {
                identifier: within(*node),
                link: link.clone(),
                text: text.clone(),
            },
            label: text.trim().to_owned(),
        },
        Input::Type { node, text } => Step {
            deed: Again::Type {
                label: within(*node),
                text: text.clone(),
            },
            label: named(*node).0,
        },
        Input::Submit { node } => Step {
            deed: Again::Submit {
                label: within(*node),
            },
            label: named(*node).0,
        },
        Input::Slide { node, value } => Step {
            deed: Again::Slide {
                identifier: within(*node),
                value: *value,
            },
            label: named(*node).0,
        },
        Input::Dismiss { .. } => nameless(Again::Dismiss),
        Input::Back => nameless(Again::Back),
        Input::Reply { message } => nameless(Again::Reply {
            message: general(message),
        }),
        Input::Open { route } => Step {
            deed: Again::Open {
                route: route.clone(),
            },
            label: route.clone(),
        },
        Input::System { event } => nameless(Again::System {
            event: event.clone(),
        }),
        Input::Theme { .. }
        | Input::Network { .. }
        | Input::Busy { .. }
        | Input::Account { .. }
        | Input::Motion { .. }
        | Input::Touch { .. }
        | Input::Capture { .. } => nameless(Again::Condition {
            input: input.clone(),
        }),
        Input::Scrolled { .. } | Input::Page { .. } => return None,
    })
}

impl Simulator {
    /// Tells every step from now on in an effect, so that other phones can do the same.
    pub fn lead(&mut self, on: bool) {
        self.together = Together {
            is_on: on,
            taken: Vec::new(),
        };
    }

    pub(crate) fn note_step(&mut self, input: &Input) {
        if !self.together.is_on {
            return;
        }

        let step = self.phone().tree().and_then(|tree| step_of(&tree, input));

        if let Some(step) = step {
            self.together.take(&step);
        }
    }

    pub(crate) fn note_deed(&mut self, deed: Again, label: &str) {
        if self.together.is_on {
            self.together.take(&Step {
                deed,
                label: label.to_owned(),
            });
        }
    }

    pub(crate) fn take_steps(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.together.taken)
    }

    /// Does something without telling the phones that follow this one.
    pub(crate) fn alone<T>(&mut self, work: impl FnOnce(&mut Self) -> T) -> T {
        let was_on = std::mem::take(&mut self.together.is_on);
        let done = work(self);
        self.together.is_on = was_on;

        done
    }

    /// Does what another phone did. `is_same_language` tells whether both show the same words.
    ///
    /// # Errors
    ///
    /// When this phone does not show what the step needs.
    pub fn repeat(&mut self, step: &Step, is_same_language: bool) -> Result<(), String> {
        let deed = if is_same_language {
            self.placed(step)
        } else {
            Some(step.deed.clone())
        };

        let is_done = deed.is_some_and(|deed| self.alone(|simulator| act(simulator, &deed)));

        if is_done {
            Ok(())
        } else {
            Err(if step.label.is_empty() {
                "This phone could not do the last step.".to_owned()
            } else {
                format!("\"{}\" is not on this phone's screen.", step.label)
            })
        }
    }

    /// The step's deed where this phone shows what it was done to, as an addon can place it elsewhere.
    fn placed(&mut self, step: &Step) -> Option<Again> {
        let Again::Press {
            identifier,
            after,
            hold,
        } = &step.deed
        else {
            return Some(step.deed.clone());
        };

        if *after == 0 && !identifier.starts_with(ADDON_CONTROL) {
            return Some(step.deed.clone());
        }

        let tree = self.phone().tree()?;

        let is_there = |after: &usize| {
            identified_by(&tree, *after, |own| general(own) == *identifier)
                .and_then(|node| with_pressed(&tree, node, called))
                .is_some_and(|name| is_alike(&name, &step.label))
        };

        std::iter::once(*after)
            .chain(1..=FARTHEST)
            .find(is_there)
            .map(|after| Again::Press {
                identifier: identifier.clone(),
                after,
                hold: *hold,
            })
    }

    /// What `plugin` shows on the screen now.
    pub fn added_by(&mut self, plugin: &str) -> Added {
        let answers = self.phone().bridge().answers();

        let mut added = Added {
            answers,
            ..Added::default()
        };

        if let Some(tree) = self.phone().tree() {
            added.collect(&tree, "", plugin);
        }

        added
    }
}

impl Together {
    fn take(&mut self, step: &Step) {
        let mut effect = json!(step);
        effect["kind"] = "step".into();
        self.taken.push(effect);
    }
}

fn is_drawn_by_discord(node: &Value) -> bool {
    node["id"].as_i64().is_some_and(is_discords)
}

fn is_made_by(node: &Value, plugin: &str) -> bool {
    !is_drawn_by_discord(node)
        && number(node).is_some_and(|node| {
            provenance::claims_on(node)
                .iter()
                .any(|claim| claim.owner == plugin)
        })
}

fn holds_from(node: &Value, plugin: &str) -> bool {
    children(node).any(|child| is_made_by(child, plugin) || holds_from(child, plugin))
}

/// Whether the node is a button of the plugin, which has no name of its owner but holds what the plugin drew.
fn is_control_of(node: &Value, plugin: &str) -> bool {
    routes::id_of(node).starts_with(ADDON_CONTROL) && holds_from(node, plugin)
}

fn is_reworded_by(node: &Value, plugin: &str) -> bool {
    provenance::who_answered(&node["props"]["text"]).is_some_and(|claim| claim.owner == plugin)
}

fn is_pressable(node: &Value) -> bool {
    node["props"]["on"].as_array().is_some_and(|events| {
        events
            .iter()
            .any(|event| event == "press" || event == "longPress")
    })
}

fn words(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts.iter().map(|part| words(&part["text"])).collect(),
        _ => String::new(),
    }
}

impl Added {
    fn collect(&mut self, node: &Value, anchor: &str, plugin: &str) {
        let identifier = routes::id_of(node);
        let is_discords = is_drawn_by_discord(node);

        let anchor = if is_discords && !identifier.is_empty() {
            let name = general(identifier);
            self.anchors.insert(name.clone());

            name
        } else {
            anchor.to_owned()
        };

        if is_made_by(node, plugin)
            || is_control_of(node, plugin)
            || (is_discords && is_reworded_by(node, plugin))
        {
            let [text, label] = SHOWN.map(|name| words(&node["props"][name]));

            let part = Part {
                anchor: anchor.clone(),
                kind: node["kind"].as_str().unwrap_or_default().to_owned(),
                pressable: !is_discords && is_pressable(node),
                text,
                label,
            };

            if part.is_seen() {
                self.parts.push(part);
            }
        }

        for child in children(node) {
            self.collect(child, &anchor, plugin);
        }
    }

    fn shared_parts<'a>(&'a self, other: &'a Added) -> impl Iterator<Item = &'a Part> {
        self.parts
            .iter()
            .filter(|part| part.anchor.is_empty() || other.anchors.contains(&part.anchor))
    }
}

impl Part {
    fn is_seen(&self) -> bool {
        self.pressable
            || !self.text.is_empty()
            || !self.label.is_empty()
            || !["view", "stack", "text"].contains(&self.kind.as_str())
    }

    fn matches(&self, other: &Part, is_same_language: bool) -> bool {
        self.anchor == other.anchor
            && self.kind == other.kind
            && self.pressable == other.pressable
            && (!is_same_language
                || is_alike(&self.text, &other.text) && is_alike(&self.label, &other.label))
    }
}

/// Whether two texts say the same, whatever time of day they name.
pub(crate) fn is_alike(left: &str, right: &str) -> bool {
    left == right || without_clocks(&general_words(left)) == without_clocks(&general_words(right))
}

fn general_words(text: &str) -> String {
    text.split_inclusive(|character: char| !character.is_ascii_digit())
        .map(general_word)
        .collect()
}

fn general_word(word: &str) -> String {
    let digits = word.trim_end_matches(|character: char| !character.is_ascii_digit());
    let rest = &word[digits.len()..];

    match made_here(digits) {
        Some(sequence) => format!("~{sequence}{rest}"),
        None => word.to_owned(),
    }
}

fn without_clocks(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let bare = word.trim_matches(|character: char| !character.is_ascii_digit());
            let parts: Vec<&str> = bare.split(':').collect();
            let is_clock = (2..=CLOCK_PARTS).contains(&parts.len())
                && parts
                    .iter()
                    .all(|part| (1..=2).contains(&part.len()) && part.parse::<u8>().is_ok());

            if is_clock { "a time" } else { word }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What a call without an answer is noted with. It can come at any time, and nothing depends on it.
const DONE: &str = "done";

/// How a phone answered, without the size of what it answered.
fn answer_kind(reply: &str) -> &str {
    if reply.ends_with(" bytes") {
        "an answer"
    } else {
        reply
    }
}

fn snake_case(name: &str) -> String {
    name.chars()
        .enumerate()
        .flat_map(|(at, letter)| {
            let gap = (letter.is_ascii_uppercase() && at > 0).then_some('_');

            gap.into_iter().chain([letter.to_ascii_lowercase()])
        })
        .collect()
}

fn answered_differently(left: &Added, right: &Added) -> Option<AnsweredDifferently> {
    left.answers
        .iter()
        .filter_map(|answer| {
            let other = right
                .answers
                .iter()
                .find(|other| other.method == answer.method)?;

            (answer_kind(&answer.reply) != answer_kind(&other.reply)).then_some((answer, other))
        })
        .max_by_key(|(answer, other)| {
            (
                [answer, other].iter().all(|given| given.reply != DONE),
                answer.by_addon || other.by_addon,
                answer.at,
            )
        })
        .map(|(answer, other)| AnsweredDifferently {
            call: snake_case(&answer.method),
            left: answer_kind(&answer.reply).to_owned(),
            right: answer_kind(&other.reply).to_owned(),
        })
}

/// The first thing that is on only one of two screens, or in another place or with other words.
/// What Discord shows on only one of them is left out, with what the addon added to it.
pub fn compare(left: &Added, right: &Added, is_same_language: bool) -> Option<Difference> {
    let mut lefts = left.shared_parts(right);
    let mut rights = right.shared_parts(left);

    let (mine, theirs) = loop {
        match (lefts.next(), rights.next()) {
            (None, None) => return None,
            (Some(mine), Some(theirs)) if mine.matches(theirs, is_same_language) => {}
            pair => break pair,
        }
    };

    Some(Difference {
        anchor: mine
            .or(theirs)
            .map(|part| part.anchor.clone())
            .unwrap_or_default(),
        left: mine.cloned(),
        right: theirs.cloned(),
        call: answered_differently(left, right),
    })
}
