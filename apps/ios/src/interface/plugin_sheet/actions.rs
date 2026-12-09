use core::cell::RefCell;
use std::collections::HashMap;

use astral_core::app;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{DefinedClass, Message, class, msg_send, sel};
use serde_json::Value;

use super::spec::text_value;
use super::views::{set_text, text_of};
use super::{LONG_PRESS_DURATION, PluginSheet, SHEETS, pointer};

impl PluginSheet {
    pub(super) fn send(&self, action: &str, value: &str) {
        if !action.is_empty() {
            app::sheet_event(
                self.ivars().sheet,
                action.to_owned(),
                value.to_owned(),
                false,
            );
        }
    }

    pub(super) fn send_for(
        &self,
        actions: &RefCell<HashMap<usize, String>>,
        recognizer: &AnyObject,
    ) {
        let view: Option<Retained<AnyObject>> = unsafe { msg_send![recognizer, view] };
        let action = view
            .and_then(|view| actions.borrow().get(&pointer(&view)).cloned())
            .unwrap_or_default();
        self.send(&action, "");
    }

    pub(super) fn submit(&self, button: &AnyObject) {
        let key = pointer(button);

        let Some(input) = self.ivars().inputs.borrow().get(&key).cloned() else {
            return;
        };

        let text = text_of(&input).trim().to_owned();

        if text.is_empty() {
            return;
        }

        let action = self
            .ivars()
            .actions
            .borrow()
            .get(&key)
            .cloned()
            .unwrap_or_default();
        self.send(&action, &text);
        set_text(&input, "");
        let _: bool = unsafe { msg_send![&*input, resignFirstResponder] };
    }

    pub(super) fn finish(&self) {
        let state = self.ivars();

        if state.finished.replace(true) {
            return;
        }

        let _kept = self.retain();
        SHEETS.with_borrow_mut(|sheets| sheets.remove(&state.sheet));
        app::sheet_event(state.sheet, String::new(), String::new(), true);
    }

    fn recognizer(&self, name: &AnyClass, action: objc2::runtime::Sel) -> Retained<AnyObject> {
        unsafe { msg_send![msg_send![name, alloc], initWithTarget: self, action: action] }
    }

    pub(super) fn attach_action(&self, item: &Value, view: &AnyObject) {
        let long_action = text_value(item, "long_action");

        if !long_action.is_empty() {
            self.ivars()
                .long_actions
                .borrow_mut()
                .insert(pointer(view), long_action);
            let _: () = unsafe { msg_send![view, setUserInteractionEnabled: true] };
            let hold = self.recognizer(class!(UILongPressGestureRecognizer), sel!(held:));
            let _: () = unsafe { msg_send![&*hold, setMinimumPressDuration: LONG_PRESS_DURATION] };
            let _: () = unsafe { msg_send![view, addGestureRecognizer: &*hold] };
        }

        let action = text_value(item, "action");

        if action.is_empty() {
            return;
        }

        self.ivars()
            .actions
            .borrow_mut()
            .insert(pointer(view), action);
        let _: () = unsafe { msg_send![view, setUserInteractionEnabled: true] };
        let tap = self.recognizer(class!(UITapGestureRecognizer), sel!(tapped:));
        let _: () = unsafe { msg_send![view, addGestureRecognizer: &*tap] };
    }
}
