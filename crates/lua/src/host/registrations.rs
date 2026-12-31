use core::ffi::c_int;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::api::Outcome;
use super::required_hooks::RequiredHook;
use super::rules::{PatchRule, TextRule};
use super::{Plugin, boundary};
use crate::api::NOREF;
use crate::handle::Lua;

/// One thing a plugin added to what Discord draws, named the way its list finds it again.
pub enum Registration {
    ComposerFormatter(c_int),
    Control(c_int),
    Decorator(u64),
    ImageRewriter(c_int),
    MediaSaveHandler(c_int),
    MenuAction(u64),
    MessageAction(u64),
    MessageBackground(c_int),
    NodeInsert(u64),
    NodePatch(c_int),
    NodePatchRule(Arc<PatchRule>),
    OutgoingTransform(c_int),
    ProfileTab(u64),
    Relabeler(c_int),
    RequestHook(u64),
    SheetStyler(c_int),
    TextRule(Arc<TextRule>),
    TextStyler(c_int),
    TextTransform(c_int),
}

#[derive(Default)]
pub struct Registrations {
    kept: BTreeMap<u64, Registration>,
    retired: Vec<c_int>,
    is_settling: bool,
}

pub(super) fn keep(lua: &mut Lua, plugin: &mut Plugin, registration: Registration) -> Outcome {
    let handle = super::next_request();
    plugin.registrations.kept.insert(handle, registration);
    lua.push_integer(handle as i64);

    Ok(1)
}

fn take<T>(list: &mut Vec<T>, wanted: impl Fn(&T) -> bool) -> Option<T> {
    list.iter()
        .position(wanted)
        .map(|position| list.remove(position))
}

fn take_function(list: &mut Vec<c_int>, reference: c_int) -> Vec<c_int> {
    take(list, |known| *known == reference)
        .into_iter()
        .collect()
}

fn take_inserts(plugin: &mut Plugin, wanted: impl Fn(&super::NodeInsert) -> bool) -> Vec<c_int> {
    let removed: Vec<super::NodeInsert> = plugin
        .node_inserts
        .extract_if(.., |entry| wanted(entry))
        .collect();
    super::sync_insert_prefixes();

    removed
        .into_iter()
        .flat_map(|entry| [entry.build, entry.press])
        .collect()
}

fn take_profile_tab(plugin: &mut Plugin, identifier: u64) -> Vec<c_int> {
    let footer = crate::wire::profile_tabs::footer_identifier(identifier);
    plugin
        .profile_tabs
        .retain(|tab| tab.identifier != identifier);
    let references = take_inserts(plugin, |entry| {
        entry.identifier == identifier || entry.prefix == footer
    });
    super::sync_profile_tabs();

    references
}

fn take_patch(plugin: &mut Plugin, wanted: impl Fn(&super::NodePatch) -> bool) -> Vec<c_int> {
    let removed = take(&mut plugin.node_patches, wanted);
    super::sync_patch_prefixes();

    removed.map(|entry| entry.reference).into_iter().collect()
}

fn take_action(list: &mut Vec<super::MessageAction>, identifier: u64) -> Vec<c_int> {
    take(list, |action| action.identifier == identifier)
        .into_iter()
        .flat_map(|action| [action.reference, action.when])
        .collect()
}

fn take_request_hook(plugin: &mut Plugin, identifier: u64) -> Vec<c_int> {
    let Some(hook) = take(&mut plugin.http_hooks, |hook| hook.id == identifier) else {
        return Vec::new();
    };

    if hook.required {
        take(&mut plugin.required_hooks, |required| {
            matches!(required, RequiredHook::Request { method, pattern }
                if *method == hook.method && *pattern == hook.pattern)
        });
    }

    vec![hook.request, hook.response, hook.failed, hook.expired]
}

/// Takes the registration off its list and returns the functions it held.
fn detach(plugin: &mut Plugin, registration: &Registration) -> Vec<c_int> {
    match registration {
        Registration::ComposerFormatter(reference) => {
            take_function(&mut plugin.composer_decorators, *reference)
        }
        Registration::Decorator(sequence) => take(&mut plugin.decorators, |decorator| {
            decorator.registration == *sequence
        })
        .into_iter()
        .flat_map(|decorator| [decorator.reference, decorator.press.unwrap_or(NOREF)])
        .collect(),
        Registration::ImageRewriter(reference) => {
            take(&mut plugin.image_rewriters, |(_, known)| known == reference)
                .map(|(_, reference)| reference)
                .into_iter()
                .collect()
        }
        Registration::MediaSaveHandler(reference) => {
            take_function(&mut plugin.media_save_handlers, *reference)
        }
        Registration::MenuAction(identifier) => take_action(&mut plugin.menu_actions, *identifier),
        Registration::MessageAction(identifier) => {
            take_action(&mut plugin.message_actions, *identifier)
        }
        Registration::MessageBackground(reference) => {
            take_function(&mut plugin.message_background_decorators, *reference)
        }
        Registration::NodeInsert(identifier) => {
            take_inserts(plugin, |entry| entry.identifier == *identifier)
        }
        Registration::NodePatch(reference) => {
            take_patch(plugin, |entry| entry.reference == *reference)
        }
        Registration::NodePatchRule(rule) => take_patch(plugin, |entry| {
            entry
                .rule
                .as_ref()
                .is_some_and(|known| Arc::ptr_eq(known, rule))
        }),
        Registration::OutgoingTransform(reference) => {
            let removed = take(&mut plugin.outgoing_message_transforms, |transform| {
                transform.reference == *reference
            });

            if removed.is_some_and(|transform| transform.required) {
                take(&mut plugin.required_hooks, |hook| {
                    matches!(hook, RequiredHook::MessageText)
                });
            }

            removed
                .map(|transform| transform.reference)
                .into_iter()
                .collect()
        }
        Registration::ProfileTab(identifier) => take_profile_tab(plugin, *identifier),
        Registration::Control(reference) => take(&mut plugin.control_handlers, |handler| {
            handler.reference == *reference
        })
        .map(|handler| handler.reference)
        .into_iter()
        .collect(),
        Registration::Relabeler(reference) => {
            take(&mut plugin.relabelers, |(_, known)| known == reference)
                .map(|(_, reference)| reference)
                .into_iter()
                .collect()
        }
        Registration::RequestHook(identifier) => take_request_hook(plugin, *identifier),
        Registration::SheetStyler(reference) => {
            take_function(&mut plugin.sheet_stylers, *reference)
        }
        Registration::TextRule(rule) => {
            take(&mut plugin.text_rules, |known| Arc::ptr_eq(known, rule));
            Vec::new()
        }
        Registration::TextStyler(reference) => take_function(&mut plugin.text_stylers, *reference),
        Registration::TextTransform(reference) => {
            take_function(&mut plugin.text_transforms, *reference)
        }
    }
}

/// Lets go of removed functions once nothing that still draws with them holds the lock.
fn settle(identifier: &str) {
    let _held = super::lock();

    let Some(plugin) = super::find(identifier) else {
        return;
    };

    let plugin = unsafe { &mut *plugin };

    if !plugin.registrations.is_settling {
        return;
    }

    plugin.registrations.is_settling = false;
    let retired = core::mem::take(&mut plugin.registrations.retired);

    let Some(mut lua) = plugin.lua() else {
        return;
    };

    for reference in retired {
        plugin.drawing.forget_callback(&mut lua, reference);
        boundary::forget_reference(plugin.identifier(), reference);
        lua.release(reference);
    }

    crate::wire::message_text::astral_wire_invalidate_transforms();
    crate::wire::patch::refresh_all_node_patches();
    super::refresh_decorations();
}

pub fn remove(lua: &mut Lua) -> Outcome {
    let handle = u64::try_from(lua.check_integer(1)?).unwrap_or(0);
    let plugin = unsafe { &mut *super::plugin_of(lua) };
    let registration = plugin.registrations.kept.remove(&handle);

    if let Some(registration) = &registration {
        let references = detach(plugin, registration);
        let registrations = &mut plugin.registrations;
        registrations
            .retired
            .extend(references.into_iter().filter(|known| *known != NOREF));

        if !core::mem::replace(&mut registrations.is_settling, true) {
            let identifier = plugin.identifier().to_owned();
            crate::support::executor::spawn(move || settle(&identifier));
        }
    }

    lua.push_bool(registration.is_some());

    Ok(1)
}
