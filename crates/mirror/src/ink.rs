pub const PRIMARY: u32 = 0xfffb_fbfb;
pub const NORMAL: u32 = 0xffef_eff1;
pub const SUBTLE: u32 = 0xffab_acb2;
pub const MUTED: u32 = 0xff96_979e;
pub const CHANNEL_ICON: u32 = 0xff81_828a;
pub const LINK: u32 = 0xff4d_96ee;
pub const LINE: u32 = 0x1f97_979f;
pub const RAIL_DIVIDER: u32 = 0x1f97_979f;
pub const DIVIDER: u32 = 0x3396_979e;
pub const SELECTED: u32 = 0x3397_979f;
pub const PLAY: u32 = 0xff02_0202;
pub const PROVIDER: u32 = 0xffc4_c9ce;
pub const TILE_FAINT: u32 = 0x1497_979f;
pub const TILE: u32 = 0x1aff_ffff;
pub const CODE: u32 = 0xff1e_1f24;
pub const MENTION: u32 = 0xffa9_bbff;
pub const MENTION_FILL: u32 = 0x3d58_65f2;
pub const BLURPLE: u32 = 0xff58_65f2;
pub const MENTIONS: u32 = 0xff94_9cf7;
pub const CONTEXT: u32 = 0xff04_1b2e;
pub const ANSWERED: u32 = 0x2958_65f2;
pub const ONLINE: u32 = 0xff3b_a55c;
pub const INLINE_CODE: u32 = 0x1458_65f2;
pub const REACTION: u32 = 0x13d6_edff;
pub const REACTED: u32 = 0x3d58_65f2;
pub const REACTED_COUNT: u32 = 0xffb9_c8ff;
pub const CARD: u32 = 0xff0c_0e27;
pub const CARD_LINE: u32 = 0x0a97_979f;
pub const CARD_SHEEN: u32 = 0x0dd6_edff;
pub const BUTTON_LINE: u32 = 0x14ff_ffff;
pub const WHITE: u32 = 0xffff_ffff;
pub const CHIP: u32 = 0x1ad6_edff;
pub const SHADE: u32 = 0x9900_0000;
pub const EMPTY: u32 = 0xb300_0000;
pub const FOLLOWED: u32 = 0xff79_8df9;
pub const STARTER: u32 = 0xffc9_cdfb;
pub const STARTER_TEXT: u32 = 0xff47_52c4;
pub const REPLY_LINE: u32 = 0xff47_4851;
pub const SHEET: u32 = 0xff18_042c;
pub const DANGER: u32 = 0xfff8_7e7a;
pub const PING: u32 = 0xffd2_2d39;
pub const HIDDEN: u32 = 0xff3f_4048;

const OPAQUE: u32 = 0xff00_0000;
const FAINT: u32 = 0x1a00_0000;
const RGB: u32 = 0x00ff_ffff;

pub fn of(hex: Option<&str>) -> Option<u32> {
    let digits = hex?.strip_prefix('#')?;

    u32::from_str_radix(digits, 16)
        .ok()
        .map(|rgb| OPAQUE | (rgb & RGB))
}

pub fn faint(color: u32) -> u32 {
    FAINT | (color & RGB)
}
