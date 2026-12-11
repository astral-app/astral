use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Document, HtmlInputElement};

use crate::browser;

const CHECKBOX: &str = "checkbox";

fn document() -> Option<Document> {
    web_sys::window()?.document()
}

fn input(document: &Document, id: &str) -> Option<HtmlInputElement> {
    document.get_element_by_id(id)?.dyn_into().ok()
}

fn checked(document: &Document, id: &str, fallback: bool) -> bool {
    input(document, id)
        .filter(|input| input.type_() == CHECKBOX)
        .map_or(fallback, |input| input.checked())
}

fn show(document: &Document, settings: &Value) {
    let Some(settings) = settings.as_object() else {
        return;
    };

    for (key, value) in settings {
        let Some(element) = input(document, key) else {
            continue;
        };

        if element.type_() == CHECKBOX {
            element.set_checked(value.as_bool().unwrap_or(false));
        } else if let Some(text) = value.as_str() {
            element.set_value(text);
        } else {
            element.set_value(&value.to_string());
        }
    }
}

async fn change(input: HtmlInputElement) -> Result<(), JsValue> {
    let id = input.id();

    if input.type_() != CHECKBOX {
        return browser::save(&json!({ id: input.value() })).await;
    }

    let Some(document) = document() else {
        return Ok(());
    };

    let request = json!({
        "op": "popup_change",
        "id": id,
        "value": input.checked(),
        "show_banner": checked(&document, "showBanner", true),
        "instant_open": checked(&document, "instantOpen", false),
    });
    let reply: Value = serde_json::from_str(&crate::request::handle(&request.to_string()))
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    let updates = reply["ok"].clone();

    show(&document, &updates);
    browser::save(&updates).await
}

fn listen(input: HtmlInputElement) {
    let target = input.clone();
    let listener = Closure::<dyn Fn()>::new(move || {
        wasm_bindgen_futures::spawn_local({
            let target = target.clone();

            async move {
                let _ = change(target).await;
            }
        });
    });

    let _ = input.add_event_listener_with_callback("change", listener.as_ref().unchecked_ref());
    listener.forget();
}

#[wasm_bindgen]
pub async fn start_popup() -> Result<(), JsValue> {
    let Some(document) = document() else {
        return Ok(());
    };

    show(&document, &browser::settings().await?);

    let inputs = document.query_selector_all("input")?;

    for index in 0..inputs.length() {
        if let Some(input) = inputs.get(index).and_then(|node| node.dyn_into().ok()) {
            listen(input);
        }
    }

    Ok(())
}
