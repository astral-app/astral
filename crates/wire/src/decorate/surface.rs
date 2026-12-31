use super::{
    AstralMessageBackgroundStyle, BUBBLE_PADDING, Block, BubbleSurface, CORNERS_ALL,
    MEDIA_CORNERS_FLUSH, MEDIA_INSET, NO_PADDING, Out, ReplyPlacement, Row, card_width,
    discord_children, media_block_radius, properties, shown_corners, wanted_inner_padding,
    write_card_sizes, write_corners, write_media_corners, write_media_sizes,
};

const REPLY_RADIUS: f64 = 9.0;
const REPLY_PADDING: [f32; 4] = [8.0, 3.0, 8.0, 3.0];

pub(super) fn valid_style(style: &AstralMessageBackgroundStyle) -> bool {
    style.radius.is_finite() && (0.0..=32.0).contains(&style.radius)
}

pub(super) fn put_unset_width(out: &mut Out, node: i32, fill: bool) {
    let properties = properties::current();
    out.update(node, 1);

    if fill {
        out.prop_string(properties.width, b"fill");
    } else {
        out.prop_unset(properties.width);
    }
}

pub(super) fn write_card_update(out: &mut Out, block: &Block, shown: bool, color: u32) {
    let properties = properties::current();
    out.update(block.card, 2);
    out.prop_long(
        properties.background,
        i64::from(if shown { color } else { block.card_color }),
    );
    out.prop_number(properties.radius, block.card_radius);

    if block.accent == 0 {
        return;
    }

    out.update(block.accent, 1);
    out.prop_long(
        properties.background,
        if shown {
            0
        } else {
            i64::from(block.accent_color)
        },
    );
}

pub(super) fn bubble_padding(style: &AstralMessageBackgroundStyle) -> [f32; 4] {
    let x = if style.padding_x > 0.0 {
        style.padding_x as f32
    } else {
        BUBBLE_PADDING[0]
    };

    let y = if style.padding_y > 0.0 {
        style.padding_y as f32
    } else {
        BUBBLE_PADDING[1]
    };

    [x, y, x, y]
}

#[derive(Clone, Copy)]
pub(super) struct BlockLook<'surface> {
    pub(super) shown: bool,
    pub(super) merged: bool,
    pub(super) color: u32,
    pub(super) radius: f64,
    pub(super) bubble_padding: [f32; 4],
    pub(super) surface: &'surface BubbleSurface,
}

pub(super) fn write_block_update(out: &mut Out, block: &Block, look: BlockLook<'_>) {
    let BlockLook {
        shown,
        merged,
        color,
        radius,
        bubble_padding,
        surface,
    } = look;

    if block.card != 0 {
        write_card_update(out, block, shown, color);

        if block.media {
            let inside = shown && merged;

            let (padding, margin) = if inside {
                (NO_PADDING, merged_media_margin(block))
            } else {
                (block.padding, block.margin)
            };

            out.update(block.id, 2);
            out.prop_quad(properties::current().padding, padding);
            out.prop_quad(properties::current().margin, margin);

            if card_width(block).is_some() {
                put_unset_width(out, block.id, !inside);
                write_card_sizes(out, block, inside);
            }
        }

        return;
    }

    let properties = properties::current();
    let shown = shown && !block.media_node;

    let padding = if block.media {
        block.padding
    } else {
        NO_PADDING
    };

    let width_count = u16::from(!block.media_node);
    out.update(block.id, if block.media { 4 } else { 3 } + width_count);
    let flush = surface.media_corners == MEDIA_CORNERS_FLUSH;

    let block_radius = if block.media {
        media_block_radius(block, radius, surface)
    } else {
        radius
    };

    out.prop_long(
        properties.background,
        if shown { i64::from(color) } else { 0 },
    );
    out.prop_number(properties.radius, if shown { block_radius } else { 0.0 });

    let inner = match (shown, block.media) {
        (false, _) => padding,
        (true, true) if merged || flush => NO_PADDING,
        (true, true) => [MEDIA_INSET; 4],
        (true, false) => bubble_padding,
    };

    out.prop_quad(properties.padding, inner);

    if block.media {
        let margin = if shown {
            let horizontal = if merged { MEDIA_INSET } else { 0.0 };

            let vertical = if merged {
                block.padding[1]
            } else {
                (block.padding[1] - MEDIA_INSET).max(0.0)
            };

            [
                block.margin[0] + horizontal,
                block.margin[1] + vertical,
                block.margin[2] + horizontal,
                block.margin[3] + horizontal,
            ]
        } else {
            block.margin
        };

        out.prop_quad(properties.margin, margin);
    }

    let fill = !shown || block.wide;

    if !block.media_node && fill {
        out.prop_string(properties.width, b"fill");
    } else if !block.media_node {
        out.prop_unset(properties.width);
    }

    for node in &block.children {
        put_unset_width(out, *node, fill);
    }

    if block.media {
        write_media_sizes(out, block, shown && !flush);
        write_media_corners(out, block, shown, radius, surface);
    }
}

pub(super) fn bubble_targets(state: &Row) -> Vec<i32> {
    if state.merged {
        return vec![state.column];
    }

    state
        .blocks
        .iter()
        .filter(|block| block.card == 0 && !block.media_node)
        .map(|block| block.id)
        .collect()
}

pub(super) fn uses_circular_curve(state: &Row) -> bool {
    state.surface.circular != 0 || shown_corners(state) != CORNERS_ALL
}

pub(super) fn write_surface(out: &mut Out, state: &Row, shown: bool) {
    let properties = properties::current();
    let surface = state.surface;
    let curve = properties::property_named("borderCurve");
    let blur = properties::property_named("backdropBlur");
    let count = 2 + u16::from(curve.is_some()) + u16::from(blur.is_some());

    for target in bubble_targets(state) {
        out.update(target, count);

        if let Some(curve) = curve {
            if shown {
                out.prop_string(
                    curve,
                    if uses_circular_curve(state) {
                        b"circular"
                    } else {
                        b"continuous"
                    },
                );
            } else {
                out.prop_unset(curve);
            }
        }

        if let Some(blur) = blur {
            if shown && surface.blur > 0.0 {
                out.prop_number(blur, surface.blur);
            } else {
                out.prop_unset(blur);
            }
        }

        if shown && surface.border_width > 0.0 {
            out.prop_long(properties.border_color, i64::from(surface.border_color));
            out.prop_number(properties.border_width, surface.border_width);
        } else {
            out.prop_unset(properties.border_color);
            out.prop_unset(properties.border_width);
        }
    }
}

pub(super) fn header_in_block(state: &Row) -> bool {
    state.header != 0 && state.blocks.iter().any(|block| block.id == state.header)
}

pub(super) fn mergeable(state: &Row, bubble: bool, header_inside_or_absent: bool) -> bool {
    bubble
        && (header_inside_or_absent || header_in_block(state))
        && state.column != 0
        && state
            .blocks
            .iter()
            .all(|block| block.parent == state.column)
        && state.blocks.iter().any(|block| block.media)
        && state.blocks.iter().any(|block| !block.media)
        && column_holds_only_bubble(state)
}

pub(super) fn column_holds_only_bubble(state: &Row) -> bool {
    state.column_children.iter().all(|child| {
        [state.header, state.media_host, state.reply_bar].contains(child)
            || state.blocks.iter().any(|block| block.id == *child)
            || discord_children(*child).is_empty()
    })
}

pub(super) fn write_column_bubble(
    out: &mut Out,
    state: &Row,
    merged: bool,
    color: u32,
    radius: f64,
) {
    let properties = properties::current();
    out.update(state.column, 5);
    out.prop_bool(properties.clip, merged);
    out.prop_long(
        properties.background,
        if merged { i64::from(color) } else { 0 },
    );
    out.prop_number(properties.radius, if merged { radius } else { 0.0 });

    if merged || state.column_fill == Some(false) {
        out.prop_unset(properties.width);
    } else if state.column_fill == Some(true) {
        out.prop_string(properties.width, b"fill");
    } else {
        out.prop_unset(properties.width);
    }

    match (merged, state.column_flex) {
        (true, _) | (false, None) => out.prop_unset(properties.flex),
        (false, Some(flex)) => out.prop_number(properties.flex, flex),
    }
}

pub(super) fn write_bubble_update(
    out: &mut Out,
    state: &mut Row,
    shown: bool,
    merged: bool,
    color: u32,
    radius: f64,
) {
    let was_merged = state.merged;

    if was_merged && !merged {
        write_corners(out, state, false, radius);
    }

    state.merged = merged;
    let block_color = if merged { 0 } else { color };
    let block_radius = if merged { 0.0 } else { radius };
    let surface = state.surface;

    let look = BlockLook {
        shown,
        merged,
        color: block_color,
        radius: block_radius,
        bubble_padding: state.applied_padding,
        surface: &surface,
    };

    for block in &state.blocks {
        write_block_update(out, block, look);
    }

    if merged || was_merged {
        write_column_bubble(out, state, merged, color, radius);
    }

    write_corners(out, state, shown, radius);
    write_surface(out, state, shown);
}

pub(super) fn write_preview_style(out: &mut Out, state: &Row, mode: ReplyPlacement, color: u32) {
    let properties = properties::current();
    let bubble = mode == ReplyPlacement::Bubble;
    out.update(state.reply, 3 + u16::from(state.reply_width_fill));
    out.prop_long(
        properties.background,
        if bubble { i64::from(color) } else { 0 },
    );
    out.prop_number(properties.radius, if bubble { REPLY_RADIUS } else { 0.0 });
    out.prop_quad(
        properties.padding,
        if bubble { REPLY_PADDING } else { NO_PADDING },
    );

    if state.reply_width_fill {
        if bubble {
            out.prop_unset(properties.width);
        } else {
            out.prop_string(properties.width, b"fill");
        }
    }
}

pub(super) fn write_background_update(out: &mut Out, row: i32, color: u32, radius: f64) {
    let properties = properties::current();
    out.update(row, 2);
    out.prop_long(properties.background, i64::from(color));
    out.prop_number(properties.radius, radius);
}

pub(super) fn merged_media_margin(block: &Block) -> [f32; 4] {
    [
        block.margin[0] + MEDIA_INSET,
        block.margin[1] + block.padding[1],
        block.margin[2] + MEDIA_INSET,
        block.margin[3] + MEDIA_INSET,
    ]
}

pub(super) fn write_inner_padding(out: &mut Out, state: &mut Row) {
    let wanted = wanted_inner_padding(state);

    if state.inner == 0 || wanted == state.inner_applied {
        return;
    }

    out.update(state.inner, 1);
    out.prop_quad(
        properties::current().padding,
        wanted.unwrap_or(state.inner_padding),
    );
    state.inner_applied = wanted;
}
