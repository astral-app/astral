//! Follows the finger that holds a node with a `drag_action`. The platforms report every touch, because the
//! addon may redraw the node, and with it the view that was held, while the finger is still down.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::pressable;

const REPORTED_EVERY: f32 = 2.0;
const HELD_STILL_WITHIN: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down,
    /// How far across and down the screen the finger is, in points.
    Moved([f32; 2]),
    Up,
    Cancelled,
}

/// Where the finger is on the screen, once it moved, and how far that is from where the drag began.
#[derive(Clone, Copy, Default)]
struct Place {
    at: Option<[f32; 2]>,
    offset: [f32; 2],
}

enum Step {
    Moved(Place),
    Done { place: Place, is_hold: bool },
}

struct Drag {
    steps: Sender<Step>,
    from: Option<[f32; 2]>,
    place: Place,
    reported: [f32; 2],
    has_moved: bool,
}

#[derive(Default)]
struct Finger {
    is_down: bool,
    drag: Option<Drag>,
}

static FINGER: Mutex<Finger> = Mutex::new(Finger {
    is_down: false,
    drag: None,
});

fn finger() -> MutexGuard<'static, Finger> {
    FINGER.lock().unwrap_or_else(PoisonError::into_inner)
}

fn distance(from: [f32; 2], to: [f32; 2]) -> f32 {
    (to[0] - from[0]).hypot(to[1] - from[1])
}

impl Drag {
    fn moved(&mut self, at: [f32; 2]) {
        let from = *self.from.get_or_insert(at);
        let offset = [at[0] - from[0], at[1] - from[1]];
        self.place = Place {
            at: Some(at),
            offset,
        };
        self.has_moved |= distance([0.0; 2], offset) >= HELD_STILL_WITHIN;

        if distance(self.reported, offset) >= REPORTED_EVERY {
            self.reported = offset;
            let _ = self.steps.send(Step::Moved(self.place));
        }
    }

    fn finish(self, was_cancelled: bool) {
        let _ = self.steps.send(Step::Done {
            place: self.place,
            is_hold: !self.has_moved && !was_cancelled,
        });
    }
}

/// Runs the addon's calls in order, off the thread that draws, and skips offsets it is too slow for.
fn report(identifier: &str, steps: &Receiver<Step>) {
    let tell = |place: Place, done: bool| {
        crate::lua::host::nodes::drag_inserted_node(
            identifier,
            place.at.map(|at| at.map(f64::from)),
            place.offset.map(f64::from),
            done,
        );
    };

    tell(Place::default(), false);

    while let Ok(first) = steps.recv() {
        let mut latest = first;

        while matches!(latest, Step::Moved(_))
            && let Ok(next) = steps.try_recv()
        {
            latest = next;
        }

        match latest {
            Step::Moved(place) => tell(place, false),
            Step::Done { place, is_hold } => {
                tell(place, true);

                if is_hold {
                    pressable::long_press(identifier);
                }

                return;
            }
        }
    }
}

/// Answers a long press: a node with a `drag_action` follows the finger from here, any other sends its
/// `long_action` at once.
pub fn hold(identifier: &str) -> bool {
    if !pressable::holds_drag_action(identifier) {
        return pressable::long_press(identifier);
    }

    let mut finger = finger();

    if !finger.is_down {
        drop(finger);
        return pressable::long_press(identifier);
    }

    if finger.drag.is_some() {
        return true;
    }

    let (steps, reported) = channel();
    let held = identifier.to_owned();
    std::thread::spawn(move || report(&held, &reported));
    finger.drag = Some(Drag {
        steps,
        from: None,
        place: Place::default(),
        reported: [0.0; 2],
        has_moved: false,
    });

    true
}

pub fn is_dragging() -> bool {
    finger().drag.is_some()
}

/// Notes a touch, and answers whether it belongs to a node being dragged, so nothing else should act on it.
pub fn touched(touch: Touch) -> bool {
    let mut finger = finger();
    finger.is_down = matches!(touch, Touch::Down | Touch::Moved(_));

    if let Touch::Moved(at) = touch {
        return finger.drag.as_mut().map(|drag| drag.moved(at)).is_some();
    }

    finger
        .drag
        .take()
        .map(|drag| drag.finish(touch != Touch::Up))
        .is_some()
}
