use std::sync::OnceLock;

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_foundation::NSURL;

use crate::runtime::swizzle::{Kind, replace};

type Play = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

static ORIGINAL_PLAY: OnceLock<Play> = OnceLock::new();

fn sound_name(manager: &AnyObject, key: *mut AnyObject) -> Option<String> {
    let key = unsafe { key.as_ref() }?;
    let player: Option<Retained<AnyObject>> = unsafe { msg_send![manager, playerForKey: key] };
    let url: Option<Retained<NSURL>> = unsafe { msg_send![&*player?, url] };
    let file = url?.lastPathComponent()?.to_string();

    Some(
        file.rsplit_once('.')
            .map_or(file.clone(), |(stem, _)| stem.to_owned()),
    )
}

unsafe extern "C-unwind" fn play(manager: *mut AnyObject, selector: Sel, key: *mut AnyObject) {
    let silenced = unsafe { manager.as_ref() }
        .and_then(|manager| sound_name(manager, key))
        .is_some_and(|name| astral_core::app::discord_sound_silenced(&name));

    if silenced {
        return;
    }

    if let Some(original) = ORIGINAL_PLAY.get() {
        unsafe { original(manager, selector, key) }
    }
}

fn takes_object_key(class: &AnyClass, selector: Sel) -> bool {
    class
        .instance_method(selector)
        .and_then(|method| method.argument_type(2))
        .is_some_and(|kind| kind.to_bytes().first() == Some(&b'@'))
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralInstallDiscordSounds() {
    let Some(manager) = AnyClass::get(c"DCDSoundManager") else {
        return;
    };

    let selector = sel!(play:);

    if ORIGINAL_PLAY.get().is_some()
        || !takes_object_key(manager, selector)
        || manager.instance_method(sel!(playerForKey:)).is_none()
    {
        return;
    }

    let replacement = unsafe { core::mem::transmute::<Play, Imp>(play) };

    if let Some(original) = unsafe { replace(manager, &Kind::Instance, selector, replacement) } {
        let _ = ORIGINAL_PLAY.set(unsafe { core::mem::transmute::<Imp, Play>(original) });
    }
}
