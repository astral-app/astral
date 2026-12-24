use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::{Value, json};

use super::Plugin;
use crate::plugins::capability::Capability;
use crate::plugins::package::reaches_any_host;
use crate::support::translations::tr;

const FIRST_SHEET: u64 = 1 << 60;
const LAST_SHEET: u64 = FIRST_SHEET + u32::MAX as u64;
const ANSWERED: u64 = 0;
const MAX_HELD: usize = 32;
const RETRY: Duration = Duration::from_secs(2);
const ONCE: &str = "permission.once";
const ALWAYS: &str = "permission.always";
const ALWAYS_ALL: &str = "permission.always_all";
const DENY: &str = "permission.deny";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Granted,
    Ask,
    Denied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Once,
    Always,
    Deny,
    Dismissed,
}

struct Held {
    request: u64,
    answer: Box<dyn FnOnce(bool) + Send>,
}

#[derive(Default)]
struct Prompts {
    granted: BTreeSet<String>,
    refused: BTreeSet<String>,
    restart: BTreeSet<String>,
    held: BTreeMap<String, Vec<Held>>,
    waiting: VecDeque<String>,
    open: Option<(u64, String)>,
    opened: u64,
}

static PROMPTS: Mutex<Option<Prompts>> = Mutex::new(None);

fn guard() -> MutexGuard<'static, Option<Prompts>> {
    PROMPTS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(work: impl FnOnce(&mut Prompts) -> T) -> T {
    work(guard().get_or_insert_default())
}

pub fn is_prompt(sheet: u64) -> bool {
    (FIRST_SHEET..=LAST_SHEET).contains(&sheet)
}

pub fn reset() {
    *guard() = None;
}

fn asks() -> bool {
    super::host().config.ask_permissions
        && super::with_store(true, |store| {
            store.get_boolean("astral", "ask-permissions", true)
        })
}

pub fn decide(plugin: &Plugin, capability: Capability) -> Decision {
    if !plugin.permissions.contains(&capability) {
        return Decision::Denied;
    }

    if !capability.sensitive() || plugin.internal || !asks() {
        return Decision::Granted;
    }

    let identifier = plugin.identifier();
    let (granted, refused) = with(|prompts| {
        (
            prompts.granted.contains(identifier),
            prompts.refused.contains(identifier),
        )
    });

    if granted
        || super::always_permissions(identifier)
            .iter()
            .any(|known| known == capability.value())
    {
        Decision::Granted
    } else if refused {
        Decision::Denied
    } else {
        Decision::Ask
    }
}

pub fn allowed_or_ask(plugin: &Plugin, capability: Capability) -> bool {
    match decide(plugin, capability) {
        Decision::Granted => true,
        Decision::Denied => false,
        Decision::Ask => {
            ask(plugin.identifier());
            false
        }
    }
}

pub fn refuse_until_answered(plugin: &Plugin) {
    let identifier = plugin.identifier().to_owned();
    with(|prompts| prompts.restart.insert(identifier));
    ask(plugin.identifier());
}

pub fn hold(plugin: &Plugin, request: u64, answer: impl FnOnce(bool) + Send + 'static) -> bool {
    let held = with(|prompts| {
        let held = prompts
            .held
            .entry(plugin.identifier().to_owned())
            .or_default();

        if held.len() >= MAX_HELD {
            return false;
        }

        held.push(Held {
            request,
            answer: Box::new(answer),
        });
        true
    });

    ask(plugin.identifier());
    held
}

pub fn drop_held(request: u64) -> bool {
    with(|prompts| {
        prompts.held.values_mut().any(|held| {
            let before = held.len();
            held.retain(|entry| entry.request != request);
            held.len() < before
        })
    })
}

pub fn forget(identifier: &str) {
    with(|prompts| {
        prompts.held.remove(identifier);
        prompts.restart.remove(identifier);
        prompts.waiting.retain(|waiting| waiting != identifier);
    });
}

pub fn forget_held(identifier: &str) {
    with(|prompts| prompts.held.remove(identifier));
}

/// Whether an answer to the open or waiting question starts this plugin again.
pub fn starts_after_answer(identifier: &str) -> bool {
    guard()
        .as_ref()
        .is_some_and(|prompts| prompts.restart.contains(identifier))
}

fn can_ask(plugin: &Plugin) -> bool {
    plugin.running() || starts_after_answer(plugin.identifier())
}

/// Takes back what the user allowed, so the plugin has to ask again.
pub fn revoke(identifier: &str) {
    for permission in super::always_permissions(identifier) {
        super::set_permission_always(identifier, &permission, false);
    }

    super::authorize::forget_approvals(identifier);

    with(|prompts| {
        prompts.granted.remove(identifier);
        prompts.refused.remove(identifier);
    });
}

fn ask(identifier: &str) {
    let queued = with(|prompts| {
        let known = prompts
            .open
            .as_ref()
            .is_some_and(|(_, open)| open == identifier)
            || prompts.waiting.iter().any(|waiting| waiting == identifier);

        if !known {
            prompts.waiting.push_back(identifier.to_owned());
        }

        !known
    });

    if queued {
        crate::support::executor::spawn(open_next);
    }
}

fn undecided(plugin: &Plugin) -> Vec<Capability> {
    plugin
        .permissions
        .iter()
        .copied()
        .filter(|capability| decide(plugin, *capability) == Decision::Ask)
        .collect()
}

pub fn undecided_names(plugin: &Plugin) -> Vec<&'static str> {
    undecided(plugin)
        .into_iter()
        .map(Capability::value)
        .collect()
}

fn others_undecided(identifier: &str) -> Vec<String> {
    let _held = super::lock();

    super::plugins()
        .into_iter()
        .map(|plugin| unsafe { &*plugin })
        .filter(|plugin| {
            can_ask(plugin) && plugin.identifier() != identifier && !undecided(plugin).is_empty()
        })
        .map(|plugin| plugin.identifier().to_owned())
        .collect()
}

fn spec(plugin: &Plugin, capabilities: &[Capability]) -> Value {
    let others_ask = !others_undecided(plugin.identifier()).is_empty();

    let hosts = if reaches_any_host(&plugin.package.network_hosts) {
        tr("ASTRAL_PERMISSION_ANY_HOST").to_owned()
    } else {
        plugin.package.network_hosts.join(", ")
    };

    let mut items: Vec<Value> = capabilities
        .iter()
        .map(|capability| {
            let text = if *capability == Capability::Network {
                format!("{}: {hosts}", capability.description())
            } else {
                capability.description().to_owned()
            };

            json!({ "type": "text", "text": text, "align": "center" })
        })
        .collect();
    items.push(json!({
        "type": "text",
        "text": tr("ASTRAL_PERMISSION_ASK_NOTE"),
        "color": "muted",
        "align": "center",
    }));

    let mut buttons = vec![
        json!({ "label": tr("ASTRAL_PERMISSION_ALWAYS"), "action": ALWAYS, "style": "primary" }),
        json!({ "label": tr("ASTRAL_PERMISSION_ONCE"), "action": ONCE }),
        json!({ "label": tr("ASTRAL_PERMISSION_DENY"), "action": DENY }),
    ];

    if others_ask {
        buttons.push(json!({ "label": tr("ASTRAL_PERMISSION_ALWAYS_ALL"), "action": ALWAYS_ALL }));
    }

    json!({
        "compact": true,
        "title": tr("ASTRAL_PERMISSION_ASK_TITLE").replace("{plugin}", &plugin.package.name),
        "items": items,
        "footer": [{ "type": "buttons", "direction": "column", "buttons": buttons }],
    })
}

/// Opens the first waiting question, which plugins that start together leave for the end.
pub(crate) fn open_waiting() {
    let waiting = guard()
        .as_ref()
        .is_some_and(|prompts| prompts.open.is_none() && !prompts.waiting.is_empty());

    if waiting {
        crate::support::executor::spawn(open_next);
    }
}

/// Starts a plugin whose question was settled elsewhere, such as on its settings page.
fn start_if_decided(identifier: &str) {
    let Some(plugin) = super::find(identifier) else {
        return;
    };

    let halted = unsafe { !(*plugin).running() };

    if halted && with(|prompts| prompts.restart.remove(identifier)) {
        super::start_after_answer(plugin);
    }
}

fn open_next() {
    let _held = super::lock();

    if super::starting_plugins() {
        return;
    }

    let Some((sheet, identifier)) = with(|prompts| {
        if prompts.open.is_some() {
            return None;
        }

        let next = prompts.waiting.pop_front()?;
        prompts.opened += 1;
        prompts.open = Some((FIRST_SHEET + prompts.opened, next));
        prompts.open.clone()
    }) else {
        return;
    };

    let spec = super::find(&identifier).and_then(|plugin| {
        let plugin = unsafe { &*plugin };
        let capabilities = undecided(plugin);

        (can_ask(plugin) && !capabilities.is_empty()).then(|| spec(plugin, &capabilities))
    });

    let Some(spec) = spec else {
        with(|prompts| prompts.open = None);
        start_if_decided(&identifier);
        crate::support::executor::spawn(open_next);
        return;
    };

    if !super::platform_flag(super::platform_call::Call::OpenSheet { sheet, spec: &spec }) {
        with(|prompts| {
            prompts.open = None;
            prompts.waiting.push_front(identifier);
        });
        crate::support::executor::after(RETRY, open_next);
    }
}

pub fn sheet_event(sheet: u64, action: &str, closed: bool) -> bool {
    if !is_prompt(sheet) {
        return false;
    }

    let answer = match action {
        ALWAYS | ALWAYS_ALL => Answer::Always,
        ONCE => Answer::Once,
        DENY => Answer::Deny,
        _ if closed => Answer::Dismissed,
        _ => return true,
    };

    let answered = with(|prompts| {
        prompts
            .open
            .as_mut()
            .filter(|(open, _)| *open == sheet)
            .map(|(open, identifier)| {
                *open = ANSWERED;
                identifier.clone()
            })
    });

    let Some(identifier) = answered else {
        return true;
    };

    if !closed {
        super::platform(super::platform_call::Call::CloseSheet { sheet });
    }

    let others: Vec<String> = if action == ALWAYS_ALL {
        others_undecided(&identifier)
    } else {
        Vec::new()
    };

    crate::support::executor::spawn(move || {
        settle(&identifier, answer);

        for other in &others {
            settle(other, answer);
        }

        with(|prompts| {
            prompts.open.take_if(|(open, _)| *open == ANSWERED);
        });
        open_next();
    });

    true
}

fn settle(identifier: &str, answer: Answer) {
    let _held = super::lock();

    let Some(plugin) = super::find(identifier) else {
        forget(identifier);
        return;
    };

    let capabilities = undecided(unsafe { &*plugin });

    match answer {
        Answer::Always => {
            for capability in &capabilities {
                super::set_permission_always(identifier, capability.value(), true);
            }
        }
        Answer::Once => {
            with(|prompts| prompts.granted.insert(identifier.to_owned()));
        }
        Answer::Deny => {
            for capability in &capabilities {
                super::set_permission_revoked(identifier, capability.value(), true);
                unsafe { &mut *plugin }.permissions.remove(capability);
            }
        }
        Answer::Dismissed => {
            with(|prompts| prompts.refused.insert(identifier.to_owned()));
        }
    }

    let allowed = matches!(answer, Answer::Always | Answer::Once);
    let (held, restart) = with(|prompts| {
        (
            prompts.held.remove(identifier).unwrap_or_default(),
            prompts.restart.remove(identifier),
        )
    });

    if restart && (allowed || unsafe { !(*plugin).running() }) {
        super::start_after_answer(plugin);
        return;
    }

    for entry in held {
        (entry.answer)(allowed);
    }
}
