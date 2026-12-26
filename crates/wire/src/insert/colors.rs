use super::{
    AstralInsertNode, BACKGROUND, COLOR, FOLLOWED, INSERT_FOLLOW_SURFACE,
    INSERT_FOLLOW_SURFACE_RADIUS, INSERT_FOLLOW_TEXT, INSERT_IMAGE, RADIUS, TINT, Target, VecDeque,
    discord_children, discord_parent, node_record, properties,
};

const FOLLOW_ANCESTORS: usize = 3;
const FOLLOW_SEARCH_NODES: usize = 256;

#[derive(Clone, Copy, Default)]
pub(super) struct Surface {
    pub(super) color: Option<u32>,
    pub(super) radius: Option<f64>,
}

pub(super) fn discord_text_color(target: i32) -> Option<u32> {
    discord_color(target, properties::current().color, true).map(|(_, color)| color)
}

pub(super) fn target_text_color(id: i32, target: &Target) -> Option<u32> {
    discord_text_color(if target.style_source > 0 {
        target.style_source
    } else {
        id
    })
}

/// The background and text colours Discord uses at or below a node, as far as they are known.
pub fn discord_colors(target: i32) -> Option<(u32, u32)> {
    discord_surface(target)
        .color
        .zip(discord_text_color(target))
}

pub(super) fn discord_surface(target: i32) -> Surface {
    let properties = properties::current();

    let Some((node, color)) = discord_color(target, properties.background, false) else {
        return Surface::default();
    };

    Surface {
        color: Some(color),
        radius: crate::theme::tracked_number(node, properties.radius),
    }
}

pub(super) fn discord_color(target: i32, color: u16, text_only: bool) -> Option<(i32, u32)> {
    let mut root = Some(target);

    for _ in 0..FOLLOW_ANCESTORS {
        let top = root?;
        let mut pending = VecDeque::from([top]);
        let mut visited = 0;

        while let Some(node) = pending.pop_front()
            && visited < FOLLOW_SEARCH_NODES
        {
            visited += 1;

            if (!text_only || node_record(node).is_some_and(|record| record.kind == "text"))
                && let Some(found) =
                    crate::theme::tracked_color(node, color).filter(|found| found >> 24 != 0)
            {
                return Some((node, crate::theme::shown_color(found)));
            }

            pending.extend(discord_children(node));
        }

        root = discord_parent(top);
    }

    None
}

pub(super) fn followed(
    nodes: &[AstralInsertNode],
    text: Option<u32>,
    surface: Surface,
) -> Vec<AstralInsertNode> {
    nodes
        .iter()
        .map(|node| {
            let mut node = node.clone();

            if node.fields & INSERT_FOLLOW_TEXT != 0
                && let Some(color) = text
            {
                node.color = color;
                node.fields |= if node.kind == INSERT_IMAGE {
                    TINT
                } else {
                    COLOR
                };
            }

            if node.fields & INSERT_FOLLOW_SURFACE != 0
                && let Some(color) = surface.color
            {
                node.background = color;
                node.fields |= BACKGROUND;
            }

            if node.fields & INSERT_FOLLOW_SURFACE_RADIUS != 0
                && let Some(radius) = surface.radius
            {
                node.radius = radius;
                node.fields |= RADIUS;
            }

            node.fields &= !FOLLOWED;
            node
        })
        .collect()
}
