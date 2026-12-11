use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, Message, class, msg_send, sel};
use objc2_core_foundation::CGFloat;
use objc2_ui_kit::UIEdgeInsets;
use serde_json::{Value, json};

use crate::runtime::ui::{activate, anchor, color, equal, fixed, without_autoresizing};

use super::palette::{hex, surface_color};
use super::spec::{number, text_value};

use super::views::{
    at_least, input_text_view, new_view, observe_text, placeholder_for, set_active,
    set_corner_radius, text_of,
};

use super::{CORNER_CAPSULE, CORNER_RADIUS, PluginSheet, TOUCH_UP_INSIDE, VERTICAL, ns, pointer};

impl PluginSheet {
    fn initial_text(&self, item: &Value) -> String {
        let key = text_value(item, "key");
        let kept = (!key.is_empty())
            .then(|| {
                self.ivars()
                    .kept_texts
                    .borrow()
                    .as_ref()
                    .and_then(|kept| kept.get(&key).cloned())
            })
            .flatten();

        kept.unwrap_or_else(|| text_value(item, "value"))
    }

    fn track(&self, text: &AnyObject, item: &Value) {
        let key = text_value(item, "key");

        if !key.is_empty() {
            self.ivars()
                .keyed_inputs
                .borrow_mut()
                .insert(key, text.retain());
        }
    }

    fn watch(&self, text: &AnyObject, placeholder: &AnyObject, item: &Value) {
        let weak_self = Weak::from_retained(&self.retain());
        let weak_placeholder = Weak::from_retained(&placeholder.retain());
        let change_action = text_value(item, "change_action");
        let observer = observe_text(text, move |text| {
            let value = text_of(text);

            if let Some(placeholder) = weak_placeholder.load() {
                let _: () = unsafe { msg_send![&*placeholder, setHidden: !value.is_empty()] };
            }

            if let Some(this) = weak_self.load() {
                this.send(&change_action, &value);
            }
        });
        self.ivars().observers.borrow_mut().push(observer);
    }

    fn register_submit(&self, button: &AnyObject, text: &AnyObject, item: &Value) {
        let key = pointer(button);
        self.ivars()
            .actions
            .borrow_mut()
            .insert(key, text_value(item, "action"));
        self.ivars().inputs.borrow_mut().insert(key, text.retain());

        let _: () = unsafe {
            msg_send![button, addTarget: self, action: sel!(submitted:), forControlEvents: TOUCH_UP_INSIDE]
        };
    }

    fn labelled_input(&self, item: &Value) -> Retained<AnyObject> {
        let text = input_text_view(&self.initial_text(item));
        let _: () = unsafe { msg_send![&*text, setBackgroundColor: &*surface_color()] };
        set_corner_radius(&text, CORNER_RADIUS);

        let _: () = unsafe {
            msg_send![&*text, setTextContainerInset: UIEdgeInsets { top: 12.0, left: 8.0, bottom: 12.0, right: 8.0 }]
        };

        let _: () = unsafe { msg_send![&*text, setDelegate: self] };
        self.track(&text, item);
        set_active(
            &at_least(
                &anchor(&text, sel!(heightAnchor)),
                number(item, "height", 96.0),
            ),
            true,
        );
        let placeholder = placeholder_for(&text, item);
        let _: () = unsafe { msg_send![&*text, addSubview: &*placeholder] };
        activate(&[
            equal(
                &anchor(&placeholder, sel!(leadingAnchor)),
                &anchor(&text, sel!(leadingAnchor)),
                13.0,
            ),
            equal(
                &anchor(&placeholder, sel!(topAnchor)),
                &anchor(&text, sel!(topAnchor)),
                12.0,
            ),
        ]);
        self.watch(&text, &placeholder, item);
        let submit = self.button(
            &json!({ "label": text_value(item, "submit_label"), "style": "primary", "action": "" }),
        );

        let _: () = unsafe {
            msg_send![&*submit, removeTarget: self, action: sel!(pressed:), forControlEvents: TOUCH_UP_INSIDE]
        };

        self.register_submit(&submit, &text, item);
        let stack = crate::runtime::ui::stack(&[text, submit]);
        let _: () = unsafe { msg_send![&*stack, setAxis: VERTICAL] };
        let _: () = unsafe { msg_send![&*stack, setSpacing: 8.0 as CGFloat] };

        stack
    }

    pub(super) fn input(&self, item: &Value) -> Retained<AnyObject> {
        if !text_value(item, "submit_label").is_empty() {
            return self.labelled_input(item);
        }

        let container = new_view(class!(UIView));
        let _: () = unsafe { msg_send![&*container, setBackgroundColor: &*surface_color()] };
        set_corner_radius(&container, 20.0);
        let text = input_text_view(&self.initial_text(item));
        let _: () = unsafe { msg_send![&*text, setBackgroundColor: &*color(sel!(clearColor))] };
        let _: () = unsafe { msg_send![&*text, setDelegate: self] };
        self.track(&text, item);
        without_autoresizing(&text);
        let placeholder = placeholder_for(&text, item);
        self.watch(&text, &placeholder, item);

        let configuration: Retained<AnyObject> =
            unsafe { msg_send![class!(UIButtonConfiguration), filledButtonConfiguration] };

        let plane: Option<Retained<AnyObject>> =
            unsafe { msg_send![class!(UIImage), systemImageNamed: &*ns("paperplane.fill")] };

        unsafe {
            let _: () = msg_send![&*configuration, setImage: plane.as_deref()];
            let _: () = msg_send![&*configuration, setCornerStyle: CORNER_CAPSULE];
            let _: () = msg_send![&*configuration, setBaseBackgroundColor: &*hex(0x58_65F2)];
            let _: () =
                msg_send![&*configuration, setBaseForegroundColor: &*color(sel!(whiteColor))];
        }

        let nothing: *const AnyObject = core::ptr::null();

        let send: Retained<AnyObject> = unsafe {
            msg_send![class!(UIButton), buttonWithConfiguration: &*configuration, primaryAction: nothing]
        };

        without_autoresizing(&send);
        self.register_submit(&send, &text, item);

        for view in [&text, &placeholder, &send] {
            let _: () = unsafe { msg_send![&*container, addSubview: &**view] };
        }

        let has_action = !text_value(item, "action").is_empty();
        activate(&[
            equal(
                &anchor(&text, sel!(topAnchor)),
                &anchor(&container, sel!(topAnchor)),
                4.0,
            ),
            equal(
                &anchor(&text, sel!(bottomAnchor)),
                &anchor(&container, sel!(bottomAnchor)),
                -4.0,
            ),
            equal(
                &anchor(&text, sel!(leadingAnchor)),
                &anchor(&container, sel!(leadingAnchor)),
                10.0,
            ),
            equal(
                &anchor(&text, sel!(trailingAnchor)),
                &anchor(&send, sel!(leadingAnchor)),
                -6.0,
            ),
            at_least(&anchor(&text, sel!(heightAnchor)), 36.0),
            equal(
                &anchor(&placeholder, sel!(leadingAnchor)),
                &anchor(&text, sel!(leadingAnchor)),
                5.0,
            ),
            equal(
                &anchor(&placeholder, sel!(centerYAnchor)),
                &anchor(&text, sel!(centerYAnchor)),
                0.0,
            ),
            equal(
                &anchor(&send, sel!(trailingAnchor)),
                &anchor(&container, sel!(trailingAnchor)),
                -6.0,
            ),
            equal(
                &anchor(&send, sel!(bottomAnchor)),
                &anchor(&container, sel!(bottomAnchor)),
                -6.0,
            ),
            fixed(
                &anchor(&send, sel!(widthAnchor)),
                if has_action { 32.0 } else { 0.0 },
            ),
            fixed(&anchor(&send, sel!(heightAnchor)), 32.0),
        ]);
        let _: () = unsafe { msg_send![&*send, setHidden: !has_action] };

        container
    }
}
