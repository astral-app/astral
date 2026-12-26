use super::{
    BRAND_TEXT, CRITICAL_TEXT, MUTED_TEXT, SLIDER_INACTIVE, SUBTLE_BORDER, TRANSLUCENT_FILL, hero,
    toolbar,
};

pub(super) static ANIMATED_SWITCH: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

pub(super) const SWITCH_ON: u32 = 0xFF58_65F2;

pub(super) const SWITCH_OFF: u32 = 0x1F00_0000;

pub(super) const THUMB: u32 = 0xFFFF_FFFF;

pub(super) const LOCKED_OPACITY: f64 = 0.5;

pub(super) const SWITCH_BORDER: u32 = 0x1F97_979F;

pub fn animate_switch(key: &[u8]) {
    *ANIMATED_SWITCH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(key.to_vec());
}

pub(super) fn take_animated_switch(key: &[u8]) -> bool {
    let mut animated = ANIMATED_SWITCH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());

    if animated.as_deref() != Some(key) {
        return false;
    }

    *animated = None;
    true
}

pub(super) fn switch_offset(on: bool) -> f64 {
    if on { 28.0 } else { 0.0 }
}

#[derive(Clone, Copy)]
pub(super) struct SwitchLook {
    pub(super) offset: f64,
    pub(super) track: u32,
    pub(super) border: u32,
    pub(super) thumb: u32,
}

impl SwitchLook {
    pub(super) fn slide(self) -> (f64, u32) {
        (self.offset, self.track)
    }
}

pub(super) fn switch_look(on: bool, light: bool) -> SwitchLook {
    let (track, border, thumb) = match (on, light) {
        (true, false) => (SWITCH_ON, SWITCH_BORDER, THUMB),
        (true, true) => (SWITCH_ON, 0x4797_979F, THUMB),
        (false, false) => (SWITCH_OFF, SWITCH_BORDER, THUMB),
        (false, true) => (0x0500_0000, 0x2900_0000, 0xFF62_636D),
    };

    SwitchLook {
        offset: switch_offset(on),
        track,
        border,
        thumb,
    }
}

pub(super) const ON_LIGHT: [(u32, u32); 9] = [
    (hero::POSITIVE, 0xFF01_713A),
    (hero::WARNING, 0xFF94_5300),
    (MUTED_TEXT, 0xFF6C_6D76),
    (BRAND_TEXT, 0xFF52_5FE0),
    (CRITICAL_TEXT, 0xFFB9_2733),
    (TRANSLUCENT_FILL, 0x1F97_979F),
    (toolbar::SEGMENT_SELECTED, 0x3D97_979F),
    (SUBTLE_BORDER, 0x4797_979F),
    (SLIDER_INACTIVE, 0xFFC5_C6CA),
];

pub(super) fn is_dark(color: u32) -> bool {
    let [blue, green, red, _] = color.to_le_bytes();
    u32::from(red) + u32::from(green) + u32::from(blue) < 3 * 0x80
}
