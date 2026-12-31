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
    /// How far down the screen the finger is, in points.
    Moved(f32),
    Up,
    Cancelled,
}

enum Step {
    Offset(f32),
    Done { offset: f32, is_hold: bool },
}

struct Drag {
    steps: Sender<Step>,
    from: Option<f32>,
    offset: f32,
    reported: f32,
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

impl Drag {
    fn moved(&mut self, y: f32) {
        self.offset = y - *self.from.get_or_insert(y);
        self.has_moved |= self.offset.abs() >= HELD_STILL_WITHIN;

        if (self.offset - self.reported).abs() >= REPORTED_EVERY {
            self.reported = self.offset;
            let _ = self.steps.send(Step::Offset(self.offset));
        }
    }

    fn finish(self, was_cancelled: bool) {
        let _ = self.steps.send(Step::Done {
            offset: self.offset,
            is_hold: !self.has_moved && !was_cancelled,
        });
    }
}

/// Runs the addon's calls in order, off the thread that draws, and skips offsets it is too slow for.
fn report(identifier: &str, steps: &Receiver<Step>) {
    let tell = |offset: f32, done: bool| {
        crate::lua::host::nodes::drag_inserted_node(identifier, f64::from(offset), done);
    };

    tell(0.0, false);

    while let Ok(first) = steps.recv() {
        let mut latest = first;

        while matches!(latest, Step::Offset(_))
            && let Ok(next) = steps.try_recv()
        {
            latest = next;
        }

        match latest {
            Step::Offset(offset) => tell(offset, false),
            Step::Done { offset, is_hold } => {
                tell(offset, true);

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
        offset: 0.0,
        reported: 0.0,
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

    if let Touch::Moved(y) = touch {
        return finger.drag.as_mut().map(|drag| drag.moved(y)).is_some();
    }

    finger
        .drag
        .take()
        .map(|drag| drag.finish(touch != Touch::Up))
        .is_some()
}
