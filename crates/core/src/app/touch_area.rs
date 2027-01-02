use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde_json::{Value, json};

use crate::lua::host::nodes;
use crate::support::executor;

pub use crate::lua::host::INSERTED_TOUCH_PREFIX as PREFIX;
pub use crate::lua::host::INSERTED_WATCH_PREFIX as WATCH_PREFIX;

const MOST_WAITING: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Move => "move",
            Self::Up => "up",
        }
    }
}

/// A finger on the screen, where the phone measures it from the window's corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    pub id: u64,
    pub phase: Phase,
    pub x: f64,
    pub y: f64,
}

/// Where a node that asked for touches is in the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub identifier: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    fn holds(&self, finger: &Finger) -> bool {
        (self.x..self.x + self.width).contains(&finger.x)
            && (self.y..self.y + self.height).contains(&finger.y)
    }
}

/// A finger that is down: its number for the addon, or none when it landed beside the area.
struct Down {
    id: u64,
    number: Option<usize>,
    x: f64,
    y: f64,
}

struct Held {
    surface: u64,
    area: Area,
    since: Instant,
    down: Vec<Down>,
}

struct Waiting {
    identifier: String,
    touches: Vec<Value>,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);
static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

fn locked<T>(state: &'static Mutex<T>) -> MutexGuard<'static, T> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether the node with this identifier asked for touches, for itself or beside what is in it.
pub fn is_area(identifier: &str) -> bool {
    identifier.starts_with(PREFIX) || identifier.starts_with(WATCH_PREFIX)
}

/// Whether a node that asks for touches was drawn, so the phone has to look for one.
pub fn wanted() -> bool {
    nodes::has_touch_areas()
}

impl Held {
    fn touch(&self, number: usize, phase: Phase, x: f64, y: f64) -> Value {
        json!({
            "finger": number,
            "phase": phase.name(),
            "x": x - self.area.x,
            "y": y - self.area.y,
            "time": self.since.elapsed().as_secs_f64() * 1000.0,
        })
    }

    fn free_number(&self) -> usize {
        (1..)
            .find(|number| self.down.iter().all(|down| down.number != Some(*number)))
            .unwrap_or(1)
    }

    fn land(&mut self, finger: &Finger) -> Option<Value> {
        if self.down.iter().any(|down| down.id == finger.id) {
            return None;
        }

        let number = self.area.holds(finger).then(|| self.free_number());
        self.down.push(Down {
            id: finger.id,
            number,
            x: finger.x,
            y: finger.y,
        });

        number.map(|number| self.touch(number, Phase::Down, finger.x, finger.y))
    }

    fn drag(&mut self, finger: &Finger) -> Option<Value> {
        let down = self
            .down
            .iter_mut()
            .find(|down| down.id == finger.id && (down.x, down.y) != (finger.x, finger.y))?;
        (down.x, down.y) = (finger.x, finger.y);
        let number = down.number?;

        Some(self.touch(number, Phase::Move, finger.x, finger.y))
    }

    fn lift(&mut self, finger: &Finger) -> Option<Value> {
        let at = self.down.iter().position(|down| down.id == finger.id)?;
        let number = self.down.remove(at).number?;

        Some(self.touch(number, Phase::Up, finger.x, finger.y))
    }

    fn follow(&mut self, finger: &Finger) -> Option<Value> {
        match finger.phase {
            Phase::Down => self.land(finger),
            Phase::Move => self.drag(finger),
            Phase::Up => self.lift(finger),
        }
    }
}

fn deliver() {
    let waiting = core::mem::take(&mut *locked(&WAITING));

    for Waiting {
        identifier,
        touches,
    } in waiting
    {
        nodes::touch_inserted_node(&identifier, &Value::Array(touches));
    }
}

fn is_move(touch: &Value) -> bool {
    touch["phase"] == Phase::Move.name()
}

/// Keeps touches until the addon can take them, so all that came meanwhile arrive in one call.
fn tell(identifier: &str, touches: Vec<Value>) {
    if touches.is_empty() {
        return;
    }

    let mut waiting = locked(&WAITING);
    let was_idle = waiting.is_empty();

    match waiting
        .last_mut()
        .filter(|last| last.identifier == identifier)
    {
        Some(last) => {
            last.touches.extend(touches);

            while last.touches.len() > MOST_WAITING
                && let Some(at) = last.touches.iter().position(is_move)
            {
                last.touches.remove(at);
            }
        }
        None => waiting.push(Waiting {
            identifier: identifier.to_owned(),
            touches,
        }),
    }

    drop(waiting);

    if was_idle {
        executor::spawn_in_order("touches".to_owned(), deliver);
    }
}

fn starts(fingers: &[Finger]) -> Option<&Finger> {
    match fingers {
        [finger] if finger.phase == Phase::Down => Some(finger),
        _ => None,
    }
}

/// Follows the fingers that began in a node that asked for touches, and tells whether the event
/// belongs to that node. Discord must not see such an event, or its list would scroll. A node that only
/// watches leaves the event to the views in it.
pub fn touched(
    surface: u64,
    fingers: &[Finger],
    area_at: impl FnOnce(&Finger) -> Option<Area>,
) -> bool {
    let mut held = locked(&HELD);

    if held.is_none() {
        let Some(area) = starts(fingers).and_then(area_at) else {
            return false;
        };

        *held = Some(Held {
            surface,
            area,
            since: Instant::now(),
            down: Vec::new(),
        });
    }

    let Some(current) = held.as_mut().filter(|current| current.surface == surface) else {
        return false;
    };

    let touches = fingers
        .iter()
        .filter_map(|finger| current.follow(finger))
        .collect();
    let identifier = current.area.identifier.clone();

    if current.down.is_empty() {
        *held = None;
    }

    drop(held);
    tell(&identifier, touches);

    !identifier.starts_with(WATCH_PREFIX)
}

/// Lifts every finger, for when the phone takes the screen away in the middle of a touch.
pub fn let_go() {
    let Some(held) = locked(&HELD).take() else {
        return;
    };

    let touches = held
        .down
        .iter()
        .filter_map(|down| Some(held.touch(down.number?, Phase::Up, down.x, down.y)))
        .collect();

    tell(&held.area.identifier, touches);
}
