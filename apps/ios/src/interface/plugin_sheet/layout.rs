use std::collections::HashMap;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGRect, CGSize};
use objc2_foundation::NSRange;
use objc2_ui_kit::UIEdgeInsets;
use serde_json::{Value, json};

use crate::runtime::ui::{
    UIFontWeightBold, UIFontWeightMedium, activate, anchor, discord_font, equal,
    without_autoresizing,
};

use super::palette::{color_value, muted_text, primary_text, sheet_background};
use super::spec::{item_list, shape_of, text_value, truthy, utf16_length};

use super::views::{
    add_arranged, arranged_count, clear_arranged, new_view, set_active, set_constant, set_text,
    text_of, vertical_stack,
};

use super::{DISMISS_INTERACTIVE, INSET, PluginSheet, TEXT_CENTER, Views, remove_observers};

impl PluginSheet {
    pub(super) fn build(&self) {
        let root = self.view_of();
        let _: () = unsafe { msg_send![&*root, setBackgroundColor: &*sheet_background()] };
        let title = new_view(class!(UILabel));
        let _: () = unsafe { msg_send![&*title, setFont: &*discord_font(18.0, UIFontWeightBold)] };
        let _: () = unsafe { msg_send![&*title, setTextColor: &*primary_text()] };
        let _: () = unsafe { msg_send![&*title, setTextAlignment: TEXT_CENTER] };
        let _: () = unsafe { msg_send![&*title, setNumberOfLines: 2isize] };
        without_autoresizing(&title);
        let subtitle = new_view(class!(UILabel));

        let _: () =
            unsafe { msg_send![&*subtitle, setFont: &*discord_font(13.0, UIFontWeightMedium)] };

        let _: () = unsafe { msg_send![&*subtitle, setTextColor: &*muted_text()] };
        let _: () = unsafe { msg_send![&*subtitle, setTextAlignment: TEXT_CENTER] };
        without_autoresizing(&subtitle);
        let scroll = new_view(class!(UIScrollView));
        without_autoresizing(&scroll);
        let _: () = unsafe { msg_send![&*scroll, setAlwaysBounceVertical: true] };
        let _: () = unsafe { msg_send![&*scroll, setKeyboardDismissMode: DISMISS_INTERACTIVE] };
        let stack = vertical_stack(12.0);
        let _: () = unsafe { msg_send![&*scroll, addSubview: &*stack] };
        let header_stack = vertical_stack(12.0);
        let footer_stack = vertical_stack(12.0);

        for view in [&title, &subtitle, &header_stack, &footer_stack, &scroll] {
            let _: () = unsafe { msg_send![&*root, addSubview: &**view] };
        }

        let safe: Retained<AnyObject> = unsafe { msg_send![&*root, safeAreaLayoutGuide] };
        let keyboard: Retained<AnyObject> = unsafe { msg_send![&*root, keyboardLayoutGuide] };
        let content: Retained<AnyObject> = unsafe { msg_send![&*scroll, contentLayoutGuide] };
        let frame: Retained<AnyObject> = unsafe { msg_send![&*scroll, frameLayoutGuide] };

        let leading = |view: &AnyObject, inset: CGFloat| {
            equal(
                &anchor(view, sel!(leadingAnchor)),
                &anchor(&safe, sel!(leadingAnchor)),
                inset,
            )
        };

        let trailing = |view: &AnyObject, inset: CGFloat| {
            equal(
                &anchor(view, sel!(trailingAnchor)),
                &anchor(&safe, sel!(trailingAnchor)),
                -inset,
            )
        };

        activate(&[
            equal(
                &anchor(&title, sel!(topAnchor)),
                &anchor(&safe, sel!(topAnchor)),
                22.0,
            ),
            leading(&title, INSET),
            trailing(&title, INSET),
            equal(
                &anchor(&subtitle, sel!(topAnchor)),
                &anchor(&title, sel!(bottomAnchor)),
                2.0,
            ),
            leading(&subtitle, INSET),
            trailing(&subtitle, INSET),
            equal(
                &anchor(&header_stack, sel!(topAnchor)),
                &anchor(&subtitle, sel!(bottomAnchor)),
                14.0,
            ),
            leading(&header_stack, INSET),
            trailing(&header_stack, INSET),
            leading(&scroll, 0.0),
            trailing(&scroll, 0.0),
            leading(&footer_stack, INSET),
            trailing(&footer_stack, INSET),
            equal(
                &anchor(&footer_stack, sel!(bottomAnchor)),
                &anchor(&keyboard, sel!(topAnchor)),
                -INSET,
            ),
            equal(
                &anchor(&stack, sel!(topAnchor)),
                &anchor(&content, sel!(topAnchor)),
                0.0,
            ),
            equal(
                &anchor(&stack, sel!(bottomAnchor)),
                &anchor(&content, sel!(bottomAnchor)),
                -INSET,
            ),
            equal(
                &anchor(&stack, sel!(leadingAnchor)),
                &anchor(&frame, sel!(leadingAnchor)),
                INSET,
            ),
            equal(
                &anchor(&stack, sel!(trailingAnchor)),
                &anchor(&frame, sel!(trailingAnchor)),
                -INSET,
            ),
        ]);
        let header_gap = equal(
            &anchor(&scroll, sel!(topAnchor)),
            &anchor(&header_stack, sel!(bottomAnchor)),
            0.0,
        );
        set_active(&header_gap, true);
        let footer_gap = equal(
            &anchor(&scroll, sel!(bottomAnchor)),
            &anchor(&footer_stack, sel!(topAnchor)),
            0.0,
        );
        set_active(&footer_gap, true);

        let fill_height: Retained<AnyObject> = unsafe {
            msg_send![&*anchor(&stack, sel!(heightAnchor)), constraintGreaterThanOrEqualToAnchor: &*anchor(&frame, sel!(heightAnchor)), constant: -INSET]
        };

        self.ivars().views.replace(Some(Views {
            title,
            subtitle,
            stack,
            header_stack,
            header_gap,
            footer_stack,
            footer_gap,
            fill_height,
            scroll,
        }));
    }

    pub(super) fn fit_compact(&self) {
        if self.ivars().resizing.get() || !truthy(&self.ivars().spec.borrow()["compact"]) {
            return;
        }

        let Some(scroll) = self
            .ivars()
            .views
            .borrow()
            .as_ref()
            .map(|views| views.scroll.clone())
        else {
            return;
        };

        let root = self.view_of();
        let bounds: CGRect = unsafe { msg_send![&*root, bounds] };
        let scroll_frame: CGRect = unsafe { msg_send![&*scroll, frame] };
        let insets: UIEdgeInsets = unsafe { msg_send![&*root, safeAreaInsets] };
        let content: CGSize = unsafe { msg_send![&*scroll, contentSize] };
        let chrome = bounds.size.height - scroll_frame.size.height - insets.bottom;
        let fitting = (chrome + content.height).ceil();

        if (fitting - self.ivars().compact_height.get()).abs() < 1.0 {
            return;
        }

        self.ivars().compact_height.set(fitting);

        let presentation: Retained<AnyObject> =
            unsafe { msg_send![self, sheetPresentationController] };

        let target = presentation.clone();
        let changes = RcBlock::new(move || {
            let _: () = unsafe { msg_send![&*target, invalidateDetents] };
        });
        self.ivars().resizing.set(true);
        let _: () = unsafe { msg_send![&*presentation, animateChanges: &*changes] };
        self.ivars().resizing.set(false);
    }

    fn collect_labels(items: &Value, labels: &mut Vec<Value>) {
        for item in item_list(items) {
            let kind = text_value(&item, "type");

            if kind == "text" || kind == "heading" {
                labels.push(item.clone());
            }

            Self::collect_labels(&item["items"], labels);
        }
    }

    fn update_in_place(&self) -> bool {
        let spec = self.spec();
        let shape = json!([
            shape_of(&spec["header"]),
            shape_of(&spec["items"]),
            shape_of(&spec["footer"])
        ]);

        if self.ivars().rendered_shape.borrow().as_ref() != Some(&shape) {
            self.ivars().rendered_shape.replace(Some(shape));
            return false;
        }

        let mut labels = Vec::new();

        for section in ["header", "items", "footer"] {
            Self::collect_labels(&spec[section], &mut labels);
        }

        let existing = self.ivars().item_labels.borrow().clone();

        if labels.len() != existing.len() {
            return false;
        }

        self.set_titles(&spec);

        for (item, label) in labels.iter().zip(existing) {
            let heading = text_value(item, "type") == "heading";

            let fallback = if heading {
                muted_text()
            } else {
                primary_text()
            };

            let _: () = unsafe {
                msg_send![&*label, setTextColor: &*color_value(&item["color"], fallback)]
            };

            let rich = self.rich_text(item, &label);
            let _: () = unsafe { msg_send![&*label, setAttributedText: &*rich] };
        }

        true
    }

    fn set_titles(&self, spec: &Value) {
        let views = self.ivars().views.borrow();

        let Some(views) = views.as_ref() else {
            return;
        };

        set_text(&views.title, &text_value(spec, "title"));
        set_text(&views.subtitle, &text_value(spec, "subtitle"));
    }

    fn fill(&self, stack: &AnyObject, items: &Value) -> bool {
        let mut fills = false;

        for item in item_list(items) {
            if let Some(view) = self.view_for_item(&item) {
                add_arranged(stack, &view);
            }

            fills = fills || truthy(&item["fill"]);
        }

        fills
    }

    pub(super) fn render(&self) {
        if self.update_in_place() {
            return;
        }

        let state = self.ivars();
        state.item_labels.borrow_mut().clear();
        state.actions.borrow_mut().clear();
        state.inputs.borrow_mut().clear();
        state.long_actions.borrow_mut().clear();
        remove_observers(state.observers.take());
        let mut kept = HashMap::new();
        let mut focused: Option<(String, NSRange)> = None;

        for (key, existing) in state.keyed_inputs.take() {
            kept.insert(key.clone(), text_of(&existing));
            let responder: bool = unsafe { msg_send![&*existing, isFirstResponder] };

            if responder {
                let selection: NSRange = unsafe { msg_send![&*existing, selectedRange] };
                focused = Some((key, selection));
            }
        }

        state.kept_texts.replace(Some(kept));
        let spec = self.spec();
        self.set_titles(&spec);

        let Some((header_stack, header_gap, footer_stack, footer_gap, stack, fill_height)) =
            state.views.borrow().as_ref().map(|views| {
                (
                    views.header_stack.clone(),
                    views.header_gap.clone(),
                    views.footer_stack.clone(),
                    views.footer_gap.clone(),
                    views.stack.clone(),
                    views.fill_height.clone(),
                )
            })
        else {
            return;
        };

        clear_arranged(&header_stack);
        self.fill(&header_stack, &spec["header"]);
        set_constant(
            &header_gap,
            if arranged_count(&header_stack) > 0 {
                14.0
            } else {
                0.0
            },
        );
        clear_arranged(&footer_stack);
        self.fill(&footer_stack, &spec["footer"]);
        set_constant(
            &footer_gap,
            if arranged_count(&footer_stack) > 0 {
                -12.0
            } else {
                INSET
            },
        );
        clear_arranged(&stack);
        let fills = self.fill(&stack, &spec["items"]);
        set_active(&fill_height, fills);
        state.kept_texts.replace(None);

        let Some((key, selection)) = focused else {
            return;
        };

        let Some(refocus) = state.keyed_inputs.borrow().get(&key).cloned() else {
            return;
        };

        let _: bool = unsafe { msg_send![&*refocus, becomeFirstResponder] };
        let length = utf16_length(&text_of(&refocus));

        let _: () = unsafe {
            msg_send![&*refocus, setSelectedRange: NSRange::new(selection.location.min(length), 0)]
        };
    }
}
