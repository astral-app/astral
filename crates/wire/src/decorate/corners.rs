use super::{
    Block, BubbleGrouping, BubbleSurface, CORNER_BOTTOM_RIGHT, CORNER_TOP_LEFT, CORNER_TOP_RIGHT,
    CORNERS_ALL, GROUP_GAP, MEDIA_CORNERS_CONCENTRIC, MEDIA_CORNERS_FLUSH, MEDIA_CORNERS_REROUND,
    MEDIA_INSET, Out, Row, properties,
};

const DISCORD_MEDIA_RADIUS: f64 = 8.0;
const CORNER_BOTTOM_LEFT: i32 = 4;
const SQUARED_CORNER_RATIO: f64 = 0.3;

pub(super) fn media_radius(block: &Block) -> f64 {
    block
        .sized
        .iter()
        .find_map(|node| node.radius)
        .unwrap_or(DISCORD_MEDIA_RADIUS)
}

pub(super) fn media_block_radius(block: &Block, radius: f64, surface: &BubbleSurface) -> f64 {
    match surface.media_corners {
        MEDIA_CORNERS_CONCENTRIC => media_radius(block) + f64::from(MEDIA_INSET),
        MEDIA_CORNERS_FLUSH => media_radius(block),
        _ => radius,
    }
}

pub(super) fn write_media_corners(
    out: &mut Out,
    block: &Block,
    shown: bool,
    radius: f64,
    surface: &BubbleSurface,
) {
    let properties = properties::current();

    for node in &block.sized {
        let rerounded = shown && surface.media_corners == MEDIA_CORNERS_REROUND;
        out.update(node.id, 1);

        match (rerounded, node.radius) {
            (true, _) => out.prop_number(
                properties.radius,
                (radius - f64::from(MEDIA_INSET)).max(0.0),
            ),
            (false, Some(original)) => out.prop_number(properties.radius, original),
            (false, None) => out.prop_unset(properties.radius),
        }
    }
}

pub(super) fn put_corner(out: &mut Out, property: u16, shown: bool, rounded: bool, radius: f64) {
    if !shown {
        out.prop_unset(property);
        return;
    }

    out.prop_number(
        property,
        if rounded {
            radius
        } else {
            radius * SQUARED_CORNER_RATIO
        },
    );
}

pub(super) fn shown_corners(state: &Row) -> i32 {
    let corners = if state.corners >= 0 {
        state.corners
    } else {
        CORNERS_ALL
    };

    if state.surface.round_outer != 0 {
        corners | CORNER_TOP_RIGHT | CORNER_BOTTOM_RIGHT
    } else {
        corners
    }
}

pub(super) fn write_corners(out: &mut Out, state: &Row, shown: bool, radius: f64) {
    let properties = properties::current();
    let corners = shown_corners(state);

    let targets: Vec<i32> = if state.merged {
        vec![state.column]
    } else {
        state
            .blocks
            .iter()
            .filter(|block| block.card == 0 && !block.media_node)
            .map(|block| block.id)
            .collect()
    };

    for target in targets {
        out.update(target, 4);
        put_corner(
            out,
            properties.radius_top_left,
            shown,
            corners & CORNER_TOP_LEFT != 0,
            radius,
        );
        put_corner(
            out,
            properties.radius_top_right,
            shown,
            corners & CORNER_TOP_RIGHT != 0,
            radius,
        );
        put_corner(
            out,
            properties.radius_bottom_left,
            shown,
            corners & CORNER_BOTTOM_LEFT != 0,
            radius,
        );
        put_corner(
            out,
            properties.radius_bottom_right,
            shown,
            corners & CORNER_BOTTOM_RIGHT != 0,
            radius,
        );
    }
}

pub(super) fn grouped_corners(state: &Row) -> i32 {
    let (start, end) = (state.group_start, state.group_end);

    match state.grouping {
        BubbleGrouping::Separate => CORNERS_ALL,
        BubbleGrouping::Grouped | BubbleGrouping::Joined => {
            (if start {
                CORNER_TOP_LEFT | CORNER_TOP_RIGHT
            } else {
                0
            }) | if end {
                CORNER_BOTTOM_LEFT | CORNER_BOTTOM_RIGHT
            } else {
                0
            }
        }
    }
}

pub(super) fn wanted_group_gap(state: &Row) -> Option<f32> {
    if !state.bubble {
        return None;
    }

    let surface = state.surface;

    if state.group_end {
        return (surface.group_gap >= 0.0).then_some(surface.group_gap as f32);
    }

    if state.grouping == BubbleGrouping::Joined {
        return Some(0.0);
    }

    Some(if surface.group_spacing >= 0.0 {
        surface.group_spacing as f32
    } else {
        GROUP_GAP
    })
}

pub(super) fn roomy_padding(state: &Row) -> f32 {
    if state.bubble && state.surface.roomy != 0 {
        state.applied_padding[1] / 2.0
    } else {
        0.0
    }
}

pub(super) fn wanted_inner_padding(state: &Row) -> Option<[f32; 4]> {
    let gap = wanted_group_gap(state);
    let roomy = roomy_padding(state);

    if gap.is_none() && !state.merged && roomy == 0.0 {
        return None;
    }

    let mut padding = state.inner_padding;

    if let Some(gap) = gap {
        padding[3] = gap;
    }

    padding[1] += roomy;
    padding[3] += roomy;
    Some(padding)
}
