use core::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_core_foundation::CGFloat;
use serde_json::Value;

use crate::runtime::ui::rgb;

use super::LIGHT_STYLE;

pub(super) fn hex(value: u32) -> Retained<AnyObject> {
    let [_, red, green, blue] = value.to_be_bytes();

    rgb(red, green, blue)
}

fn with_alpha(color: &AnyObject, alpha: u32) -> Retained<AnyObject> {
    let alpha = CGFloat::from(alpha as u8) / 255.0;

    unsafe { msg_send![color, colorWithAlphaComponent: alpha] }
}

pub(super) fn themed(dark: u32, light: u32) -> Retained<AnyObject> {
    let (dark, light) = (hex(dark), hex(light));
    let provider = RcBlock::new(move |traits: NonNull<AnyObject>| -> *mut AnyObject {
        let style: isize = unsafe { msg_send![traits.as_ref(), userInterfaceStyle] };
        let chosen = if style == LIGHT_STYLE { &light } else { &dark };
        Retained::as_ptr(chosen).cast_mut()
    });

    unsafe { msg_send![class!(UIColor), colorWithDynamicProvider: &*provider] }
}

pub(super) fn sheet_background() -> Retained<AnyObject> {
    themed(0x23_2428, 0xF2_F3F5)
}

pub(super) fn surface_color() -> Retained<AnyObject> {
    themed(0x2B_2D31, 0xFF_FFFF)
}

pub(super) fn code_background() -> Retained<AnyObject> {
    themed(0x1E_1F22, 0xE3_E5E8)
}

pub(super) fn primary_text() -> Retained<AnyObject> {
    themed(0xF2_F3F5, 0x06_0607)
}

pub(super) fn muted_text() -> Retained<AnyObject> {
    themed(0xB5_BAC1, 0x4E_5058)
}

pub(super) fn divider_color() -> Retained<AnyObject> {
    themed(0x3F_4147, 0xD4_D7DC)
}

fn named_color(name: &str) -> Option<Retained<AnyObject>> {
    match name {
        "muted" => Some(muted_text()),
        "primary" => Some(primary_text()),
        "link" => Some(themed(0x00_A8FC, 0x00_6CE7)),
        "positive" => Some(themed(0x23_A55A, 0x1F_8B4C)),
        "danger" => Some(themed(0xF2_3F43, 0xDA_373C)),
        _ => None,
    }
}

fn hex_color(text: &str) -> Option<Retained<AnyObject>> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let parsed = u32::from_str_radix(digits, 16).ok()?;

    match digits.len() {
        6 => Some(hex(parsed)),
        8 => Some(with_alpha(&hex(parsed & 0xFF_FFFF), parsed >> 24)),
        _ => None,
    }
}

pub(super) fn color_value(value: &Value, fallback: Retained<AnyObject>) -> Retained<AnyObject> {
    match value {
        Value::Number(number) => {
            let argb = number
                .as_u64()
                .and_then(|argb| u32::try_from(argb).ok())
                .unwrap_or(0);
            let base = hex(argb & 0xFF_FFFF);
            let alpha = argb >> 24;

            if alpha == 0 {
                base
            } else {
                with_alpha(&base, alpha)
            }
        }
        Value::String(text) => named_color(text)
            .or_else(|| hex_color(text))
            .unwrap_or(fallback),
        _ => fallback,
    }
}
