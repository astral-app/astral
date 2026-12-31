use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

use super::history_pages::{self, Page};

use super::http::{
    HttpDecision, HttpRequest, HttpResponse, MAXIMUM_HTTP_BODY, RequestHook, Returned,
    apply_request_changes, cache_gif_results, call_request_hook, handle_interaction, has_commands,
    is_interaction, is_message_history, matching_request_hook, may_leave_messages_out,
    next_request_plugin, note_skipped_hooks, request_hook_lives, request_hooks, response_from_json,
    shielded,
};

use super::{Plugin, required_hooks};
use crate::api::NOREF;
use crate::handle::Lua;
use crate::host;
use crate::support::executor;

const HOLD_TIMED_OUT: &str = "timeout";

static HOLD_LIMIT_MS: AtomicU64 = AtomicU64::new(600_000);
static HOLDS: Mutex<BTreeMap<u64, Hold>> = Mutex::new(BTreeMap::new());
static HOLDS_STARTED: AtomicU64 = AtomicU64::new(0);

type Finished = Box<dyn FnOnce(HttpRequest, HttpDecision) + Send>;

struct AskedHook {
    plugin: usize,
    identifier: String,
    id: u64,
    hook: RequestHook,
}

impl AskedHook {
    fn plugin(&self) -> *mut Plugin {
        self.plugin as *mut Plugin
    }

    fn lives(&self) -> bool {
        request_hook_lives(self.plugin(), self.id)
    }
}

/// Whose answer a request waits for: an addon's, or the user's about the broken addon at this address.
enum Wait {
    Hook(AskedHook),
    Question(usize),
}

struct Hold {
    number: u64,
    wait: Wait,
    paused: Box<Interception>,
}

impl Hold {
    fn is_owned_by(&self, plugin: usize) -> bool {
        matches!(&self.wait, Wait::Hook(asked) if asked.plugin == plugin)
    }
}

#[derive(Default)]
struct Ending {
    is_expired: bool,
    has_failed: bool,
    response: Option<HttpResponse>,
    changes: Option<Value>,
}

enum Step {
    Next,
    Held(u64, Wait),
    Answered(HttpResponse),
    Through,
}

/// A request on its way past the addons, with all it takes to go on after one of them held it.
struct Interception {
    request: HttpRequest,
    is_changed: bool,
    is_guarded: bool,
    is_oversized: bool,
    page: Option<Page>,
    waived: BTreeSet<String>,
    asked: BTreeSet<String>,
    asking: Option<(usize, VecDeque<u64>)>,
    finished: Finished,
}

struct Outcome {
    request: HttpRequest,
    decision: HttpDecision,
    finished: Finished,
}

impl Outcome {
    fn report(self) {
        (self.finished)(self.request, self.decision);
    }
}

fn holds() -> MutexGuard<'static, BTreeMap<u64, Hold>> {
    HOLDS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Changes how long a held request may wait before it ends on its own.
pub fn set_hold_limit(limit: Duration) {
    let limit = u64::try_from(limit.as_millis()).unwrap_or(u64::MAX);
    HOLD_LIMIT_MS.store(limit, Ordering::Relaxed);
}

fn hold_limit() -> Duration {
    Duration::from_millis(HOLD_LIMIT_MS.load(Ordering::Relaxed))
}

/// How many requests addons or an open question hold right now.
pub fn requests_in_hand() -> usize {
    holds().len()
}

/// Ends a hold and tells whether it was still waiting. The request goes on from a worker.
pub fn finish_hold(exchange: u64, response: Option<HttpResponse>, changes: Option<Value>) -> bool {
    let ending = Ending {
        response,
        changes,
        ..Ending::default()
    };

    end_hold(exchange, ending, |_| true)
}

fn end_hold(exchange: u64, ending: Ending, is_meant: impl FnOnce(&Hold) -> bool) -> bool {
    let mut holds = holds();

    if !holds.get(&exchange).is_some_and(is_meant) {
        return false;
    }

    let hold = holds.remove(&exchange);
    drop(holds);

    if let Some(hold) = hold {
        executor::spawn(move || hold.resume(ending));
    }

    true
}

pub(super) fn finish_own_hold(
    lua: &Lua,
    exchange: u64,
    response: Option<HttpResponse>,
    changes: Option<Value>,
) {
    let ending = Ending {
        response,
        changes,
        ..Ending::default()
    };

    end_own_hold(lua, exchange, ending);
}

pub(super) fn fail_own_hold(lua: &Lua, exchange: u64) {
    let ending = Ending {
        has_failed: true,
        ..Ending::default()
    };

    end_own_hold(lua, exchange, ending);
}

fn end_own_hold(lua: &Lua, exchange: u64, ending: Ending) {
    let owner = host::plugin_of(lua) as usize;
    end_hold(exchange, ending, |hold| hold.is_owned_by(owner));
}

pub(super) fn end_holds_of(plugin: *mut Plugin, has_failed: bool) {
    let owner = plugin as usize;

    let owned: Vec<u64> = holds()
        .iter()
        .filter(|(_, hold)| hold.is_owned_by(owner))
        .map(|(exchange, _)| *exchange)
        .collect();

    for exchange in owned {
        let ending = Ending {
            has_failed,
            ..Ending::default()
        };

        end_hold(exchange, ending, |hold| hold.is_owned_by(owner));
    }
}

/// Keeps the request until its hold ends. The host lock is taken, so nobody can end the hold before it is there.
fn hold(exchange: u64, wait: Wait, paused: Box<Interception>) {
    let number = HOLDS_STARTED.fetch_add(1, Ordering::Relaxed);

    let broken = match &wait {
        Wait::Question(plugin) => Some(*plugin as *const Plugin),
        Wait::Hook(_) => None,
    };

    holds().insert(
        exchange,
        Hold {
            number,
            wait,
            paused,
        },
    );

    executor::after(hold_limit(), move || {
        let ending = Ending {
            is_expired: true,
            ..Ending::default()
        };

        end_hold(exchange, ending, |hold| hold.number == number)
    });

    if let Some(broken) = broken {
        required_hooks::ask(unsafe { &*broken }, exchange);
    }
}

impl Hold {
    fn resume(self, ending: Ending) {
        let outcome = {
            let _held = host::lock();
            let mut paused = self.paused;

            let step = match self.wait {
                Wait::Hook(asked) => paused.hear_hook(asked, ending),
                Wait::Question(_) => hear_user(ending),
            };

            paused.follow(step)
        };

        if let Some(outcome) = outcome {
            outcome.report();
        }
    }
}

fn hear_user(ending: Ending) -> Step {
    let response = if ending.is_expired {
        Some(required_hooks::unsent())
    } else {
        ending.response
    };

    response.map_or(Step::Next, Step::Answered)
}

impl Interception {
    fn new(request: HttpRequest, finished: Finished) -> Self {
        let page = may_leave_messages_out(&request)
            .then(|| history_pages::asked_for(&request))
            .flatten();

        Self {
            is_changed: false,
            is_guarded: false,
            is_oversized: request.body.len() > MAXIMUM_HTTP_BODY,
            page,
            waived: BTreeSet::new(),
            asked: BTreeSet::new(),
            asking: None,
            request,
            finished,
        }
    }

    fn follow(mut self: Box<Self>, mut step: Step) -> Option<Outcome> {
        loop {
            match step {
                Step::Next => step = self.step(),
                Step::Held(exchange, wait) => {
                    hold(exchange, wait, self);
                    return None;
                }
                Step::Answered(response) => return Some(self.ended(Some(response))),
                Step::Through => {
                    self.widen();
                    return Some(self.ended(None));
                }
            }
        }
    }

    fn step(&mut self) -> Step {
        if !self.is_guarded {
            return self.guard();
        }

        if self.is_oversized {
            return Step::Through;
        }

        match self.next_hook() {
            Some((plugin, id)) => self.ask(plugin, id),
            None => Step::Through,
        }
    }

    /// Holds a request that a broken plugin had to see until the user decides whether it may go out.
    fn guard(&mut self) -> Step {
        let broken = required_hooks::broken(
            &self.request.method,
            &self.request.path,
            self.is_oversized,
            &self.waived,
        );

        let Some(plugin) = broken else {
            self.is_guarded = true;
            return Step::Next;
        };

        self.waived.insert(plugin.identifier().to_owned());

        Step::Held(
            host::next_request(),
            Wait::Question(core::ptr::from_ref(plugin) as usize),
        )
    }

    fn next_hook(&mut self) -> Option<(*mut Plugin, u64)> {
        loop {
            if let Some((plugin, hooks)) = &mut self.asking {
                let plugin = *plugin as *mut Plugin;
                let next = hooks.pop_front();

                if let Some(id) = next.filter(|id| request_hook_lives(plugin, *id)) {
                    return Some((plugin, id));
                }
            }

            let plugin = next_request_plugin(&self.asked, &self.request.path)?;
            self.asked
                .insert(unsafe { (*plugin).identifier() }.to_owned());
            self.asking = Some((plugin as usize, request_hooks(plugin).into()));
        }
    }

    fn ask(&mut self, plugin: *mut Plugin, id: u64) -> Step {
        let Some(hook) = matching_request_hook(plugin, id, &self.request) else {
            return Step::Next;
        };

        if Lua::of_plugin(unsafe { &*plugin }).is_none() {
            return self.failed();
        }

        let asked = AskedHook {
            plugin: plugin as usize,
            identifier: unsafe { (*plugin).identifier() }.to_owned(),
            id,
            hook,
        };

        let returned = call_request_hook(plugin, hook.request, &self.request, None);

        self.hear(asked, returned)
    }

    fn hear(&mut self, asked: AskedHook, returned: Option<Returned>) -> Step {
        match returned {
            None => {
                host::hook_failed(asked.plugin(), asked.hook.required);
                self.failed()
            }
            Some(Returned { held: true, .. }) => Step::Held(self.request.id, Wait::Hook(asked)),
            Some(Returned { changes, .. }) => self.settle(&asked.identifier, changes, None),
        }
    }

    fn hear_hook(&mut self, asked: AskedHook, ending: Ending) -> Step {
        if ending.has_failed {
            if asked.lives() {
                host::hook_failed(asked.plugin(), asked.hook.required);
            }

            return self.failed();
        }

        if ending.is_expired && asked.hook.expired != NOREF && asked.lives() {
            let returned = call_request_hook(
                asked.plugin(),
                asked.hook.expired,
                &self.request,
                Some(HOLD_TIMED_OUT),
            );

            return self.hear(asked, returned);
        }

        self.settle(&asked.identifier, ending.changes, ending.response)
    }

    /// Leaves the other hooks of a failed addon out and looks again whether the request may go out without it.
    fn failed(&mut self) -> Step {
        self.asking = None;
        self.is_guarded = false;

        Step::Next
    }

    fn settle(
        &mut self,
        answerer: &str,
        changes: Option<Value>,
        response: Option<HttpResponse>,
    ) -> Step {
        let answered = changes
            .as_ref()
            .filter(|changes| changes.get("status").is_some())
            .map(response_from_json);

        if let Some(response) = response.or(answered) {
            note_skipped_hooks(answerer, &self.request);
            cache_gif_results(&self.request, &response);
            return Step::Answered(response);
        }

        if let Some(changes) = changes {
            apply_request_changes(&mut self.request, &changes);
            self.is_changed = true;
        }

        Step::Next
    }

    fn widen(&mut self) {
        let page = self
            .page
            .filter(|_| is_message_history(&self.request.method, &self.request.path));

        if let Some(page) = page {
            self.is_changed |= history_pages::widen(&mut self.request, page);
        }
    }

    fn ended(self: Box<Self>, response: Option<HttpResponse>) -> Outcome {
        Outcome {
            request: self.request,
            decision: HttpDecision {
                changed: self.is_changed,
                response,
            },
            finished: self.finished,
        }
    }
}

fn begin(mut request: HttpRequest, finished: Finished) -> Option<Outcome> {
    let is_oversized = request.body.len() > MAXIMUM_HTTP_BODY;

    let handled =
        if !is_oversized && is_interaction(&request.method, &request.path) && has_commands() {
            handle_interaction(&mut request)
        } else {
            None
        };

    let seen_body: &[u8] = if is_oversized { &[] } else { &request.body };

    if handled.is_some() || shielded(&request.method, &request.path, seen_body) {
        return Some(Outcome {
            request,
            decision: handled.unwrap_or_default(),
            finished,
        });
    }

    Box::new(Interception::new(request, finished)).follow(Step::Next)
}

/// Shows a request to the addons and calls `finished` with what they made of it: at once, or from a worker after an
/// addon held the request.
pub fn intercept_request_then(
    mut request: HttpRequest,
    finished: impl FnOnce(HttpRequest, HttpDecision) + Send + 'static,
) {
    request.id = host::next_request();

    let outcome = {
        let _held = host::lock();
        begin(request, Box::new(finished))
    };

    if let Some(outcome) = outcome {
        outcome.report();
    }
}

/// Shows a request to the addons and keeps this thread until none of them holds it.
pub fn intercept_request(request: &mut HttpRequest) -> HttpDecision {
    let (tell, told) = channel();

    intercept_request_then(core::mem::take(request), move |request, decision| {
        let _ = tell.send((request, decision));
    });

    let answer = told.try_recv().ok().or_else(|| wait_for(&told));

    let Some((seen, decision)) = answer else {
        return HttpDecision {
            response: Some(required_hooks::unsent()),
            ..HttpDecision::default()
        };
    };

    *request = seen;
    decision
}

#[cfg(not(target_os = "wasi"))]
fn wait_for<T>(told: &Receiver<T>) -> Option<T> {
    host::while_unlocked(|| told.recv().ok())
}

#[cfg(target_os = "wasi")]
fn wait_for<T>(told: &Receiver<T>) -> Option<T> {
    use std::sync::mpsc::TryRecvError;

    host::while_unlocked(|| {
        loop {
            executor::run_due();
            super::timers::fire_due();
            crate::network::http::finish_started();

            match told.try_recv() {
                Ok(answer) => return Some(answer),
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {}
            }
        }
    })
}
