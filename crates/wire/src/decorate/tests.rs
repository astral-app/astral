use super::blocks::block_column;
use super::blocks::span_sets;
use super::forwarded::forwarded_ancestor;
use super::headers::write_header_layout;
use super::media::has_media_wrapper_ancestor;
use super::media::inset_size;
use super::media::is_embedded_media_block;
use super::replies::reply_body;
use super::surface::merged_media_margin;
use super::surface::write_column_bubble;

use super::{
    Batch, Block, FORWARDED_MESSAGE, MEDIA_BLOCK_PADDING, MEDIA_INSET, Row, TRACK_AUTHOR,
    TimePlacement, create_media_host, detach_media_host, drop_forwarded_parts,
    embedded_media_blocks, full_width_media, has_block_content, is_content_block, is_media_block,
    is_sticker_node, lift_forwarded_blocks, mergeable, refilled_text_blocks, remember_block,
    remember_block_children, remember_reply, sticker_bubble_block, string_is, track,
    wants_media_host, with_tracked, write_preview_style,
};

#[test]
fn messages_of_the_same_moment_in_a_second_keep_their_authors() {
    const MILLISECOND: u64 = 1 << 22;
    const FIRST: u64 = 377_229_600_000;

    let messages: Vec<u64> = (0..100)
        .map(|minute| (FIRST + minute * 60_000) * MILLISECOND)
        .collect();
    let slots: std::collections::BTreeSet<usize> = messages
        .iter()
        .map(|message| super::authors::author_slot(*message))
        .collect();

    assert_eq!(slots.len(), messages.len());
}

#[test]
fn learning_an_unauthored_rows_author_asks_for_a_refresh() {
    super::authors::take_authors_learned();
    assert!(super::authors::remember_author(9_100_000_000_000_001, 42));
    assert!(!super::authors::take_authors_learned());
    super::authors::note_unauthored(9_100_000_000_000_002);
    super::authors::remember_author(9_100_000_000_000_002, 42);
    assert!(super::authors::take_authors_learned());
    super::authors::remember_author(9_100_000_000_000_002, 42);
    assert!(!super::authors::take_authors_learned());
}

#[test]
fn badges_join_the_first_tag_that_asks() {
    let mut tag = super::AstralTag::zeroed();

    for (slot, byte) in tag.text.iter_mut().zip(b"Mod") {
        *slot = *byte as core::ffi::c_char;
    }

    tag.joins_badge = 1;
    let mut tags = [super::AstralTag::zeroed(), tag];
    super::badges::with_badges(|badges| badges.insert(4242, b"OP".to_vec()));
    assert_eq!(super::absorb_badge(&[4241, 4242], &mut tags), 4242);
    assert_eq!(
        super::field(&tags[1].text),
        " OP · Mod".trim_start().as_bytes()
    );
    assert_eq!(super::absorb_badge(&[4241], &mut tags), 0);
    let long = [b'x' as core::ffi::c_char; 32];
    assert!(super::badges::joined_text("OPé".as_bytes(), &long).len() <= 31);
}

use crate::fast_map::HashMap;
use crate::format::{MAX_SPANS, Span, wire_scan};
use crate::out::Out;
use crate::properties;
use astral_base::enums::ReplyPlacement;

fn sticker_batch(media_container: bool) -> (Vec<u8>, Vec<Span>) {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_string(properties.accessibility_id, b"message-row");
    out.create(2, b"view", 1);
    out.prop_string(
        properties.accessibility_id,
        b"message.content:500000000000000001",
    );
    out.create(3, b"view", if media_container { 2 } else { 0 });

    if media_container {
        out.prop_string(properties.width, b"fill");
        out.prop_quad(properties.padding, [0.0, 8.0, 0.0, 0.0]);
    }

    out.create(4, b"image", 1);
    out.prop_string(
        properties.uri,
        b"https://media.discordapp.net/stickers/77.webp",
    );
    out.put_children(1, &[2]);
    out.put_children(2, &[3]);
    out.put_children(3, &[4]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);
    (bytes, spans)
}

fn embedded_batch(invite: bool, wrapped: bool) -> (Vec<u8>, Vec<Span>, HashMap<i32, i32>) {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_string(properties.accessibility_id, b"message-row");
    out.create(2, b"view", 1);
    out.prop_string(
        properties.accessibility_id,
        b"message.content:500000000000000001",
    );
    out.create(3, b"view", if wrapped { 2 } else { 1 });
    out.prop_string(properties.width, b"fill");

    if wrapped {
        out.prop_quad(properties.padding, [0.0, 8.0, 0.0, 0.0]);
    }

    let mut links = HashMap::from_iter([(2, 1), (3, 1)]);

    if invite {
        out.create(4, b"view", 1);
        out.prop_string(properties.width, b"fill");
        out.create(5, b"image", 1);
        out.prop_string(properties.uri, b"https://cdn.discordapp.com/icons/1/2.png");
        out.create(6, b"view", 2);
        out.prop_string(properties.role, b"button");
        out.prop_events(properties.on, b"press");
        out.put_children(3, &[4]);
        out.put_children(4, &[5, 6]);
        links.extend([(4, 3), (5, 4), (6, 4)]);
    } else if wrapped {
        out.create(4, b"view", 1);
        out.prop_string(properties.width, b"fill");
        out.create(5, b"player", 1);
        out.prop_string(
            properties.uri,
            b"https://cdn.discordapp.com/attachments/1/2/video.mp4",
        );
        out.put_children(3, &[4]);
        out.put_children(4, &[5]);
        links.extend([(4, 3), (5, 4)]);
    } else {
        out.create(4, b"player", 1);
        out.prop_string(
            properties.uri,
            b"https://cdn.discordapp.com/attachments/1/2/video.mp4",
        );
        out.put_children(3, &[4]);
        links.insert(4, 3);
    }

    out.put_children(1, &[2, 3]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);
    (bytes, spans, links)
}

fn nested_column_batch() -> (Vec<u8>, Vec<Span>, HashMap<i32, i32>) {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 2);
    out.prop_string(properties.accessibility_id, b"message-row");
    out.prop_string(properties.direction, b"row");
    out.create(2, b"view", 0);
    out.create(3, b"view", 3);
    out.prop_string(properties.direction, b"column");
    out.prop_string(properties.width, b"fill");
    out.prop_number(properties.flex, 1.0);
    out.create(4, b"view", 1);
    out.prop_string(
        properties.accessibility_id,
        b"message.content:500000000000000001",
    );
    out.create(5, b"view", 2);
    out.prop_string(properties.width, b"fill");
    out.prop_quad(properties.padding, [0.0, 8.0, 0.0, 0.0]);
    out.create(6, b"player", 0);
    out.put_children(1, &[2, 3]);
    out.put_children(3, &[4, 5]);
    out.put_children(5, &[6]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);
    (
        bytes,
        spans,
        HashMap::from_iter([(2, 1), (3, 1), (4, 3), (5, 3), (6, 5)]),
    )
}

#[test]
fn reply_preview_without_fill_leaves_the_following_bubble_update_valid() {
    for reply_width_fill in [false, true] {
        let state = Row {
            reply: 93,
            reply_width_fill,
            ..Row::default()
        };

        let mut out = Out::batch();
        super::write_preview_style(&mut out, &state, super::ReplyPlacement::Inside, 0xFF00_0000);
        super::write_background_update(&mut out, 84, 0xFF00_0000, 16.0);
        let mut spans = vec![Span::default(); MAX_SPANS];
        let mut count = 0;
        assert_eq!(
            unsafe { wire_scan(out.bytes, out.length, spans.as_mut_ptr(), &mut count) },
            0
        );
        assert_eq!(count, 2);
        assert_eq!((spans[0].id, spans[1].id), (93, 84));
        out.discard();
    }
}

#[test]
fn full_width_media_shrinks_by_both_insets() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 0);
    out.create(2, b"view", 2);
    out.prop_number(properties.width, 309.0);
    out.prop_number(properties.height, 206.0);
    out.create(3, b"image", 2);
    out.prop_number(properties.width, 309.0);
    out.prop_number(properties.height, 206.0);
    out.create(4, b"view", 2);
    out.prop_number(properties.width, 64.0);
    out.prop_number(properties.height, 64.0);
    out.put_children(1, &[2]);
    out.put_children(2, &[3, 4]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let sized = full_width_media(&batch, 1);
    assert_eq!(
        sized.iter().map(|node| node.id).collect::<Vec<_>>(),
        vec![2, 3]
    );
    let (width, height) = inset_size(&sized[0]);
    assert_eq!(width, 309.0 - f64::from(MEDIA_INSET) * 2.0);
    assert!((height.unwrap_or_default() - 206.0 * width / 309.0).abs() < 1e-9);
}

#[test]
fn a_link_preview_widens_its_bubble_and_fits_inside_it() {
    let sized = |id, width, height| super::SizedNode {
        id,
        width,
        height,
        radius: None,
    };

    let block = Block {
        id: 1,
        media: true,
        card: 2,
        sized: vec![
            sized(2, 309.0, None),
            sized(3, 277.0, Some(207.0)),
            sized(4, 80.0, Some(80.0)),
        ],
        ..Block::default()
    };

    let surface = super::BubbleSurface::default();

    for (shown, card) in [(true, 309.0 - f64::from(MEDIA_INSET) * 2.0), (false, 309.0)] {
        let mut out = Out::batch();

        super::surface::write_block_update(
            &mut out,
            &block,
            super::surface::BlockLook {
                shown,
                merged: shown,
                color: 0xFF00_0000,
                radius: 16.0,
                bubble_padding: super::NO_PADDING,
                surface: &surface,
            },
        );

        let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
        out.discard();
        let mut spans = vec![Span::default(); MAX_SPANS];
        let mut count = 0;
        assert_eq!(
            unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
            0
        );
        let width = properties::current().width;

        let widths: Vec<_> = spans[..count]
            .iter()
            .filter_map(|span| Some((span.id, super::number_property(&bytes, span, width)?)))
            .collect();

        let fills = spans[..count]
            .iter()
            .any(|span| span.id == 1 && super::string_is(&bytes, span, width, b"fill"));

        assert_eq!(widths.iter().find(|(id, _)| *id == 2), Some(&(2, card)));
        assert_eq!(widths.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [2, 3]);
        assert_eq!(
            fills, !shown,
            "the row of the preview must not hide its width"
        );
    }
}

#[test]
fn an_embed_card_with_only_a_width_narrows_by_both_insets() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 0);
    out.create(2, b"stack", 2);
    out.prop_number(properties.width, 309.0);
    out.prop_number(properties.radius, 16.0);
    out.create(3, b"image", 2);
    out.prop_number(properties.width, 16.0);
    out.prop_number(properties.height, 16.0);
    out.put_children(1, &[2]);
    out.put_children(2, &[3]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let sized = full_width_media(&batch, 1);
    assert_eq!(
        sized.iter().map(|node| node.id).collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert_eq!(
        inset_size(&sized[0]),
        (309.0 - f64::from(MEDIA_INSET) * 2.0, None)
    );
    assert_eq!(inset_size(&sized[1]), (16.0, Some(16.0)));
}

#[test]
fn round_outer_keeps_the_side_away_from_the_avatar_round() {
    let mut row = Row {
        corners: super::CORNER_TOP_LEFT,
        ..Row::default()
    };

    assert_eq!(super::shown_corners(&row), super::CORNER_TOP_LEFT);
    row.surface.round_outer = 1;
    assert_eq!(
        super::shown_corners(&row),
        super::CORNER_TOP_LEFT | super::CORNER_TOP_RIGHT | super::CORNER_BOTTOM_RIGHT
    );
}

#[test]
fn grouped_bubbles_square_the_inner_right_corners_without_round_outer() {
    let mut row = Row {
        grouping: astral_base::enums::BubbleGrouping::Grouped,
        group_start: false,
        group_end: false,
        ..Row::default()
    };

    row.corners = super::grouped_corners(&row);
    assert_eq!(super::shown_corners(&row), 0);
    row.group_start = true;
    row.corners = super::grouped_corners(&row);
    assert_eq!(
        super::shown_corners(&row),
        super::CORNER_TOP_LEFT | super::CORNER_TOP_RIGHT
    );
    row.surface.round_outer = 1;
    row.group_start = false;
    row.corners = super::grouped_corners(&row);
    assert_eq!(
        super::shown_corners(&row),
        super::CORNER_TOP_RIGHT | super::CORNER_BOTTOM_RIGHT
    );
}

#[test]
fn squared_corners_draw_with_the_circular_curve() {
    let mut row = Row {
        corners: super::CORNERS_ALL,
        ..Row::default()
    };

    assert!(!super::surface::uses_circular_curve(&row));
    row.corners = super::CORNER_TOP_LEFT;
    assert!(super::surface::uses_circular_curve(&row));
}

#[test]
fn media_corner_modes_pick_the_bubble_radius() {
    let block = Block {
        media: true,
        sized: vec![super::SizedNode {
            id: 1,
            width: 100.0,
            height: Some(100.0),
            radius: Some(6.0),
        }],
        ..Block::default()
    };

    let mut surface = super::BubbleSurface::default();
    assert_eq!(super::media_block_radius(&block, 16.0, &surface), 16.0);
    surface.media_corners = super::MEDIA_CORNERS_CONCENTRIC;
    assert_eq!(
        super::media_block_radius(&block, 16.0, &surface),
        6.0 + f64::from(MEDIA_INSET)
    );
    surface.media_corners = super::MEDIA_CORNERS_FLUSH;
    assert_eq!(super::media_block_radius(&block, 16.0, &surface), 6.0);
}

#[test]
fn spacing_settings_set_the_gaps_inside_and_after_a_group() {
    let mut row = Row {
        bubble: true,
        applied_padding: [14.0, 10.0, 14.0, 10.0],
        ..Row::default()
    };

    assert_eq!(
        super::corners::wanted_group_gap(&row),
        Some(super::GROUP_GAP)
    );
    row.surface.group_spacing = 2.0;
    assert_eq!(super::corners::wanted_group_gap(&row), Some(2.0));
    row.group_end = true;
    assert_eq!(super::corners::wanted_group_gap(&row), None);
    row.surface.group_gap = 12.0;
    assert_eq!(super::corners::wanted_group_gap(&row), Some(12.0));
    row.surface.roomy = 1;
    assert_eq!(
        super::wanted_inner_padding(&row),
        Some([0.0, 5.0, 0.0, 17.0])
    );
}

#[test]
fn merged_media_margins_leave_space_inside_the_bubble() {
    let block = Block {
        padding: MEDIA_BLOCK_PADDING,
        margin: [1.0, 2.0, 3.0, 4.0],
        ..Block::default()
    };

    assert_eq!(
        merged_media_margin(&block),
        [
            1.0 + MEDIA_INSET,
            10.0,
            3.0 + MEDIA_INSET,
            4.0 + MEDIA_INSET
        ]
    );
}

#[test]
fn sticker_media_finds_its_own_bubble_block() {
    let (bytes, spans) = sticker_batch(false);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let links = HashMap::from_iter([(2, 1), (3, 2), (4, 3)]);
    assert!(is_sticker_node(
        &batch,
        spans.iter().find(|span| span.id == 4).unwrap()
    ));
    assert_eq!(sticker_bubble_block(&batch, &links, 4), Some(2));
}

#[test]
fn lottie_stickers_are_found_by_their_source() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"lottie", 1);
    out.prop_string(
        properties.src,
        b"https://media.discordapp.net/stickers/749054660769218631.json",
    );
    out.create(2, b"lottie", 1);
    out.prop_string(properties.src, b"https://example.com/animation.json");
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    assert!(is_sticker_node(
        &batch,
        spans.iter().find(|span| span.id == 1).unwrap()
    ));
    assert!(!is_sticker_node(
        &batch,
        spans.iter().find(|span| span.id == 2).unwrap()
    ));
}

#[test]
fn unwrapped_stickers_keep_their_bubble_on_the_media_node() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_string(properties.accessibility_id, b"message-row");
    out.create(2, b"view", 0);
    out.create(3, b"image", 1);
    out.prop_string(
        properties.uri,
        b"https://media.discordapp.net/stickers/77.webp",
    );
    out.put_children(1, &[2]);
    out.put_children(2, &[3]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let links = HashMap::from_iter([(2, 1), (3, 2)]);

    assert_eq!(sticker_bubble_block(&batch, &links, 3), Some(3));
}

#[test]
fn restructured_columns_drop_blocks_discord_detached() {
    let mut batch = Out::batch();
    batch.put_children(3, &[4, 5]);
    let bytes = unsafe { core::slice::from_raw_parts(batch.bytes, batch.length) }.to_vec();
    batch.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let row = Row {
        id: 1,
        column: 3,
        name_shown: true,
        shown_blocks: 2,
        blocks: vec![
            Block {
                id: 2,
                parent: 3,
                ..Block::default()
            },
            Block {
                id: 4,
                parent: 3,
                media: true,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    let mut backgrounds = super::Backgrounds {
        rows: HashMap::from_iter([(1, row)]),
        ..super::Backgrounds::default()
    };

    let mut out = Out::default();
    let mut changed = 0;
    super::prune_detached_blocks(&batch, &mut backgrounds, &mut out, &mut changed);
    out.discard();

    let state = &backgrounds.rows[&1];
    assert_eq!(
        state
            .blocks
            .iter()
            .map(|block| block.id)
            .collect::<Vec<_>>(),
        vec![4]
    );
    assert!(!state.name_shown);
    assert_eq!(state.shown_blocks, 1);
}

#[test]
fn a_hosted_header_layout_keeps_the_text_discord_just_recreated() {
    let mut swap = Out::batch();
    swap.put_children(91_002, &[91_009]);
    let bytes = unsafe { core::slice::from_raw_parts(swap.bytes, swap.length) }.to_vec();
    swap.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut expanded_length = 0;

    let expanded = unsafe {
        crate::children::wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut expanded_length,
        )
    };

    assert!(expanded.is_null());

    let stale = Block {
        id: 91_002,
        children: vec![91_005],
        ..Block::default()
    };

    assert_eq!(super::quotes::own_children(&stale, &[91_001]), vec![91_009]);

    let unknown = Block {
        id: 91_020,
        children: vec![91_021],
        ..Block::default()
    };

    assert_eq!(super::quotes::own_children(&unknown, &[]), vec![91_021]);
}

#[test]
fn a_recycled_text_block_filled_in_a_later_batch_is_bubbled_again() {
    let mut fill = Out::batch();
    fill.put_children(2, &[5]);
    fill.put_children(7, &[8]);
    let bytes = unsafe { core::slice::from_raw_parts(fill.bytes, fill.length) }.to_vec();
    fill.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let emptied = Row {
        id: 1,
        has_original: true,
        blocks: vec![Block {
            id: 2,
            ..Block::default()
        }],
        ..Row::default()
    };

    let bubbled = Row {
        id: 6,
        has_original: true,
        bubble: true,
        blocks: vec![Block {
            id: 7,
            has_content: true,
            ..Block::default()
        }],
        ..Row::default()
    };

    let rows = HashMap::from_iter([(1, emptied), (6, bubbled)]);

    assert_eq!(refilled_text_blocks(&batch, &rows, &[]), vec![2]);
    assert!(refilled_text_blocks(&batch, &rows, &[2]).is_empty());

    let mut block = rows[&1].blocks[0].clone();
    remember_block_children(&batch, &mut block);
    assert!(block.has_content);
}

#[test]
fn a_recycled_text_block_that_keeps_its_children_still_hugs_its_text() {
    let mut first = Out::batch();
    first.put_children(92_002, &[92_003]);
    let bytes = unsafe { core::slice::from_raw_parts(first.bytes, first.length) }.to_vec();
    first.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut expanded_length = 0;

    unsafe {
        crate::children::wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut expanded_length,
        );
    }

    let recycled = Batch {
        bytes: &[],
        spans: &[],
    };

    let mut block = Block {
        id: 92_002,
        ..Block::default()
    };

    remember_block_children(&recycled, &mut block);
    assert_eq!(block.children, vec![92_003]);
    assert!(block.has_content);
    assert!(!block.wide);
}

#[test]
fn a_name_row_ends_at_the_bubbles_edge_wherever_the_time_is() {
    let mut tree = Out::batch();
    tree.put_children(93_002, &[93_003]);
    let bytes = unsafe { core::slice::from_raw_parts(tree.bytes, tree.length) }.to_vec();
    tree.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    let mut expanded_length = 0;

    unsafe {
        crate::children::wire_expand_child_edits(
            bytes.as_ptr(),
            bytes.len(),
            spans.as_mut_ptr(),
            &mut count,
            &mut expanded_length,
        );
    }

    with_tracked(|tracked| track(tracked, 93_003, TRACK_AUTHOR, 7));

    for time in [TimePlacement::Header, TimePlacement::Inline] {
        let mut state = Row {
            id: 93_001,
            timestamp: 93_004,
            time_parent: 93_005,
            time_parent_children: vec![93_002, 93_004],
            ..Row::default()
        };

        let mut out = Out::batch();
        write_header_layout(&mut out, &mut state, &mut Vec::new(), None, true, time);
        let written = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
        out.discard();
        let mut spans = vec![Span::default(); MAX_SPANS];
        let mut count = 0;
        assert_eq!(
            unsafe {
                wire_scan(
                    written.as_ptr(),
                    written.len(),
                    spans.as_mut_ptr(),
                    &mut count,
                )
            },
            0
        );
        assert!(spans[..count].iter().any(|span| span.id == 93_002));
    }

    with_tracked(|tracked| tracked.remove(&93_003));
}

#[test]
fn recycled_content_views_drop_their_bubble_but_keep_discords_layout() {
    let properties = properties::current();
    let mut update = Out::batch();
    update.update(2, 2);
    update.prop_unset(properties.accessibility_id);
    update.prop_quad(properties.padding, [0.0, 0.0, 0.0, 4.0]);
    let bytes = unsafe { core::slice::from_raw_parts(update.bytes, update.length) }.to_vec();
    update.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let row = Row {
        id: 1,
        bubble: true,
        blocks: vec![
            Block {
                id: 2,
                ..Block::default()
            },
            Block {
                id: 4,
                media: true,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    let mut backgrounds = super::Backgrounds {
        rows: HashMap::from_iter([(1, row)]),
        ..super::Backgrounds::default()
    };

    let mut out = Out::default();
    let mut changed = 0;

    super::forget_untagged_blocks(&batch, &mut backgrounds, &mut out, &mut changed);

    assert_eq!(changed, 1);
    let blocks: Vec<i32> = backgrounds.rows[&1]
        .blocks
        .iter()
        .map(|block| block.id)
        .collect();
    assert_eq!(blocks, vec![4]);
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut output_spans = vec![Span::default(); MAX_SPANS];
    let mut output_count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                output_spans.as_mut_ptr(),
                &mut output_count,
            )
        },
        0
    );
    let cleared = output_spans[..output_count]
        .iter()
        .rev()
        .find(|span| span.op == crate::tag::Op::Update && span.id == 2)
        .expect("block update");
    assert!(super::has_property(&output, cleared, properties.background));
    assert!(!super::has_property(&output, cleared, properties.padding));
}

#[test]
fn removed_rows_reset_their_bubble_column_before_reuse() {
    let mut removal = Out::batch();
    removal.remove(&[1]);
    let bytes = unsafe { core::slice::from_raw_parts(removal.bytes, removal.length) }.to_vec();
    removal.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let row = Row {
        id: 1,
        original_color: 0xFF11_2233,
        original_radius: 16.0,
        bubble: true,
        merged: true,
        column: 3,
        column_flex: Some(1.0),
        column_fill: Some(false),
        blocks: vec![
            Block {
                id: 2,
                ..Block::default()
            },
            Block {
                id: 4,
                media: true,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    let mut backgrounds = super::Backgrounds {
        rows: HashMap::from_iter([(1, row)]),
        ..super::Backgrounds::default()
    };

    let mut out = Out::default();
    let mut changed = 0;

    super::rows::forget_removed_rows(&batch, &mut backgrounds, &mut out, &mut changed);

    assert_eq!(changed, 1);
    assert!(!backgrounds.rows.contains_key(&1));
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) };
    let mut output_spans = vec![Span::default(); MAX_SPANS];
    let mut output_count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                output_spans.as_mut_ptr(),
                &mut output_count,
            )
        },
        0
    );
    assert!(
        output_spans[..output_count]
            .iter()
            .any(|span| span.op == 2 && span.id == 3)
    );
    out.discard();
}

#[test]
fn sticker_media_uses_the_existing_media_bubble_block() {
    let (bytes, spans) = sticker_batch(true);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let links = HashMap::from_iter([(2, 1), (3, 2), (4, 3)]);
    assert_eq!(sticker_bubble_block(&batch, &links, 4), None);
}

#[test]
fn forwarded_messages_bubble_as_one_block() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(1, b"view", 1);
    out.prop_string(properties.accessibility_id, b"message-row");
    out.create(2, b"view", 1);
    out.prop_string(properties.accessibility_id, FORWARDED_MESSAGE);
    out.create(3, b"view", 0);
    out.create(4, b"image", 1);
    out.prop_string(
        properties.uri,
        b"https://media.discordapp.net/stickers/77.webp",
    );
    out.put_children(1, &[2]);
    out.put_children(2, &[3]);
    out.put_children(3, &[4]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );
    spans.truncate(count);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let links = HashMap::from_iter([(2, 1), (3, 2), (4, 3)]);
    let forward = spans.iter().find(|span| span.id == 2).unwrap();
    assert!(is_content_block(&batch, forward));
    assert_eq!(forwarded_ancestor(&batch, &links, 4), Some(2));
    let mut stickers = vec![4];
    drop_forwarded_parts(&batch, &links, &mut stickers);
    assert!(stickers.is_empty());
    let mut contents = vec![2];
    drop_forwarded_parts(&batch, &links, &mut contents);
    assert_eq!(contents, [2]);
    lift_forwarded_blocks(&batch, &links, &mut contents);
    assert_eq!(contents, [2]);
}

#[test]
fn video_players_are_bubbled_when_the_usual_media_wrapper_is_missing() {
    let (bytes, spans, links) = embedded_batch(false, false);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let video = spans.iter().find(|span| span.id == 3).unwrap();
    assert!(is_embedded_media_block(
        &batch,
        video,
        &mut Default::default()
    ));
    assert_eq!(embedded_media_blocks(&batch, &links), [3]);
}

#[test]
fn intrinsic_media_children_still_count_as_bubble_content() {
    let (bytes, spans, _) = embedded_batch(false, false);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let mut video = Block {
        id: 3,
        media: true,
        ..Block::default()
    };

    remember_block_children(&batch, &mut video);
    assert!(video.children.is_empty());
    assert!(has_block_content(&Row {
        blocks: vec![video],
        ..Row::default()
    }));
}

#[test]
fn invite_cards_with_a_thumbnail_and_button_are_bubbled() {
    let (bytes, spans, links) = embedded_batch(true, false);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let invite = spans.iter().find(|span| span.id == 3).unwrap();
    assert!(is_embedded_media_block(
        &batch,
        invite,
        &mut Default::default()
    ));
    assert_eq!(embedded_media_blocks(&batch, &links), [4]);
}

#[test]
fn embedded_video_keeps_its_discord_media_wrapper() {
    let (bytes, spans, links) = embedded_batch(false, true);

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let wrapper = spans.iter().find(|span| span.id == 3).unwrap();
    let embedded = spans.iter().find(|span| span.id == 4).unwrap();
    assert!(is_media_block(&batch, wrapper));
    assert!(is_embedded_media_block(
        &batch,
        embedded,
        &mut Default::default()
    ));
    assert!(has_media_wrapper_ancestor(&batch, &links, 4));
    assert!(embedded_media_blocks(&batch, &links).is_empty());
}

#[test]
fn merges_media_and_text_only_when_they_share_a_parent() {
    let shared_parent = Row {
        column: 3,
        column_fill: Some(false),
        blocks: vec![
            Block {
                id: 1,
                parent: 3,
                media: true,
                ..Block::default()
            },
            Block {
                id: 2,
                parent: 3,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    assert!(mergeable(&shared_parent, true, shared_parent.header == 0));

    let split_parents = Row {
        column: 3,
        column_fill: Some(false),
        blocks: vec![
            Block {
                id: 1,
                parent: 4,
                media: true,
                ..Block::default()
            },
            Block {
                id: 2,
                parent: 3,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    assert!(!mergeable(&split_parents, true, split_parents.header == 0));

    let full_width_parent = Row {
        column_fill: Some(true),
        ..shared_parent
    };

    assert!(mergeable(
        &full_width_parent,
        true,
        full_width_parent.header == 0
    ));
}

#[test]
fn merges_body_blocks_when_the_author_header_moves_inside() {
    let state = Row {
        header: 10,
        column: 3,
        name_shown: true,
        blocks: vec![
            Block {
                id: 1,
                parent: 3,
                media: true,
                ..Block::default()
            },
            Block {
                id: 2,
                parent: 3,
                ..Block::default()
            },
        ],
        ..Row::default()
    };

    assert!(mergeable(
        &state,
        true,
        state.header == 0 || state.name_shown
    ));
    assert!(!mergeable(
        &Row {
            name_shown: false,
            ..state
        },
        true,
        false
    ));
}

#[test]
fn reply_quote_and_avatar_do_not_replace_the_message_column() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(101, b"view", 0);
    out.create(102, b"view", 1);
    out.prop_string(properties.direction, b"column");
    out.create(103, b"view", 0);
    out.create(104, b"view", 0);
    out.create(105, b"view", 0);
    out.create(106, b"view", 0);
    out.create(107, b"view", 0);
    out.create(108, b"view", 0);
    out.create(109, b"player", 0);
    out.put_children(101, &[102]);
    out.put_children(102, &[103, 104]);
    out.put_children(104, &[105, 106]);
    out.put_children(106, &[107, 108]);
    out.put_children(108, &[109]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );

    let batch = Batch {
        bytes: &bytes,
        spans: &spans[..count],
    };

    let links = HashMap::from_iter([
        (102, 101),
        (103, 102),
        (104, 102),
        (105, 104),
        (106, 104),
        (107, 106),
        (108, 106),
        (109, 108),
    ]);

    let mut row = Row {
        id: 101,
        ..Row::default()
    };

    remember_block(&batch, &links, &mut row, 107, false);
    remember_block(&batch, &links, &mut row, 104, true);
    remember_block(&batch, &links, &mut row, 108, true);
    assert_eq!(row.column, 106);
    assert_eq!(
        row.blocks
            .iter()
            .map(|block| (block.id, block.parent))
            .collect::<Vec<_>>(),
        [(107, 106), (108, 106)]
    );
}

#[test]
fn media_only_rows_host_the_name_inside_the_column() {
    let mut row = Row {
        id: 1,
        column: 3,
        header: 4,
        column_children: vec![4, 5],
        blocks: vec![Block {
            id: 5,
            media: true,
            parent: 3,
            ..Block::default()
        }],
        ..Row::default()
    };

    assert!(wants_media_host(&row, true, true));
    assert!(!wants_media_host(&row, false, true));
    let mut out = Out::batch();
    create_media_host(&mut out, &mut row);
    out.discard();
    let host = row.media_host;
    assert!(
        host != 0
            && row
                .blocks
                .iter()
                .any(|block| block.id == host && !block.media && block.parent == 3)
    );
    assert!(wants_media_host(&row, true, true));
    assert_eq!(detach_media_host(&mut row), host);
    assert_eq!((row.media_host, row.blocks.len()), (0, 1));
}

#[test]
fn highlighted_rows_find_the_reply_under_their_highlight_bar() {
    let properties = properties::current();
    let mut out = Out::batch();
    out.create(201, b"view", 0);
    out.create(202, b"stack", 0);
    out.create(203, b"view", 1);
    out.prop_string(properties.direction, b"column");
    out.create(204, b"view", 1);
    out.prop_string(properties.direction, b"row");
    out.create(205, b"view", 0);
    out.create(206, b"view", 1);
    out.prop_string(properties.direction, b"column");
    out.create(207, b"view", 1);
    out.prop_string(properties.direction, b"column");
    out.create(208, b"view", 0);
    out.create(209, b"stack", 0);
    out.create(210, b"stack", 0);
    out.create(211, b"view", 1);
    out.prop_string(properties.direction, b"row");
    out.put_children(201, &[202]);
    out.put_children(202, &[203]);
    out.put_children(203, &[204]);
    out.put_children(204, &[205, 206]);
    out.put_children(206, &[207, 211]);
    out.put_children(207, &[208]);
    out.put_children(208, &[209, 210]);
    let bytes = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe { wire_scan(bytes.as_ptr(), bytes.len(), spans.as_mut_ptr(), &mut count) },
        0
    );

    let batch = Batch {
        bytes: &bytes,
        spans: &spans[..count],
    };

    assert_eq!(reply_body(&batch, 201), 206);

    let mut row = Row {
        id: 201,
        ..Row::default()
    };

    remember_reply(&batch, &mut row, 201);
    assert_eq!((row.reply, row.reply_bar), (210, 208));
}

#[test]
fn nested_media_merges_into_the_wrapping_message_column() {
    let (bytes, spans, links) = nested_column_batch();

    let batch = Batch {
        bytes: &bytes,
        spans: &spans,
    };

    let mut row = Row {
        id: 1,
        ..Row::default()
    };

    assert_eq!(block_column(&links, &row, 4), 3);
    remember_block(&batch, &links, &mut row, 4, false);
    remember_block(&batch, &links, &mut row, 5, true);
    assert_eq!(row.column, 3);
    assert!(row.column_fill.unwrap());
    assert!(mergeable(&row, true, row.header == 0));

    let mut out = Out::batch();
    write_column_bubble(&mut out, &row, true, 0xFF11_2233, 16.0);
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut output_spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                output_spans.as_mut_ptr(),
                &mut count,
            )
        },
        0
    );
    let column = output_spans[..count]
        .iter()
        .find(|span| span.id == 3)
        .unwrap();
    assert!(span_sets(&output, column, properties::current().width));
    assert!(!string_is(
        &output,
        column,
        properties::current().width,
        b"fill"
    ));

    let mut out = Out::batch();
    write_column_bubble(&mut out, &row, false, 0xFF11_2233, 16.0);
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut output_spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                output_spans.as_mut_ptr(),
                &mut count,
            )
        },
        0
    );
    let column = output_spans[..count]
        .iter()
        .find(|span| span.id == 3)
        .unwrap();
    assert!(string_is(
        &output,
        column,
        properties::current().width,
        b"fill"
    ));
}

#[test]
fn reply_bubble_preview_wraps_and_restores_its_original_width() {
    let state = Row {
        reply: 77,
        reply_width_fill: true,
        ..Row::default()
    };

    let mut out = Out::batch();
    write_preview_style(&mut out, &state, ReplyPlacement::Bubble, 0xFF11_2233);
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                spans.as_mut_ptr(),
                &mut count,
            )
        },
        0
    );
    let preview = spans[..count].iter().find(|span| span.id == 77).unwrap();
    assert!(span_sets(&output, preview, properties::current().width));
    assert!(!string_is(
        &output,
        preview,
        properties::current().width,
        b"fill"
    ));

    let mut out = Out::batch();
    write_preview_style(&mut out, &state, ReplyPlacement::Above, 0xFF11_2233);
    let output = unsafe { core::slice::from_raw_parts(out.bytes, out.length) }.to_vec();
    out.discard();
    let mut spans = vec![Span::default(); MAX_SPANS];
    let mut count = 0;
    assert_eq!(
        unsafe {
            wire_scan(
                output.as_ptr(),
                output.len(),
                spans.as_mut_ptr(),
                &mut count,
            )
        },
        0
    );
    let preview = spans[..count].iter().find(|span| span.id == 77).unwrap();
    assert!(string_is(
        &output,
        preview,
        properties::current().width,
        b"fill"
    ));
}
