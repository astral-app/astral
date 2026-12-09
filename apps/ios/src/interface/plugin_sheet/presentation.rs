use core::ptr::NonNull;

use astral_core::app;
use block2::RcBlock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, Bool};
use objc2::{DefinedClass, MainThreadMarker, Message, class, msg_send, sel};
use objc2_core_foundation::CGFloat;
use objc2_foundation::{NSArray, NSDictionary};
use serde_json::Value;

use crate::phoenix::image::top_controller;
use crate::runtime::bridging::json_value;

use super::spec::{spec_flag, truthy};
use super::{COMPACT_PLACEHOLDER_HEIGHT, PAGE_SHEET, PluginSheet, SHEETS, ns, on_main};

fn apply_chrome(controller: &PluginSheet, spec: &Value) {
    let _: () = unsafe {
        msg_send![controller, setModalInPresentation: !spec_flag(spec, "dismissable", true)]
    };

    let presentation: Retained<AnyObject> =
        unsafe { msg_send![controller, sheetPresentationController] };

    let _: () = unsafe {
        msg_send![&*presentation, setPrefersGrabberVisible: spec_flag(spec, "grabber", true)]
    };
}

fn compact_detent(controller: &PluginSheet) -> Retained<AnyObject> {
    let weak = Weak::from_retained(&controller.retain());
    let resolver = RcBlock::new(move |context: NonNull<AnyObject>| -> CGFloat {
        let height = weak
            .load()
            .map_or(0.0, |controller| controller.ivars().compact_height.get());

        let height = if height == 0.0 {
            COMPACT_PLACEHOLDER_HEIGHT
        } else {
            height
        };

        let maximum: CGFloat = unsafe { msg_send![context.as_ref(), maximumDetentValue] };
        height.min(maximum)
    });

    unsafe {
        msg_send![class!(UISheetPresentationControllerDetent), customDetentWithIdentifier: &*ns("astral.compact"), resolver: &*resolver]
    }
}

fn detent(name: objc2::runtime::Sel) -> Retained<AnyObject> {
    unsafe { msg_send![class!(UISheetPresentationControllerDetent), performSelector: name] }
}

fn open(sheet: u64, spec: &Value) {
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };

    let Some(presenter) = top_controller() else {
        app::sheet_event(sheet, String::new(), String::new(), true);
        return;
    };

    let controller = PluginSheet::create(sheet, spec.clone(), marker);
    let _: () = unsafe { msg_send![&*controller, setModalPresentationStyle: PAGE_SHEET] };

    let presentation: Retained<AnyObject> =
        unsafe { msg_send![&*controller, sheetPresentationController] };

    let detents = if truthy(&spec["compact"]) {
        vec![compact_detent(&controller)]
    } else if truthy(&spec["expanded"]) {
        vec![detent(sel!(largeDetent))]
    } else {
        vec![detent(sel!(mediumDetent)), detent(sel!(largeDetent))]
    };

    let detents = NSArray::from_retained_slice(&detents);
    let _: () = unsafe { msg_send![&*presentation, setDetents: &*detents] };
    apply_chrome(&controller, spec);
    let _: () = unsafe { msg_send![&*presentation, setPreferredCornerRadius: 16.0 as CGFloat] };
    let adaptive: Retained<AnyObject> = unsafe { msg_send![&*controller, presentationController] };
    let _: () = unsafe { msg_send![&*adaptive, setDelegate: &*controller] };
    SHEETS.with_borrow_mut(|sheets| sheets.insert(sheet, controller.clone()));
    let nothing: *const AnyObject = core::ptr::null();

    let _: () = unsafe {
        msg_send![&*presenter, presentViewController: &*controller, animated: true, completion: nothing]
    };
}

fn controller(sheet: u64) -> Option<Retained<PluginSheet>> {
    SHEETS.with_borrow(|sheets| sheets.get(&sheet).cloned())
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralOpenSheet(sheet: u64, spec: &NSDictionary) -> Bool {
    let spec = json_value(spec);
    on_main(move || open(sheet, &spec));

    Bool::YES
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralUpdateSheet(sheet: u64, spec: &NSDictionary) {
    let spec = json_value(spec);
    on_main(move || {
        let Some(controller) = controller(sheet) else {
            return;
        };

        controller.ivars().spec.replace(spec.clone());
        apply_chrome(&controller, &spec);
        let loaded: bool = unsafe { msg_send![&*controller, isViewLoaded] };

        if loaded {
            controller.render();
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn AstralCloseSheet(sheet: u64) {
    on_main(move || {
        let Some(controller) = controller(sheet) else {
            return;
        };

        let closing = controller.clone();
        let completion = RcBlock::new(move || closing.finish());

        let _: () = unsafe {
            msg_send![&*controller, dismissViewControllerAnimated: true, completion: &*completion]
        };
    });
}
