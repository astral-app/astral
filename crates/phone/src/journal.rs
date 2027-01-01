use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use astral_core::lua::host::activity;
use astral_core::wire::refresh_scope::Asked;
use astral_pluto_vm::origins;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::refreshed::{Refreshed, sum_up};
use crate::routes::Motion;
use crate::simulator::Frame;
use crate::spoken::{Spoken, spoken};

const IDENTIFIER: &str = "accessibilityId";
const MOMENTS: usize = 300;
const ON_ITS_OWN_MS: f64 = 2000.0;
const SHOT_EVERY_MS: f64 = 250.0;
const SETTLING_MS: f64 = 400.0;
const NAMED_CHANGES: usize = 24;
const TOLD: usize = 40;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cause {
    Start,
    Tap {
        label: String,
        control: Option<Control>,
    },
    Hold {
        label: String,
        control: Option<Control>,
    },
    Type {
        label: String,
        text: String,
    },
    Slide {
        label: String,
        value: f64,
    },
    Open {
        route: String,
    },
    Back {
        control: Option<Control>,
    },
    Reply,
    Submit,
    Dismiss,
    Gateway {
        event: String,
        #[serde(skip)]
        data: Value,
    },
    Person {
        name: String,
        deed: String,
        #[serde(skip)]
        command: Value,
    },
    Addon {
        route: String,
    },
    Condition {
        name: String,
    },
    Phone,
}

impl Cause {
    fn repeats(&self, other: &Cause) -> bool {
        match (self, other) {
            (Cause::Type { label, .. }, Cause::Type { label: again, .. }) => label == again,
            (Cause::Slide { label, .. }, Cause::Slide { label: again, .. }) => label == again,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Control {
    pub identifier: String,
    pub after: usize,
}

/// A moment as the studio lists it, with how much of the screen it changed.
#[derive(Debug, Serialize)]
pub struct Listed {
    pub id: u64,
    pub at: Option<f64>,
    pub cause: Cause,
    pub told: Vec<Value>,
    pub activity: u64,
    pub route: Option<&'static str>,
    pub changed: usize,
}

#[derive(Debug, Serialize)]
pub struct PastFrame {
    pub tree: Value,
    pub page: u64,
    pub depth: usize,
    pub route: &'static str,
    pub motion: Option<Motion>,
    pub taps: Vec<i32>,
    pub holds: Vec<i32>,
    pub spoken: Spoken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Difference {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Serialize)]
pub struct NodeChange {
    pub kind: Difference,
    pub node: i64,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub props: Option<BTreeMap<String, (Value, Value)>>,
}

/// A screen of the past and how it differs from the one before.
#[derive(Debug, Serialize)]
pub struct Look {
    pub frame: PastFrame,
    pub changes: Vec<NodeChange>,
    pub count: usize,
    pub refreshed: Option<Refreshed>,
}

#[derive(Clone, Debug)]
struct Body {
    content: Arc<Value>,
    children: Arc<[i64]>,
}

#[derive(Clone, Debug, Default)]
struct Shot {
    bodies: HashMap<i64, Body>,
    root: i64,
    page: u64,
    depth: usize,
    route: &'static str,
}

#[derive(Debug)]
pub struct Moment {
    pub id: u64,
    pub at_ms: Option<f64>,
    pub cause: Cause,
    pub told: Vec<Value>,
    pub activity: u64,
    pub redraws: Vec<Redraw>,
    asked: Vec<Asked>,
    shot: Option<Arc<Shot>>,
}

/// A change of the screen, and the activity that came between it and the look before.
#[derive(Clone, Copy, Debug)]
pub struct Redraw {
    pub after: u64,
    pub until: u64,
    pub at_ms: f64,
    pub changed: usize,
}

#[derive(Default)]
pub struct Journal {
    moments: VecDeque<Moment>,
    next: u64,
    on: bool,
    owed: bool,
    shot_ms: f64,
    seen: u64,
}

fn is_fixed_name(identifier: &str) -> bool {
    let fixed = |byte: u8| byte.is_ascii_lowercase() || b"._-".contains(&byte);

    identifier.bytes().all(fixed) && identifier.contains(['.', '_', '-'])
}

fn children(node: &Value) -> impl Iterator<Item = &Value> {
    node["children"].as_array().into_iter().flatten()
}

fn body(node: &Value, before: Option<&Body>) -> Body {
    let ids: Vec<i64> = children(node)
        .filter_map(|child| child["id"].as_i64())
        .collect();
    let same_content = before.filter(|body| {
        body.content["kind"] == node["kind"] && body.content["props"] == node["props"]
    });

    Body {
        content: same_content.map_or_else(
            || Arc::new(json!({ "kind": node["kind"], "props": node["props"] })),
            |body| Arc::clone(&body.content),
        ),
        children: before
            .filter(|body| *body.children == *ids)
            .map_or_else(|| ids.into(), |body| Arc::clone(&body.children)),
    }
}

impl Shot {
    fn take(frame: &Frame, before: Option<&Shot>) -> Shot {
        let mut shot = Shot {
            root: frame.tree["id"].as_i64().unwrap_or_default(),
            page: frame.page,
            depth: frame.depth,
            route: frame.route,
            ..Shot::default()
        };

        let mut waiting = vec![&frame.tree];

        while let Some(node) = waiting.pop() {
            waiting.extend(children(node));

            if let Some(id) = node["id"].as_i64() {
                let known = before.and_then(|shot| shot.bodies.get(&id));
                shot.bodies.insert(id, body(node, known));
            }
        }

        shot
    }

    fn node(&self, id: i64) -> Value {
        let Some(body) = self.bodies.get(&id) else {
            return Value::Null;
        };

        json!({
            "id": id,
            "kind": body.content["kind"],
            "props": body.content["props"],
            "children": body.children.iter().map(|child| self.node(*child)).collect::<Vec<_>>(),
        })
    }

    fn identifiers(&self) -> impl Iterator<Item = &str> {
        self.bodies
            .values()
            .filter_map(|body| body.content["props"][IDENTIFIER].as_str())
            .filter(|identifier| !identifier.is_empty())
    }

    fn label(&self, id: i64) -> String {
        let Some(body) = self.bodies.get(&id) else {
            return String::new();
        };

        let props = &body.content["props"];
        let own = [IDENTIFIER, "accessibilityLabel", "text"]
            .into_iter()
            .filter_map(|name| props[name].as_str())
            .find(|name| !name.is_empty());

        own.map_or_else(
            || body.content["kind"].as_str().unwrap_or_default().to_owned(),
            str::to_owned,
        )
    }
}

fn changed_props(before: &Value, after: &Value) -> BTreeMap<String, (Value, Value)> {
    let empty = Map::new();
    let (before, after) = (
        before["props"].as_object().unwrap_or(&empty),
        after["props"].as_object().unwrap_or(&empty),
    );

    before
        .keys()
        .chain(after.keys())
        .filter(|name| before.get(*name) != after.get(*name))
        .map(|name| {
            (
                name.clone(),
                (
                    before.get(name).cloned().unwrap_or_default(),
                    after.get(name).cloned().unwrap_or_default(),
                ),
            )
        })
        .collect()
}

fn differences(before: &Shot, after: &Shot) -> usize {
    let shown = after
        .bodies
        .iter()
        .filter(|(id, body)| {
            before
                .bodies
                .get(id)
                .is_none_or(|known| !Arc::ptr_eq(&known.content, &body.content))
        })
        .count();
    let gone = before
        .bodies
        .keys()
        .filter(|id| !after.bodies.contains_key(id))
        .count();

    shown + gone
}

fn difference_count(before: Option<&Shot>, after: &Shot) -> usize {
    before
        .filter(|before| before.page == after.page)
        .map_or(after.bodies.len(), |before| differences(before, after))
}

fn changes(before: &Shot, after: &Shot) -> Vec<NodeChange> {
    let mut changes = Vec::new();

    for (id, body) in &after.bodies {
        match before.bodies.get(id) {
            None => changes.push(NodeChange {
                kind: Difference::Added,
                node: *id,
                label: after.label(*id),
                props: None,
            }),
            Some(known) if !Arc::ptr_eq(&known.content, &body.content) => {
                changes.push(NodeChange {
                    kind: Difference::Changed,
                    node: *id,
                    label: after.label(*id),
                    props: Some(changed_props(&known.content, &body.content)),
                });
            }
            Some(_) => {}
        }
    }

    changes.extend(
        before
            .bodies
            .keys()
            .filter(|id| !after.bodies.contains_key(id))
            .map(|id| NodeChange {
                kind: Difference::Removed,
                node: *id,
                label: before.label(*id),
                props: None,
            }),
    );
    changes.sort_by_key(|change| (change.kind, change.node));

    changes
}

impl Journal {
    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn record(&mut self, on: bool) {
        self.on = on;
        self.owed = on;
    }

    pub fn note(&mut self, cause: Cause) {
        if !self.on {
            return;
        }

        if let Some(last) = self.moments.back_mut()
            && last.cause.repeats(&cause)
        {
            last.cause = cause;
            last.at_ms = None;
            return;
        }

        self.next += 1;
        origins::at_moment(self.next);
        self.moments.push_back(Moment {
            id: self.next,
            at_ms: None,
            cause,
            told: Vec::new(),
            activity: activity::latest(),
            redraws: Vec::new(),
            asked: Vec::new(),
            shot: None,
        });

        if self.moments.len() > MOMENTS {
            self.moments.pop_front();
        }
    }

    pub fn stamp(&mut self, now_ms: f64) {
        for moment in self.moments.iter_mut().rev() {
            if moment.at_ms.is_some() {
                return;
            }

            moment.at_ms = Some(now_ms);
        }
    }

    pub fn drawn(&mut self) {
        self.owed |= self.on;
    }

    pub fn owes_shot(&self) -> bool {
        self.owed
    }

    pub fn shot_due_in(&self, now_ms: f64) -> Option<f64> {
        self.owed
            .then(|| (self.shot_ms + SHOT_EVERY_MS - now_ms).max(0.0))
    }

    fn latest_shot(&self) -> Option<&Arc<Shot>> {
        self.moments
            .iter()
            .rev()
            .find_map(|moment| moment.shot.as_ref())
    }

    fn opens_own_moment(&self, now_ms: f64) -> bool {
        let Some(last) = self.moments.back() else {
            return true;
        };

        let since = now_ms - last.at_ms.unwrap_or(now_ms);

        let window = if last.cause == Cause::Phone {
            ON_ITS_OWN_MS
        } else {
            SETTLING_MS
        };

        last.shot.is_some() && since > window
    }

    pub fn shoot(&mut self, now_ms: f64, frame: &Frame) {
        self.owed = false;
        self.shot_ms = now_ms;

        let before = self.latest_shot().cloned();
        let shot = Arc::new(Shot::take(frame, before.as_deref()));
        let after = std::mem::replace(&mut self.seen, activity::latest());

        let redraw = Redraw {
            after,
            until: self.seen,
            at_ms: activity::elapsed_ms().unwrap_or_default(),
            changed: difference_count(before.as_deref(), &shot),
        };

        if self.opens_own_moment(now_ms) {
            self.note(Cause::Phone);
            self.stamp(now_ms);
        }

        if let Some(last) = self.moments.back_mut() {
            last.shot = Some(shot);
            last.redraws.extend((redraw.changed > 0).then_some(redraw));
        }
    }

    pub fn tell(&mut self, effects: &[Value]) {
        if let Some(last) = self.moments.back_mut() {
            let room = TOLD.saturating_sub(last.told.len());
            last.told.extend(effects.iter().take(room).cloned());
        }
    }

    /// Notes what full refreshes asked again. Only the latest one of a moment counts.
    pub fn refreshed(&mut self, asked: Vec<Asked>) {
        if let Some(last) = self.moments.back_mut()
            && (asked.iter().any(|part| part.changed) || last.asked.is_empty())
        {
            last.asked = asked;
        }
    }

    pub fn moments(&self) -> impl Iterator<Item = &Moment> {
        self.moments.iter()
    }

    fn shot_at(&self, id: u64) -> Option<&Arc<Shot>> {
        self.moments
            .iter()
            .rev()
            .filter(|moment| moment.id <= id)
            .find_map(|moment| moment.shot.as_ref())
    }

    pub fn list(&self, after: u64) -> Vec<Listed> {
        let mut before = self.shot_at(after).cloned();
        let mut listed = Vec::new();

        for moment in self.moments.iter().filter(|moment| moment.id > after) {
            let changed = moment
                .shot
                .as_ref()
                .map_or(0, |shot| difference_count(before.as_deref(), shot));

            listed.push(Listed {
                id: moment.id,
                at: moment.at_ms,
                cause: moment.cause.clone(),
                told: moment.told.clone(),
                activity: moment.activity,
                route: moment
                    .shot
                    .as_ref()
                    .or(before.as_ref())
                    .map(|shot| shot.route),
                changed,
            });
            before = moment.shot.clone().or(before);
        }

        listed
    }

    pub fn look(&self, id: u64) -> Option<Look> {
        let shot = self.shot_at(id)?;
        let before = self.shot_at(id.saturating_sub(1));

        let mut changed = match before {
            Some(before) if before.page == shot.page => changes(before, shot),
            _ => Vec::new(),
        };

        let count = changed.len();
        changed.truncate(NAMED_CHANGES);

        let tree = shot.node(shot.root);

        Some(Look {
            frame: PastFrame {
                spoken: spoken(&tree, &[], &[]),
                tree,
                page: shot.page,
                depth: shot.depth,
                route: shot.route,
                motion: None,
                taps: Vec::new(),
                holds: Vec::new(),
            },
            changes: changed,
            count,
            refreshed: self
                .moments
                .iter()
                .find(|moment| moment.id == id)
                .and_then(|moment| sum_up(&moment.asked)),
        })
    }

    pub fn new_identifier(&self, id: u64) -> Option<String> {
        let after = self.shot_at(id)?;
        let before = self.shot_at(id.saturating_sub(1))?;

        if Arc::ptr_eq(before, after) {
            return None;
        }

        let known: HashSet<&str> = before.identifiers().collect();

        after
            .identifiers()
            .filter(|identifier| !known.contains(identifier))
            .filter(|identifier| is_fixed_name(identifier))
            .max_by_key(|identifier| (identifier.len(), *identifier))
            .map(str::to_owned)
    }

    pub fn first_route(&self) -> Option<&'static str> {
        self.moments
            .iter()
            .find_map(|moment| moment.shot.as_ref())
            .map(|shot| shot.route)
    }
}
