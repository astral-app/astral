use objc2::rc::{Retained, Weak};
use objc2::runtime::AnyObject;
use objc2::{Message, class, msg_send, sel};
use objc2_core_foundation::{CGFloat, CGRect};
use objc2_foundation::{NSString, NSURL};
use objc2_ui_kit::UIEdgeInsets;
use serde_json::Value;

use crate::runtime::ui::{activate, anchor, color, equal, fixed, without_autoresizing};

use super::images::load_image;

use super::palette::{
    code_background, color_value, divider_color, muted_text, primary_text, surface_color,
};

use super::spec::{has, number, text_value, truthy};

use super::views::{
    at_least, clip, layer_of, mono_font, new_view, pin_edges, set_active, set_corner_radius,
    set_hugging, set_resistance, set_text, size_constraints,
};

use super::{
    ASPECT_FILL, ASPECT_FIT, CONTENT_CENTER, CORNER_RADIUS, FILL_MINIMUM_HEIGHT, PRIORITY_LOW,
    PRIORITY_LOWEST, SYMBOL_SEMIBOLD, SYMBOLS, VERTICAL, ns,
};

pub(super) fn code(item: &Value) -> Retained<AnyObject> {
    let text = new_view(class!(UITextView));
    set_text(&text, &text_value(item, "text"));

    unsafe {
        let _: () = msg_send![&*text, setEditable: false];
        let _: () = msg_send![&*text, setSelectable: true];
        let _: () = msg_send![&*text, setFont: &*mono_font(number(item, "size", 12.0))];
        let _: () = msg_send![&*text, setTextColor: &*primary_text()];
        let _: () = msg_send![&*text, setBackgroundColor: &*code_background()];
        let _: () = msg_send![&*text, setTextContainerInset: UIEdgeInsets { top: 10.0, left: 8.0, bottom: 10.0, right: 8.0 }];
    }

    set_corner_radius(&text, CORNER_RADIUS);
    let height = number(item, "height", 0.0);
    let dimension = anchor(&text, sel!(heightAnchor));

    if truthy(&item["fill"]) {
        set_active(
            &at_least(
                &dimension,
                if height > 0.0 {
                    height
                } else {
                    FILL_MINIMUM_HEIGHT
                },
            ),
            true,
        );
        set_hugging(&text, PRIORITY_LOWEST, VERTICAL);
        set_resistance(&text, PRIORITY_LOW, VERTICAL);
    } else if height > 0.0 {
        set_active(&fixed(&dimension, height), true);
    } else {
        let _: () = unsafe { msg_send![&*text, setScrollEnabled: false] };
    }

    text
}

fn load_into(view: &AnyObject, address: &str) {
    let weak_view = Weak::from_retained(&view.retain());
    load_image(address, move |image| {
        if let Some(view) = weak_view.load() {
            let _: () = unsafe { msg_send![&*view, setImage: image] };
        }
    });
}

pub(super) fn image(item: &Value) -> Retained<AnyObject> {
    let size = number(item, "size", 40.0);
    let width = number(item, "width", size);
    let height = number(item, "height", size);
    let decoration_address = text_value(item, "decoration_url");
    let view = new_view(class!(UIImageView));
    without_autoresizing(&view);

    let mode = if text_value(item, "fit") == "cover" {
        ASPECT_FILL
    } else {
        ASPECT_FIT
    };

    let _: () = unsafe { msg_send![&*view, setContentMode: mode] };
    clip(&view);

    let radius = if truthy(&item["round"]) {
        width.min(height) / 2.0
    } else {
        number(item, "radius", 0.0)
    };

    set_corner_radius(&view, radius);
    load_into(&view, &text_value(item, "url"));

    if decoration_address.is_empty() {
        size_constraints(&view, width, height);
        return view;
    }

    let container = new_view(class!(UIView));
    without_autoresizing(&container);
    size_constraints(&container, width, height);
    let _: () = unsafe { msg_send![&*container, addSubview: &*view] };
    activate(&[
        equal(
            &anchor(&view, sel!(centerXAnchor)),
            &anchor(&container, sel!(centerXAnchor)),
            0.0,
        ),
        equal(
            &anchor(&view, sel!(centerYAnchor)),
            &anchor(&container, sel!(centerYAnchor)),
            0.0,
        ),
        fixed(&anchor(&view, sel!(widthAnchor)), width * 0.78),
        fixed(&anchor(&view, sel!(heightAnchor)), height * 0.78),
    ]);
    let decoration = new_view(class!(UIImageView));
    without_autoresizing(&decoration);
    let _: () = unsafe { msg_send![&*decoration, setContentMode: ASPECT_FIT] };
    let _: () = unsafe { msg_send![&*container, addSubview: &*decoration] };
    pin_edges(&decoration, &container, 0.0);
    load_into(&decoration, &decoration_address);

    container
}

pub(super) fn web(item: &Value) -> Retained<AnyObject> {
    let configuration: Retained<AnyObject> =
        unsafe { msg_send![class!(WKWebViewConfiguration), new] };

    let store: Retained<AnyObject> =
        unsafe { msg_send![class!(WKWebsiteDataStore), nonPersistentDataStore] };

    let _: () = unsafe { msg_send![&*configuration, setWebsiteDataStore: &*store] };
    let _: () = unsafe { msg_send![&*configuration, setAllowsInlineMediaPlayback: true] };

    let view: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(WKWebView), alloc], initWithFrame: CGRect::ZERO, configuration: &*configuration]
    };

    let _: () = unsafe { msg_send![&*view, setOpaque: false] };
    let _: () = unsafe { msg_send![&*view, setBackgroundColor: &*color(sel!(clearColor))] };
    without_autoresizing(&view);
    set_active(
        &fixed(
            &anchor(&view, sel!(heightAnchor)),
            number(item, "height", 240.0),
        ),
        true,
    );
    set_corner_radius(&view, number(item, "radius", 8.0));
    clip(&view);
    let html = text_value(item, "html");
    let nothing: *const AnyObject = core::ptr::null();

    if !html.is_empty() {
        let _: Option<Retained<AnyObject>> =
            unsafe { msg_send![&*view, loadHTMLString: &*ns(&html), baseURL: nothing] };

        return view;
    }

    let url = NSURL::URLWithString(&ns(&text_value(item, "url")));
    let secure = url.as_deref().is_some_and(|url| {
        let scheme: Option<Retained<NSString>> = unsafe { msg_send![url, scheme] };
        scheme.is_some_and(|scheme| scheme.to_string() == "https")
    });

    if let (true, Some(url)) = (secure, url) {
        let request: Retained<AnyObject> =
            unsafe { msg_send![class!(NSURLRequest), requestWithURL: &*url] };

        let _: Option<Retained<AnyObject>> = unsafe { msg_send![&*view, loadRequest: &*request] };
    }

    view
}

pub(super) fn icon(item: &Value) -> Retained<AnyObject> {
    let size = number(item, "size", 16.0);
    let name = text_value(item, "name");
    let symbol = SYMBOLS
        .iter()
        .find(|(key, _)| *key == name)
        .map_or("questionmark", |(_, symbol)| symbol);

    let configuration: Retained<AnyObject> = unsafe {
        msg_send![class!(UIImageSymbolConfiguration), configurationWithPointSize: size, weight: SYMBOL_SEMIBOLD]
    };

    let image: Option<Retained<AnyObject>> = unsafe {
        msg_send![class!(UIImage), systemImageNamed: &*ns(symbol), withConfiguration: &*configuration]
    };

    let view: Retained<AnyObject> = unsafe {
        msg_send![msg_send![class!(UIImageView), alloc], initWithImage: image.as_deref()]
    };

    let _: () =
        unsafe { msg_send![&*view, setTintColor: &*color_value(&item["color"], muted_text())] };

    let _: () = unsafe { msg_send![&*view, setContentMode: CONTENT_CENTER] };
    set_active(&fixed(&anchor(&view, sel!(widthAnchor)), size + 4.0), true);
    set_active(&fixed(&anchor(&view, sel!(heightAnchor)), size + 4.0), true);

    view
}

pub(super) fn divider() -> Retained<AnyObject> {
    let line = new_view(class!(UIView));
    let _: () = unsafe { msg_send![&*line, setBackgroundColor: &*divider_color()] };
    let screen: Retained<AnyObject> = unsafe { msg_send![class!(UIScreen), mainScreen] };
    let scale: CGFloat = unsafe { msg_send![&*screen, scale] };
    set_active(
        &fixed(&anchor(&line, sel!(heightAnchor)), 1.0 / scale),
        true,
    );

    line
}

pub(super) fn spacer(size: CGFloat) -> Retained<AnyObject> {
    let space = new_view(class!(UIView));
    set_active(&fixed(&anchor(&space, sel!(heightAnchor)), size), true);

    space
}

pub(super) fn card(content: &AnyObject, item: &Value) -> Retained<AnyObject> {
    let card = new_view(class!(UIView));

    let background = if has(item, "background") {
        color_value(&item["background"], surface_color())
    } else {
        color(sel!(clearColor))
    };

    let _: () = unsafe { msg_send![&*card, setBackgroundColor: &*background] };
    set_corner_radius(&card, number(item, "radius", CORNER_RADIUS));

    if has(item, "border") {
        let layer = layer_of(&card);
        let border = color_value(&item["border"], muted_text());

        let _: () = unsafe {
            msg_send![&*layer, setBorderColor: crate::runtime::core_graphics::color_of(&border)]
        };

        let _: () =
            unsafe { msg_send![&*layer, setBorderWidth: number(item, "border_width", 1.0)] };
    }

    without_autoresizing(content);
    let _: () = unsafe { msg_send![&*card, addSubview: content] };
    pin_edges(content, &card, number(item, "padding", 12.0));

    card
}
