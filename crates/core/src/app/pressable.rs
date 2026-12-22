pub use crate::lua::host::INSERTED_SLIDER_PREFIX;
use crate::lua::host::OVERLAY_ACTION_PREFIX;
use crate::settings::navigator;

const SLIDER_PREFIX: &str = "astral.slider.";
const INSERTED_PREFIX: &str = "astral.tap.";
const MESSAGE_ACTION_PREFIX: &str = "astral.action.";
const TAG_PREFIX: &str = "astral.tag.";
const REPEAT_WINDOW: std::time::Duration = std::time::Duration::from_millis(300);

static LAST_INSERTED_PRESS: std::sync::Mutex<Option<(String, std::time::Instant)>> =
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

fn last_inserted_press() -> std::sync::MutexGuard<'static, Option<(String, std::time::Instant)>> {
    LAST_INSERTED_PRESS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn repeated(identifier: &str) -> bool {
    last_inserted_press()
        .as_ref()
        .is_some_and(|(previous, at)| previous == identifier && at.elapsed() < REPEAT_WINDOW)
}

fn remember_inserted_press(identifier: &str) {
    *last_inserted_press() = Some((identifier.to_owned(), std::time::Instant::now()));
}

pub fn press(identifier: &str) -> bool {
    let kind = pressable(identifier);

    if kind != Pressable::Inserted {
        return dispatch(identifier, kind);
    }

    if repeated(identifier) {
        return true;
    }

    let handled = dispatch(identifier, kind);

    if handled {
        remember_inserted_press(identifier);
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

pub fn holds_long_action(identifier: &str) -> bool {
    identifier.starts_with(INSERTED_PREFIX)
        && identifier
            .split(':')
            .nth(1)
            .and_then(|actions| actions.split_once(crate::lua::host::nodes::LONG_ACTION_SEPARATOR))
            .is_some_and(|(_, held)| !held.is_empty())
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
