//! What the simulated phone is set to: which choices a running phone takes at once, which need a
//! restart, and what a freshly started one has to be told again.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const ONLINE: &str = "online";
const OFFLINE: &str = "offline";
const ANDROID: &str = "android";
const LIGHT: &str = "light";
const DARK: &str = "dark";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Conditions {
    pub network: String,
    /// Whether the phone stays offline whatever its connection is set to.
    pub held: bool,
    pub chaos: Option<f64>,
    pub busy: bool,
    pub push: bool,
    pub second: bool,
    /// Whether the phone asks for less motion.
    pub still: bool,
    pub crowd: Option<Value>,
    pub roles: Option<Vec<String>>,
    pub theme: String,
    pub locale: String,
    pub zone: String,
    pub platform: String,
    pub shape: String,
    pub scene: String,
    pub api: Option<String>,
}

/// One choice someone made in the studio.
#[derive(Debug, Deserialize)]
#[serde(tag = "set", rename_all = "snake_case")]
pub enum Choice {
    Network { network: String },
    Held { held: bool },
    Chaos { seed: Option<f64> },
    Busy { on: bool },
    Push { on: bool },
    Second { second: bool },
    Still { still: bool },
    Crowd { crowd: Option<Value> },
    Roles { roles: Option<Vec<String>> },
    Theme { theme: String, choice: String },
    Locale { locale: String },
    Zone { zone: String },
    Platform { platform: String },
    Shape { shape: String },
    Scene { scene: String },
    Api { api: Option<String> },
}

/// Something to do with a running phone.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "act", rename_all = "snake_case")]
pub enum Act {
    Happen { input: Value },
    Tool { name: &'static str, input: Value },
}

#[derive(Debug, Serialize)]
pub struct Chosen {
    pub conditions: Conditions,
    /// What to do when the phone is on.
    pub acts: Vec<Act>,
    /// Whether a phone that is on or starting has to start again.
    pub restarts: bool,
}

/// What a phone starts with, and what it is told once it runs.
#[derive(Debug, Serialize)]
pub struct Starting {
    pub network: String,
    pub scene: Option<String>,
    pub api: Option<String>,
    pub device: Value,
    pub acts: Vec<Act>,
}

impl Conditions {
    fn reach(&self) -> &str {
        if self.held { OFFLINE } else { &self.network }
    }

    fn tell_network(&self) -> Act {
        Act::Happen {
            input: json!({ "kind": "network", "mode": self.reach() }),
        }
    }

    fn tell_busy(&self) -> Act {
        Act::Happen {
            input: json!({ "kind": "busy", "on": self.busy }),
        }
    }

    fn tell_account(&self) -> Act {
        Act::Happen {
            input: json!({ "kind": "account", "second": self.second }),
        }
    }

    fn tell_motion(&self) -> Act {
        Act::Happen {
            input: json!({ "kind": "motion", "reduced": self.still }),
        }
    }

    fn tell_crowd(&self) -> Act {
        Act::Tool {
            name: "phone_crowd",
            input: self
                .crowd
                .clone()
                .unwrap_or_else(|| json!({ "seed": null })),
        }
    }

    fn tell_roles(&self) -> Act {
        Act::Tool {
            name: "phone_view_as",
            input: json!({ "roles": self.roles }),
        }
    }
}

pub fn choose(mut conditions: Conditions, choice: Choice) -> Chosen {
    let before = conditions.clone();
    let mut acts = Vec::new();
    let mut restarts = false;

    match choice {
        Choice::Network { network } => {
            conditions.network = network;
            acts.push(conditions.tell_network());
        }
        Choice::Held { held } => {
            conditions.held = held;
            acts.push(conditions.tell_network());
        }
        Choice::Chaos { seed } => {
            conditions.chaos = seed;
            acts.push(Act::Tool {
                name: "phone_chaos",
                input: json!({ "seed": seed }),
            });
        }
        Choice::Busy { on } => {
            conditions.busy = on;
            acts.push(conditions.tell_busy());
        }
        Choice::Push { on } => {
            conditions.push = on;
            restarts = conditions != before;
        }
        Choice::Second { second } => {
            conditions.second = second;
            acts.push(conditions.tell_account());
        }
        Choice::Still { still } => {
            conditions.still = still;
            acts.push(conditions.tell_motion());
        }
        Choice::Crowd { crowd } => {
            conditions.crowd = crowd;
            acts.push(conditions.tell_crowd());
        }
        Choice::Roles { roles } => {
            conditions.roles = roles;
            acts.push(conditions.tell_roles());
        }
        Choice::Theme { theme, choice } => {
            acts.push(Act::Happen {
                input: json!({ "kind": "theme", "theme": theme, "choice": choice }),
            });
            conditions.theme = theme;
        }
        Choice::Locale { locale } => {
            conditions.locale = locale;
            restarts = conditions != before;
        }
        Choice::Zone { zone } => {
            conditions.zone = zone;
            restarts = conditions != before;
        }
        Choice::Scene { scene } => {
            conditions.scene = scene;
            restarts = conditions != before;
        }
        Choice::Platform { platform } => conditions.platform = platform,
        Choice::Shape { shape } => conditions.shape = shape,
        Choice::Api { api } => conditions.api = api,
    }

    Chosen {
        conditions,
        acts,
        restarts,
    }
}

pub fn start(conditions: &Conditions) -> Starting {
    let is_reachable = conditions.reach() == ONLINE;
    let told = [
        (!is_reachable).then(|| conditions.tell_network()),
        conditions.busy.then(|| conditions.tell_busy()),
        conditions.second.then(|| conditions.tell_account()),
        conditions.crowd.is_some().then(|| conditions.tell_crowd()),
        conditions.roles.is_some().then(|| conditions.tell_roles()),
    ];

    Starting {
        network: conditions.reach().to_owned(),
        scene: Some(conditions.scene.clone()).filter(|scene| !scene.is_empty()),
        api: conditions.api.clone(),
        device: json!({
            "locale": conditions.locale,
            "android": conditions.platform == ANDROID,
            "push": conditions.push,
            "theme": conditions.theme,
            "reduced_motion": conditions.still,
            "appearance": if conditions.theme == LIGHT { LIGHT } else { DARK },
        }),
        acts: told.into_iter().flatten().collect(),
    }
}

/// What the phone asked its owner.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Question {
    Alert,
    Share,
    Text { request: f64 },
    Date { request: f64 },
    File { request: f64 },
    Camera { request: f64 },
    Recorder { request: f64 },
}

/// What core hears of an answer, or of a question that was dismissed. Nothing when nobody waits for it.
pub fn answered(question: &Question, answer: Option<Map<String, Value>>) -> Option<Value> {
    let (kind, request, has_error) = match question {
        Question::Alert | Question::Share => return None,
        Question::Text { request } => ("editText", request, false),
        Question::Date { request } => ("pickDate", request, false),
        Question::File { request } => ("pickFile", request, true),
        Question::Camera { request } | Question::Recorder { request } => ("capture", request, true),
    };

    let mut told = answer.unwrap_or_else(|| {
        has_error
            .then(|| ("error".to_owned(), json!("cancelled")))
            .into_iter()
            .collect()
    });
    told.insert("kind".to_owned(), json!(kind));
    told.insert("request".to_owned(), json!(*request as u64));

    Some(told.into())
}
