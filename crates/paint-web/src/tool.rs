use js_sys::{Function, Reflect};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};

#[derive(Clone)]
pub struct SendFunction(Function);

unsafe impl Send for SendFunction {}

unsafe impl Sync for SendFunction {}

impl SendFunction {
    pub fn new(function: Function) -> Self {
        Self(function)
    }

    pub fn call(&self, message: &str) {
        let _ = self.0.call1(&JsValue::NULL, &JsValue::from_str(message));
    }
}

#[derive(Deserialize)]
struct Reply<T> {
    value: Option<T>,
}

#[derive(Deserialize)]
pub struct Piece {
    pub text: String,
    pub x: f32,
    pub width: f32,
    pub run: usize,
    pub ending: bool,
    pub right_to_left: bool,
}

#[derive(Deserialize)]
pub struct Line {
    pub pieces: Vec<Piece>,
    pub left: f32,
    pub height: f32,
}

pub struct Page {
    tool: Function,
    source: Function,
}

impl Page {
    pub fn new(tool: Function, source: Function) -> Self {
        Self { tool, source }
    }

    pub fn ask<T: DeserializeOwned>(&self, name: &str, input: &str) -> Option<T> {
        let reply = self
            .tool
            .call2(
                &JsValue::NULL,
                &JsValue::from_str(name),
                &JsValue::from_str(input),
            )
            .ok()?
            .as_string()?;

        serde_json::from_str::<Reply<T>>(&reply).ok()?.value
    }

    pub fn source(&self, uri: &str) -> Option<String> {
        self.source
            .call1(&JsValue::NULL, &JsValue::from_str(uri))
            .ok()?
            .as_string()
            .filter(|source| !source.is_empty())
    }

    pub fn lines(
        &self,
        label: &astral_layout::draw::Label,
        width: f32,
        right_to_left: bool,
    ) -> Vec<Line> {
        let request = json!({ "label": label, "width": width, "right_to_left": right_to_left });

        self.ask("text_wrap", &request.to_string())
            .unwrap_or_default()
    }
}

pub fn preferred_format() -> wgpu::TextureFormat {
    let named = Reflect::get(&js_sys::global(), &JsValue::from_str("navigator"))
        .and_then(|navigator| Reflect::get(&navigator, &JsValue::from_str("gpu")))
        .and_then(|gpu| {
            Reflect::get(&gpu, &JsValue::from_str("getPreferredCanvasFormat"))?
                .dyn_into::<Function>()?
                .call0(&gpu)
        })
        .ok()
        .and_then(|format| format.as_string());

    if named.as_deref() == Some("rgba8unorm") {
        wgpu::TextureFormat::Rgba8Unorm
    } else {
        wgpu::TextureFormat::Bgra8Unorm
    }
}
