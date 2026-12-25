use core::ffi::CStr;
use std::sync::OnceLock;
use std::time::Duration;

use astral_core::app::forwarded_notifications;
use block2::{DynBlock, RcBlock};
use dispatch2::{DispatchQueue, DispatchTime};
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, ClassBuilder, Imp, ProtocolBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::NSString;

use super::background_wake::observe;
use crate::runtime::shared::{Sendable, Shared};
use crate::runtime::swizzle;

const INTENT: &CStr = c"AstralShowNotificationIntent";
const RESPONSE: &CStr = c"AstralShowNotificationIntentResponse";
const HANDLER: &CStr = c"AstralShowNotificationIntentHandler";
const HANDLING: &CStr = c"AstralShowNotificationIntentHandling";
const CODE: &CStr = c"_code";
const SUCCESS: isize = 4;
const FAILURE: isize = 5;
const SENDING_TIME: Duration = Duration::from_secs(1);
const HANDLER_FOR_INTENT_TYPES: &CStr = c"@@:@@";

type Completion = DynBlock<dyn Fn(*mut AnyObject)>;

type HandlerForIntent = unsafe extern "C-unwind" fn(
    *mut AnyObject,
    Sel,
    *mut AnyObject,
    *mut AnyObject,
) -> *mut AnyObject;

type HandleNotification =
    unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut Completion);

type CodeGetter = unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> isize;
type CodeSetter = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, isize);

static ORIGINAL: OnceLock<HandlerForIntent> = OnceLock::new();
static HANDLER_OBJECT: OnceLock<Shared<AnyObject>> = OnceLock::new();

unsafe extern "C" {
    static UIApplicationDidFinishLaunchingNotification: &'static NSString;
}

fn code_of(response: &AnyObject) -> Option<*mut isize> {
    let variable = response.class().instance_variable(CODE)?;

    Some(unsafe { variable.load_ptr::<isize>(response) })
}

unsafe extern "C-unwind" fn code(response: *mut AnyObject, _: Sel) -> isize {
    code_of(unsafe { &*response }).map_or(0, |code| unsafe { *code })
}

unsafe extern "C-unwind" fn set_code(response: *mut AnyObject, _: Sel, value: isize) {
    if let Some(code) = code_of(unsafe { &*response }) {
        unsafe { *code = value };
    }
}

fn answer(code: isize) -> Option<Retained<AnyObject>> {
    let response: Retained<AnyObject> = unsafe { msg_send![AnyClass::get(RESPONSE)?, new] };
    let stored = code_of(&response)?;
    unsafe { *stored = code };

    Some(response)
}

fn parameter(intent: &AnyObject, name: &str) -> String {
    let value: Option<Retained<AnyObject>> =
        unsafe { msg_send![intent, valueForKey: &*NSString::from_str(name)] };

    value
        .and_then(|value| value.downcast_ref::<NSString>().map(ToString::to_string))
        .unwrap_or_default()
}

unsafe extern "C-unwind" fn handle(
    _: *mut AnyObject,
    _: Sel,
    intent: *mut AnyObject,
    completion: *mut Completion,
) {
    let intent = unsafe { &*intent };
    let title = parameter(intent, "heading");
    let subtitle = parameter(intent, "subheading");
    let message = parameter(intent, "message");

    let Some(completion) = (unsafe { RcBlock::copy(completion) }).map(Sendable) else {
        return;
    };

    std::thread::spawn(move || {
        let shown = forwarded_notifications::receive(&title, &subtitle, &message);
        let code = if shown { SUCCESS } else { FAILURE };
        let when = DispatchTime::try_from(SENDING_TIME).unwrap_or(DispatchTime::NOW);

        let _ = DispatchQueue::main().after(when, move || {
            let response = answer(code);
            let response = response
                .as_deref()
                .map_or(core::ptr::null_mut(), |response| {
                    core::ptr::from_ref(response).cast_mut()
                });
            completion.into_inner().call((response,));
        });
    });
}

unsafe extern "C-unwind" fn handler_for_intent(
    delegate: *mut AnyObject,
    selector: Sel,
    application: *mut AnyObject,
    intent: *mut AnyObject,
) -> *mut AnyObject {
    let ours = unsafe { intent.as_ref() }.is_some_and(|intent| intent.class().name() == INTENT);

    if ours && let Some(handler) = HANDLER_OBJECT.get() {
        return Retained::autorelease_ptr(handler.0.clone());
    }

    ORIGINAL
        .get()
        .map_or(core::ptr::null_mut(), |original| unsafe {
            original(delegate, selector, application, intent)
        })
}

fn register_intent() -> Option<()> {
    ClassBuilder::new(INTENT, AnyClass::get(c"INIntent")?)?.register();

    let mut response = ClassBuilder::new(RESPONSE, AnyClass::get(c"INIntentResponse")?)?;
    response.add_ivar::<isize>(CODE);
    let getter: CodeGetter = code;
    let setter: CodeSetter = set_code;

    unsafe {
        response.add_method(sel!(code), getter);
        response.add_method(sel!(setCode:), setter);
    }

    response.register();

    Some(())
}

fn handling() -> Option<&'static AnyProtocol> {
    AnyProtocol::get(HANDLING).or_else(|| Some(ProtocolBuilder::new(HANDLING)?.register()))
}

fn register_handler() -> Option<()> {
    let mut handler = ClassBuilder::new(HANDLER, class!(NSObject))?;
    let method: HandleNotification = handle;
    handler.add_protocol(handling()?);
    unsafe { handler.add_method(sel!(handleShowNotification:completion:), method) };
    let handler: Retained<AnyObject> = unsafe { msg_send![handler.register(), new] };
    let _ = HANDLER_OBJECT.set(Shared(handler));

    Some(())
}

fn answer_intents() {
    let application: Retained<AnyObject> =
        unsafe { msg_send![class!(UIApplication), sharedApplication] };

    let delegate: Option<Retained<AnyObject>> = unsafe { msg_send![&*application, delegate] };

    let Some(delegate) = delegate else {
        return;
    };

    let class = delegate.class();
    let selector = sel!(application:handlerForIntent:);
    let handler: HandlerForIntent = handler_for_intent;
    let replacement = unsafe { core::mem::transmute::<HandlerForIntent, Imp>(handler) };

    if let Some(original) = unsafe { swizzle::install(class, selector, replacement) } {
        let _ = ORIGINAL.set(unsafe { core::mem::transmute::<Imp, HandlerForIntent>(original) });
        return;
    }

    unsafe {
        class_addMethod(
            core::ptr::from_ref::<AnyClass>(class).cast_mut(),
            selector,
            replacement,
            HANDLER_FOR_INTENT_TYPES.as_ptr(),
        )
    };
}

pub fn install() {
    if register_intent()
        .and_then(|()| register_handler())
        .is_some()
    {
        observe(
            unsafe { UIApplicationDidFinishLaunchingNotification },
            answer_intents,
        );
    }
}
