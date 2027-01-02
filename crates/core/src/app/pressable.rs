pub use crate::lua::host::INSERTED_SLIDER_PREFIX;
use crate::lua::host::OVERLAY_ACTION_PREFIX;
use crate::lua::host::{INSERTED_TOUCH_PREFIX, INSERTED_WATCH_PREFIX};
use crate::settings::navigator;

const SLIDER_PREFIX: &str = "astral.slider.";
const INSERTED_PREFIX: &str = "astral.tap.";
const MESSAGE_ACTION_PREFIX: &str = "astral.action.";
const TAG_PREFIX: &str = "astral.tag.";
const REPEAT_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

static LAST_PRESS: std::sync::Mutex<Option<(String, std::time::Instant)>> =
    std::sync::Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressable {
    Ignored,
    Slider,
    Navigator,
    Inserted,
    MessageAction,
}

pub fn pressable(identifier: &str) -> Pressable {
    if identifier.starts_with(crate::wire::profile_tabs::TAB_PREFIX) {
        Pressable::Inserted
    } else if identifier.starts_with(SLIDER_PREFIX)
        || identifier.starts_with(INSERTED_SLIDER_PREFIX)
    {
        Pressable::Slider
    } else if identifier.starts_with(INSERTED_PREFIX)
        || identifier.starts_with(INSERTED_TOUCH_PREFIX)
        || identifier.starts_with(INSERTED_WATCH_PREFIX)
        || identifier.starts_with(TAG_PREFIX)
        || identifier.starts_with(OVERLAY_ACTION_PREFIX)
        || identifier.starts_with(super::toasts::PREFIX)
        || identifier.starts_with(super::phoenix_sheets::PREFIX)
        || identifier.starts_with(super::reply_jump::PREFIX)
    {
        Pressable::Inserted
    } else if identifier.starts_with(MESSAGE_ACTION_PREFIX) {
        Pressable::MessageAction
    } else if navigator::handles(identifier) {
        Pressable::Navigator
    } else {
        Pressable::Ignored
    }
}

fn last_press() -> std::sync::MutexGuard<'static, Option<(String, std::time::Instant)>> {
    LAST_PRESS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn repeats(
    previous: Option<&(String, std::time::Instant)>,
    identifier: &str,
    now: std::time::Instant,
) -> bool {
    previous.is_some_and(|(pressed, at)| {
        pressed == identifier && now.saturating_duration_since(*at) < REPEAT_WINDOW
    })
}

fn repeated(identifier: &str) -> bool {
    repeats(last_press().as_ref(), identifier, std::time::Instant::now())
}

fn remember_press(identifier: &str) {
    *last_press() = Some((identifier.to_owned(), std::time::Instant::now()));
}

pub fn press(identifier: &str) -> bool {
    let kind = pressable(identifier);

    if !matches!(kind, Pressable::Inserted | Pressable::Navigator) {
        return dispatch(identifier, kind);
    }

    if repeated(identifier) {
        return true;
    }

    let handled = dispatch(identifier, kind);

    if handled {
        remember_press(identifier);
    }

    handled
}

fn dispatch(identifier: &str, kind: Pressable) -> bool {
    match kind {
        Pressable::Navigator => {
            navigator::tap(identifier);
            true
        }
        Pressable::Inserted if identifier.starts_with(crate::wire::profile_tabs::TAB_PREFIX) => {
            press_profile_tab(identifier)
        }
        Pressable::Inserted if identifier.starts_with(super::toasts::PREFIX) => {
            super::toasts::press(identifier)
        }
        Pressable::Inserted if identifier.starts_with(super::phoenix_sheets::PREFIX) => {
            super::phoenix_sheets::press(identifier)
        }
        Pressable::Inserted if identifier.starts_with(super::reply_jump::PREFIX) => {
            super::reply_jump::press(identifier)
        }
        Pressable::Inserted if identifier.starts_with(TAG_PREFIX) => {
            crate::lua::host::nodes::press_decoration(identifier)
        }
        Pressable::Inserted if identifier.starts_with(OVERLAY_ACTION_PREFIX) => {
            crate::lua::host::nodes::press_message_action(identifier)
        }
        Pressable::Inserted => crate::lua::host::nodes::press_inserted_node(identifier),
        Pressable::MessageAction => crate::lua::host::nodes::press_message_action(identifier),
        Pressable::Slider => true,
        Pressable::Ignored => false,
    }
}

fn held_action(identifier: &str, place: usize) -> Option<&str> {
    identifier
        .strip_prefix(INSERTED_PREFIX)?
        .split(':')
        .nth(1)?
        .split(crate::lua::host::nodes::LONG_ACTION_SEPARATOR)
        .nth(place)
        .filter(|action| !action.is_empty())
}

pub fn holds_long_action(identifier: &str) -> bool {
    held_action(identifier, 1).is_some() || holds_drag_action(identifier)
}

pub fn holds_drag_action(identifier: &str) -> bool {
    held_action(identifier, 2).is_some()
}

pub fn long_press(identifier: &str) -> bool {
    identifier.starts_with(INSERTED_PREFIX)
        && crate::lua::host::nodes::long_press_inserted_node(identifier)
}

fn press_profile_tab(identifier: &str) -> bool {
    let pressed = crate::wire::profile_tabs::press(identifier);

    if pressed {
        crate::lua::host::platform(crate::lua::host::platform_call::Call::RefreshDecorations);
    }

    pressed
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::{REPEAT_WINDOW, repeats};

    #[test]
    fn a_second_press_counts_only_after_the_window() {
        let pressed = Instant::now();
        let previous = ("astral.back".to_owned(), pressed);
        let late = pressed + REPEAT_WINDOW;

        assert!(repeats(Some(&previous), "astral.back", pressed));
        assert!(!repeats(Some(&previous), "astral.back", late));
        assert!(!repeats(Some(&previous), "astral.other", pressed));
        assert!(!repeats(None, "astral.back", pressed));
    }
}
