use core::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, class, msg_send, sel};
use objc2_core_foundation::CGFloat;
use objc2_foundation::NSDictionary;
use serde_json::{Value, json};

use crate::runtime::ui::{
    UIFontWeightBold, UIFontWeightRegular, UIFontWeightSemibold, anchor, color, discord_font,
    fixed, without_autoresizing,
};

use super::blocks::{card, code, divider, icon, image, spacer, web};
use super::palette::{hex, muted_text, primary_text, themed};
use super::spec::{has, item_list, number, text_value, truthy};
use super::video::VideoView;

use super::views::{
    add_arranged, clip, new_view, set_active, set_corner_radius, set_hugging, set_resistance,
    size_constraints,
};

use super::{
    ALIGN_CENTER, ALIGN_FILL, ALIGN_TOP, CORNER_FIXED, CORNER_RADIUS, FILL_EQUALLY, HORIZONTAL,
    NSFontAttributeName, PRIORITY_LOW, PRIORITY_LOWEST, PRIORITY_REQUIRED, PluginSheet,
    TOUCH_UP_INSIDE, VERTICAL, ns, pointer,
};

impl PluginSheet {
    pub(super) fn view_for_item(&self, item: &Value) -> Option<Retained<AnyObject>> {
        let kind = text_value(item, "type");
        let view = match kind.as_str() {
            "heading" => {
                let label = self.label(
                    item,
                    number(item, "size", 13.0),
                    unsafe { UIFontWeightBold },
                    muted_text(),
                );
                self.ivars().item_labels.borrow_mut().push(label.clone());
                Some(label)
            }
            "text" => {
                let weight = if truthy(&item["bold"]) {
                    unsafe { UIFontWeightSemibold }
                } else {
                    unsafe { UIFontWeightRegular }
                };

                let label = self.label(item, number(item, "size", 15.0), weight, primary_text());
                self.ivars().item_labels.borrow_mut().push(label.clone());
                Some(label)
            }
            "message" => Some(self.message(item)),
            "attachment" => Some(self.attachment(item)),
            "code" => Some(code(item)),
            "image" => Some(image(item)),
            "video" => Some(self.video(item)),
            "icon" => Some(icon(item)),
            "row" | "column" => Some(self.group(item, kind == "row")),
            "buttons" => Some(self.buttons(item)),
            "input" => Some(self.input(item)),
            "divider" => Some(divider()),
            "spacer" => Some(spacer(number(item, "size", 8.0))),
            "web" => Some(web(item)),
            _ => None,
        }?;

        let view = if has(item, "background") || has(item, "border") {
            card(&view, item)
        } else {
            view
        };

        without_autoresizing(&view);

        if kind != "buttons" && kind != "input" {
            self.attach_action(item, &view);
        }

        if has(item, "opacity") {
            let _: () = unsafe { msg_send![&*view, setAlpha: number(item, "opacity", 1.0)] };
        }

        Some(view)
    }

    fn attachment(&self, item: &Value) -> Retained<AnyObject> {
        let mut filename = text_value(item, "filename");

        if filename.is_empty() {
            filename = text_value(item, "url");
        }

        let symbol = icon(&json!({ "name": "file", "size": 18, "color": "muted" }));
        let label = self.label(
            &json!({ "text": filename, "size": 14, "bold": true }),
            14.0,
            unsafe { UIFontWeightSemibold },
            primary_text(),
        );
        let row = new_view(class!(UIStackView));
        let _: () = unsafe { msg_send![&*row, setAxis: HORIZONTAL] };
        let _: () = unsafe { msg_send![&*row, setAlignment: ALIGN_CENTER] };
        let _: () = unsafe { msg_send![&*row, setSpacing: 10.0 as CGFloat] };
        add_arranged(&row, &symbol);
        add_arranged(&row, &label);
        set_resistance(&label, PRIORITY_LOW, HORIZONTAL);

        card(&row, &json!({ "padding": 10, "radius": 8 }))
    }

    fn video(&self, item: &Value) -> Retained<AnyObject> {
        let view = VideoView::create(&text_value(item, "url"), self.marker());
        let view: Retained<AnyObject> = unsafe { Retained::cast_unchecked(view) };
        without_autoresizing(&view);
        size_constraints(
            &view,
            number(item, "width", 240.0),
            number(item, "height", 160.0),
        );
        set_corner_radius(&view, number(item, "radius", 8.0));
        clip(&view);

        view
    }

    pub(super) fn group(&self, item: &Value, horizontal: bool) -> Retained<AnyObject> {
        let stack = new_view(class!(UIStackView));

        let _: () =
            unsafe { msg_send![&*stack, setAxis: if horizontal { HORIZONTAL } else { VERTICAL }] };

        let _: () = unsafe {
            msg_send![&*stack, setSpacing: number(item, "spacing", if horizontal { 10.0 } else { 4.0 })]
        };

        let alignment = match (horizontal, text_value(item, "align").as_str()) {
            (true, "top") => ALIGN_TOP,
            (true, _) => ALIGN_CENTER,
            (false, _) => ALIGN_FILL,
        };

        let _: () = unsafe { msg_send![&*stack, setAlignment: alignment] };
        let mut stretches = false;

        for child in item_list(&item["items"]) {
            let Some(view) = self.view_for_item(&child) else {
                continue;
            };

            let grows = text_value(&child, "type") == "column" || truthy(&child["grow"]);
            stretches |= grows;

            if horizontal && !grows {
                set_hugging(&view, PRIORITY_REQUIRED, HORIZONTAL);
            }

            add_arranged(&stack, &view);
        }

        if horizontal && !stretches {
            let spacer = new_view(class!(UIView));
            set_hugging(&spacer, PRIORITY_LOWEST, HORIZONTAL);
            set_resistance(&spacer, PRIORITY_LOWEST, HORIZONTAL);
            add_arranged(&stack, &spacer);
        }

        stack
    }

    pub(super) fn button(&self, item: &Value) -> Retained<AnyObject> {
        let style = text_value(item, "style");

        let configuration: Retained<AnyObject> =
            unsafe { msg_send![class!(UIButtonConfiguration), filledButtonConfiguration] };

        let background = match style.as_str() {
            "danger" => hex(0xDA_373C),
            "primary" => hex(0x58_65F2),
            _ => themed(0x4E_5058, 0x6D_6F78),
        };

        unsafe {
            let _: () = msg_send![&*configuration, setTitle: &*ns(&text_value(item, "label"))];
            let _: () = msg_send![&*configuration, setCornerStyle: CORNER_FIXED];
            let background_configuration: Retained<AnyObject> =
                msg_send![&*configuration, background];
            let _: () = msg_send![&*background_configuration, setCornerRadius: CORNER_RADIUS];
            let _: () = msg_send![&*configuration, setBackground: &*background_configuration];
            let _: () =
                msg_send![&*configuration, setBaseForegroundColor: &*color(sel!(whiteColor))];
            let _: () = msg_send![&*configuration, setBaseBackgroundColor: &*background];
        }

        let transformer = RcBlock::new(|attributes: NonNull<NSDictionary>| -> *mut NSDictionary {
            let updated: Retained<NSDictionary> =
                unsafe { msg_send![attributes.as_ref(), mutableCopy] };

            let font = discord_font(15.0, unsafe { UIFontWeightSemibold });

            let _: () =
                unsafe { msg_send![&*updated, setObject: &*font, forKey: NSFontAttributeName] };

            Retained::autorelease_return(updated)
        });

        let _: () =
            unsafe { msg_send![&*configuration, setTitleTextAttributesTransformer: &*transformer] };

        let nothing: *const AnyObject = core::ptr::null();

        let button: Retained<AnyObject> = unsafe {
            msg_send![class!(UIButton), buttonWithConfiguration: &*configuration, primaryAction: nothing]
        };

        let _: () = unsafe { msg_send![&*button, setEnabled: !truthy(&item["disabled"])] };
        set_active(
            &fixed(
                &anchor(&button, sel!(heightAnchor)),
                number(item, "height", 40.0),
            ),
            true,
        );
        self.ivars()
            .actions
            .borrow_mut()
            .insert(pointer(&button), text_value(item, "action"));

        let _: () = unsafe {
            msg_send![&*button, addTarget: self, action: sel!(pressed:), forControlEvents: TOUCH_UP_INSIDE]
        };

        button
    }

    fn buttons(&self, item: &Value) -> Retained<AnyObject> {
        let stack = new_view(class!(UIStackView));

        let axis = if text_value(item, "direction") == "column" {
            VERTICAL
        } else {
            HORIZONTAL
        };

        let _: () = unsafe { msg_send![&*stack, setAxis: axis] };
        let _: () = unsafe { msg_send![&*stack, setSpacing: 8.0 as CGFloat] };
        let _: () = unsafe { msg_send![&*stack, setDistribution: FILL_EQUALLY] };

        for child in item_list(&item["buttons"]) {
            add_arranged(&stack, &self.button(&child));
        }

        stack
    }
}
