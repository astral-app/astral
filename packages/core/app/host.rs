pub use crate::lua::bridge::*;

pub fn toast(title: &str, content: &str) {
    super::toasts::show(0, &serde_json::json!({ "title": title, "content": content }));
}
