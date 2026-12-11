use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGPoint, CGRect, CGSize};
use objc2_foundation::{NSRange, NSString};
use serde_json::{Value, json};

use crate::runtime::ui::{UIFontWeightBold, UIFontWeightRegular, color, discord_font};

use super::images::{cached_image, load_image};
use super::palette::{code_background, color_value, muted_text, primary_text};
use super::spec::{has, item_list, number, run_range, text_value, truthy, utf16_length};
use super::views::{base_font, mono_font, new_view, remember_base_font, set_resistance};

use super::{
    HORIZONTAL, NSBackgroundColorAttributeName, NSFontAttributeName,
    NSForegroundColorAttributeName, NSStrikethroughStyleAttributeName,
    NSUnderlineStyleAttributeName, PRIORITY_LOW, PluginSheet, TEXT_CENTER, TEXT_NATURAL,
    TEXT_RIGHT, TRAIT_BOLD, TRAIT_ITALIC, UNDERLINE_SINGLE, ns,
};

impl PluginSheet {
    pub(super) fn label(
        &self,
        item: &Value,
        size: CGFloat,
        weight: CGFloat,
        fallback: Retained<AnyObject>,
    ) -> Retained<AnyObject> {
        let label = new_view(class!(UILabel));

        let font: Retained<AnyObject> = if truthy(&item["mono"]) {
            unsafe { msg_send![class!(UIFont), monospacedSystemFontOfSize: size, weight: weight] }
        } else {
            discord_font(size, weight)
        };

        let _: () = unsafe { msg_send![&*label, setFont: &*font] };
        remember_base_font(&label, &font);

        let _: () =
            unsafe { msg_send![&*label, setTextColor: &*color_value(&item["color"], fallback)] };

        let rich = self.rich_text(item, &label);
        let _: () = unsafe { msg_send![&*label, setAttributedText: &*rich] };

        let _: () =
            unsafe { msg_send![&*label, setNumberOfLines: number(item, "lines", 0.0) as isize] };

        let alignment = match text_value(item, "align").as_str() {
            "center" => TEXT_CENTER,
            "end" => TEXT_RIGHT,
            _ => TEXT_NATURAL,
        };

        let _: () = unsafe { msg_send![&*label, setTextAlignment: alignment] };
        set_resistance(&label, PRIORITY_LOW, HORIZONTAL);

        label
    }

    pub(super) fn message(&self, item: &Value) -> Retained<AnyObject> {
        let author = if item["author"].is_object() {
            item["author"].clone()
        } else {
            json!({})
        };

        let mut name = json!({ "type": "text", "text": text_value(&author, "name"), "bold": true });

        if has(&author, "color") {
            name["color"] = author["color"].clone();
        }

        let mut author_items = vec![name];
        let badge = text_value(&author, "guild_badge_url");
        let tag = text_value(&author, "guild_tag");

        if !badge.is_empty() && !tag.is_empty() {
            author_items.push(json!({ "type": "image", "url": badge, "size": 16, "alt": tag }));
        }

        if !tag.is_empty() {
            author_items.push(json!({ "type": "text", "text": tag, "size": 12, "color": "muted" }));
        }

        let mut body_items =
            vec![json!({ "type": "row", "spacing": 4, "align": "center", "items": author_items })];
        let content = text_value(item, "content");

        if !content.is_empty() || item["runs"].is_array() {
            let mut text = json!({ "type": "text", "text": content });

            if has(item, "runs") {
                text["runs"] = item["runs"].clone();
            }

            body_items.push(text);
        }

        body_items.extend(item_list(&item["attachments"]));
        let body = json!({ "type": "column", "spacing": 6, "items": body_items });
        let mut row_items = Vec::new();
        let avatar_url = text_value(&author, "avatar_url");

        if !avatar_url.is_empty() {
            let mut avatar =
                json!({ "type": "image", "url": avatar_url, "round": true, "size": 40 });
            let decoration = text_value(&author, "decoration_url");

            if !decoration.is_empty() {
                avatar["decoration_url"] = json!(decoration);
            }

            row_items.push(avatar);
        }

        row_items.push(body);

        self.group(
            &json!({ "type": "row", "spacing": 12, "align": "top", "items": row_items }),
            true,
        )
    }

    pub(super) fn rich_text(&self, item: &Value, label: &AnyObject) -> Retained<AnyObject> {
        let text = text_value(item, "text");
        let current: Option<Retained<AnyObject>> = unsafe { msg_send![label, textColor] };
        let foreground = color_value(&item["color"], current.unwrap_or_else(primary_text));
        let base = base_font(label);
        remember_base_font(label, &base);

        let attributes: Retained<AnyObject> =
            unsafe { msg_send![class!(NSMutableDictionary), dictionary] };

        unsafe {
            let _: () = msg_send![&*attributes, setObject: &*base, forKey: NSFontAttributeName];
            let _: () = msg_send![&*attributes, setObject: &*foreground, forKey: NSForegroundColorAttributeName];
        }

        let result: Retained<AnyObject> = unsafe {
            msg_send![msg_send![class!(NSMutableAttributedString), alloc], initWithString: &*ns(&text), attributes: &*attributes]
        };

        let total = utf16_length(&text);
        let mut runs: Vec<Value> = item["runs"].as_array().cloned().unwrap_or_default();
        runs.sort_by_key(|run| core::cmp::Reverse(run["from"].as_u64().unwrap_or_default()));

        let add = |name: &NSString, value: &AnyObject, range: NSRange| {
            let _: () =
                unsafe { msg_send![&*result, addAttribute: name, value: value, range: range] };
        };

        let point_size: CGFloat = unsafe { msg_send![&*base, pointSize] };
        let descriptor: Retained<AnyObject> = unsafe { msg_send![&*base, fontDescriptor] };
        let mut replacements = Vec::new();

        for run in &runs {
            let Some(range) = run_range(run) else {
                continue;
            };

            if range.location + range.length > total {
                continue;
            }

            let style = text_value(run, "style");
            let heading = style.starts_with("heading");
            let mut traits: u32 = unsafe { msg_send![&*descriptor, symbolicTraits] };

            if style == "bold" || heading {
                traits |= TRAIT_BOLD;
            }

            if style == "italic" {
                traits |= TRAIT_ITALIC;
            }

            if style == "bold" || style == "italic" || heading {
                let changed: Option<Retained<AnyObject>> =
                    unsafe { msg_send![&*descriptor, fontDescriptorWithSymbolicTraits: traits] };

                if let Some(changed) = changed {
                    let font: Retained<AnyObject> = unsafe {
                        msg_send![class!(UIFont), fontWithDescriptor: &*changed, size: point_size]
                    };

                    add(unsafe { NSFontAttributeName }, &font, range);
                }
            }

            match style.as_str() {
                "spoiler" => {
                    add(
                        unsafe { NSForegroundColorAttributeName },
                        &color(sel!(clearColor)),
                        range,
                    );
                    add(
                        unsafe { NSBackgroundColorAttributeName },
                        &muted_text(),
                        range,
                    );
                }
                "quote" => add(
                    unsafe { NSForegroundColorAttributeName },
                    &muted_text(),
                    range,
                ),
                "subtext" => {
                    add(
                        unsafe { NSForegroundColorAttributeName },
                        &muted_text(),
                        range,
                    );
                    add(
                        unsafe { NSFontAttributeName },
                        &discord_font(point_size * 0.85, unsafe { UIFontWeightRegular }),
                        range,
                    );
                }
                "underline" => add(
                    unsafe { NSUnderlineStyleAttributeName },
                    &objc2_foundation::NSNumber::new_isize(UNDERLINE_SINGLE),
                    range,
                ),
                "strike" => add(
                    unsafe { NSStrikethroughStyleAttributeName },
                    &objc2_foundation::NSNumber::new_isize(UNDERLINE_SINGLE),
                    range,
                ),
                "code" => {
                    add(
                        unsafe { NSFontAttributeName },
                        &mono_font(point_size),
                        range,
                    );
                    add(
                        unsafe { NSBackgroundColorAttributeName },
                        &code_background(),
                        range,
                    );
                }
                "heading1" | "heading2" | "heading3" => {
                    let factor = match style.as_str() {
                        "heading1" => 1.3,
                        "heading2" => 1.15,
                        _ => 1.05,
                    };

                    add(
                        unsafe { NSFontAttributeName },
                        &discord_font(point_size * factor, unsafe { UIFontWeightBold }),
                        range,
                    );
                }
                "image" => replacements.push(run.clone()),
                _ => {}
            }
        }

        let current_length = || -> usize { unsafe { msg_send![&*result, length] } };

        for run in replacements {
            let Some(range) = run_range(&run) else {
                continue;
            };

            if range.location + range.length > current_length() {
                continue;
            }

            let address = text_value(&run, "image");
            let image = cached_image(&address);
            let attachment = new_view(class!(NSTextAttachment));
            let _: () = unsafe { msg_send![&*attachment, setImage: image.as_deref()] };

            let _: () = unsafe {
                msg_send![&*attachment, setBounds: CGRect::new(CGPoint::new(0.0, -3.0), CGSize::new(18.0, 18.0))]
            };

            let attached: Retained<AnyObject> = unsafe {
                msg_send![class!(NSAttributedString), attributedStringWithAttachment: &*attachment]
            };

            let _: () = unsafe {
                msg_send![&*result, replaceCharactersInRange: range, withAttributedString: &*attached]
            };

            if image.is_none() {
                let weak_label = Weak::from_retained(&label.retain());
                let weak_self = Weak::from_retained(&self.retain());
                let item = item.clone();
                load_image(&address, move |_| {
                    let (Some(label), Some(this)) = (weak_label.load(), weak_self.load()) else {
                        return;
                    };

                    let rich = this.rich_text(&item, &label);
                    let _: () = unsafe { msg_send![&*label, setAttributedText: &*rich] };
                });
            }
        }

        result
    }
}
