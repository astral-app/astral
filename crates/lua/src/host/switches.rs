use std::sync::{Mutex, MutexGuard, PoisonError};

use super::platform_call::Call;

const NORMAL_RATE: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    KeepAwake,
    KeepAlive,
    PrivacyScreen,
}

struct Owned {
    switches: Vec<(Switch, String)>,
    rates: Vec<(String, f64)>,
}

static OWNED: Mutex<Owned> = Mutex::new(Owned {
    switches: Vec::new(),
    rates: Vec::new(),
});

fn owned() -> MutexGuard<'static, Owned> {
    OWNED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn apply(switch: Switch, on: bool) -> bool {
    super::platform_flag(match switch {
        Switch::KeepAwake => Call::KeepAwake { on },
        Switch::KeepAlive => Call::KeepAlive { on },
        Switch::PrivacyScreen => Call::PrivacyScreen { on },
    })
}

fn release(plugin: &str, switch: Switch) -> bool {
    let mut owned = owned();
    owned
        .switches
        .retain(|(held, owner)| *held != switch || owner != plugin);

    !owned.switches.iter().any(|(held, _)| *held == switch)
}

/// Turns a phone feature on for a plugin, or off once no other plugin still wants it.
pub fn set(plugin: &str, switch: Switch, on: bool) -> bool {
    let is_unwanted = release(plugin, switch);

    if !on {
        return !is_unwanted || apply(switch, false);
    }

    let applied = apply(switch, true);

    if applied {
        owned().switches.push((switch, plugin.to_owned()));
    }

    applied
}

/// Plays audio at the speed the plugin that asked last wants.
pub fn set_rate(plugin: &str, rate: f64) -> bool {
    let applied = super::platform_flag(Call::SetAudioRate { rate });

    if applied {
        let mut owned = owned();
        owned.rates.retain(|(owner, _)| owner != plugin);
        owned.rates.push((plugin.to_owned(), rate));
    }

    applied
}

fn rate_after(plugin: &str) -> Option<f64> {
    let mut owned = owned();
    let current = owned.rates.last().map(|(_, rate)| *rate);
    owned.rates.retain(|(owner, _)| owner != plugin);
    let next = owned.rates.last().map_or(NORMAL_RATE, |(_, rate)| *rate);

    current
        .is_some_and(|current| current.to_bits() != next.to_bits())
        .then_some(next)
}

pub fn forget(plugin: &str) {
    let held: Vec<Switch> = owned()
        .switches
        .iter()
        .filter(|(_, owner)| owner == plugin)
        .map(|(switch, _)| *switch)
        .collect();

    for switch in held {
        set(plugin, switch, false);
    }

    if let Some(rate) = rate_after(plugin) {
        super::platform(Call::SetAudioRate { rate });
    }
}
