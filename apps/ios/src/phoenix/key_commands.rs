use std::sync::{Once, OnceLock};

use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{Message, class, msg_send, sel};
use objc2_foundation::NSString;

use astral_core::lua::host::keys::{self, COMMAND, CONTROL, KeyCommand, OPTION, SHIFT};

use crate::runtime::swizzle::{self, Kind};

const APP_DELEGATE: &core::ffi::CStr = c"_TtC14LibdiscordHost11AppDelegate";
const COMMAND_FLAG: isize = 1 << 20;
const SHIFT_FLAG: isize = 1 << 17;
const CONTROL_FLAG: isize = 1 << 18;
const OPTION_FLAG: isize = 1 << 19;
const ACTION_TYPES: &core::ffi::CStr = c"v@:@";

type KeyCommands = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject;
type Pressed = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

static ORIGINAL: OnceLock<KeyCommands> = OnceLock::new();

unsafe extern "C" {
    static UIKeyInputUpArrow: &'static NSString;
    static UIKeyInputDownArrow: &'static NSString;
    static UIKeyInputLeftArrow: &'static NSString;
    static UIKeyInputRightArrow: &'static NSString;
    static UIKeyInputEscape: &'static NSString;
}

fn flags(modifiers: u8) -> isize {
    [
        (COMMAND, COMMAND_FLAG),
        (SHIFT, SHIFT_FLAG),
        (CONTROL, CONTROL_FLAG),
        (OPTION, OPTION_FLAG),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers & modifier != 0)
    .fold(0, |all, (_, flag)| all | flag)
}

fn uikit_input(input: &str) -> Retained<NSString> {
    let named = match input {
        "up" => Some(unsafe { UIKeyInputUpArrow }),
        "down" => Some(unsafe { UIKeyInputDownArrow }),
        "left" => Some(unsafe { UIKeyInputLeftArrow }),
        "right" => Some(unsafe { UIKeyInputRightArrow }),
        "escape" => Some(unsafe { UIKeyInputEscape }),
        _ => None,
    };

    if let Some(named) = named {
        return named.retain();
    }

    let literal = match input {
        "tab" => "\t",
        "return" => "\r",
        "space" => " ",
        "delete" => "\u{8}",
        other => other,
    };

    NSString::from_str(literal)
}

fn uikit_command(command: &KeyCommand) -> Option<Retained<AnyObject>> {
    let input = uikit_input(&command.input);
    let title = NSString::from_str(&command.title);

    let created: Option<Retained<AnyObject>> = unsafe {
        msg_send![
            class!(UIKeyCommand),
            keyCommandWithInput: &*input,
            modifierFlags: flags(command.modifiers),
            action: sel!(astralKeyCommand:)
        ]
    };

    let created = created?;

    unsafe {
        let _: () = msg_send![&*created, setDiscoverabilityTitle: &*title];
        let _: () = msg_send![&*created, setTitle: &*title];
        let _: () = msg_send![&*created, setWantsPriorityOverSystemBehavior: true];
    }

    Some(created)
}

unsafe extern "C-unwind" fn key_commands(
    delegate: *mut AnyObject,
    selector: Sel,
) -> *mut AnyObject {
    let original = ORIGINAL
        .get()
        .map_or(core::ptr::null_mut(), |original| unsafe {
            original(delegate, selector)
        });
    let commands = keys::commands();

    if commands.is_empty() {
        return original;
    }

    let merged: Retained<AnyObject> = unsafe { msg_send![class!(NSMutableArray), array] };

    if !original.is_null() {
        let _: () = unsafe { msg_send![&*merged, addObjectsFromArray: original] };
    }

    for command in commands.iter().filter_map(uikit_command) {
        let _: () = unsafe { msg_send![&*merged, addObject: &*command] };
    }

    Retained::autorelease_return(merged)
}

fn matching(sender: &AnyObject) -> Option<u64> {
    let input: Option<Retained<NSString>> = unsafe { msg_send![sender, input] };
    let input = input?.to_string();
    let modifiers: isize = unsafe { msg_send![sender, modifierFlags] };
    keys::commands()
        .into_iter()
        .find(|command| {
            uikit_input(&command.input).to_string() == input
                && flags(command.modifiers) == modifiers
        })
        .map(|command| command.id)
}

unsafe extern "C-unwind" fn pressed(
    _delegate: *mut AnyObject,
    _selector: Sel,
    sender: *mut AnyObject,
) {
    let Some(sender) = (unsafe { sender.as_ref() }) else {
        return;
    };

    if let Some(id) = matching(sender) {
        keys::press(id);
    }
}

fn add_action(class: &AnyClass) -> bool {
    let action = unsafe { core::mem::transmute::<Pressed, Imp>(pressed) };
    unsafe {
        class_addMethod(
            core::ptr::from_ref(class).cast_mut(),
            sel!(astralKeyCommand:),
            action,
            ACTION_TYPES.as_ptr(),
        )
    }
    .as_bool()
}

fn hook_key_commands(class: &AnyClass) -> bool {
    let replacement = unsafe { core::mem::transmute::<KeyCommands, Imp>(key_commands) };

    let Some(previous) =
        (unsafe { swizzle::replace(class, &Kind::Instance, sel!(keyCommands), replacement) })
    else {
        return false;
    };

    let _ = ORIGINAL.set(unsafe { core::mem::transmute::<Imp, KeyCommands>(previous) });
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralInstallKeyCommands() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let Some(class) = AnyClass::get(APP_DELEGATE) else {
            astral_core::app::developer_log(
                "phoenix: the host app delegate was not found; astral.keys is unavailable",
            );
            return;
        };

        if add_action(class) && hook_key_commands(class) {
            keys::set_supported(true);
        } else {
            astral_core::app::developer_log(
                "phoenix: the host app delegate has no keyCommands; astral.keys is unavailable",
            );
        }
    });
}
