use std::ffi::c_void;

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::string::{CFString, CFStringRef};

type Element = CFTypeRef;

const SUCCESS: i32 = 0;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateApplication(pid: i32) -> Element;
    fn AXUIElementCopyAttributeValue(
        element: Element,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> i32;
    fn AXUIElementPerformAction(element: Element, action: CFStringRef) -> i32;
}

fn attribute(element: &CFType, name: &str) -> Option<CFType> {
    let mut value: CFTypeRef = std::ptr::null();
    let key = CFString::new(name);
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            element.as_CFTypeRef(),
            key.as_concrete_TypeRef(),
            &mut value,
        )
    };

    (status == SUCCESS && !value.is_null())
        .then(|| unsafe { CFType::wrap_under_create_rule(value) })
}

fn children(element: &CFType) -> Vec<CFType> {
    attribute(element, "AXChildren")
        .and_then(|value| value.downcast::<CFArray<*const c_void>>())
        .map(|array| {
            array
                .iter()
                .map(|item| unsafe { CFType::wrap_under_get_rule(*item) })
                .collect()
        })
        .unwrap_or_default()
}

fn title(element: &CFType) -> Option<String> {
    attribute(element, "AXTitle")
        .and_then(|value| value.downcast::<CFString>())
        .map(|text| text.to_string())
}

fn titled(elements: Vec<CFType>, wanted: &str) -> Option<CFType> {
    elements
        .into_iter()
        .find(|element| title(element).as_deref() == Some(wanted))
}

pub fn menu_item(pid: i32, menu: &str, item: &str) -> Option<CFType> {
    let application = unsafe { CFType::wrap_under_create_rule(AXUIElementCreateApplication(pid)) };
    let bar = attribute(&application, "AXMenuBar")?;
    let opened = titled(children(&bar), menu)?;
    let list = children(&opened).into_iter().next()?;
    titled(children(&list), item)
}

pub fn is_checked(item: &CFType) -> bool {
    attribute(item, "AXMenuItemMarkChar").is_some()
}

pub fn press(item: &CFType) -> bool {
    let action = CFString::new("AXPress");
    unsafe {
        AXUIElementPerformAction(item.as_CFTypeRef(), action.as_concrete_TypeRef()) == SUCCESS
    }
}
