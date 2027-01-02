use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

const EVENT_FRAME: u8 = 1;
const NODE_OFFSET: usize = 2;
const EVENT_OFFSET: usize = 6;
const PAYLOAD_OFFSET: usize = EVENT_OFFSET + 2;
const OBJECT_TAG: u8 = 8;
const INT_TAG: u8 = 3;
const OBJECT_HEADER: usize = 5;
const INT_FIELD: usize = 7;
const NO_ROW: i64 = -1;

const VIEW_PREFIX: [u8; 6] = [0, 0, 0, 0, EVENT_FRAME, EVENT_FRAME];
const VIEW_EVENT_OFFSET: usize = 4;
const BATCH_FRAME: u8 = 4;
const BATCH_HEADER: usize = 16;
const BATCH_EXTRA_OFFSET: usize = 12;
const LENGTH_PREFIX: usize = 4;
const MAX_QUEUED: usize = 64;
const OWN_TIMER: i32 = i32::MAX - 1;
const LONGEST_QUEUED: Duration = Duration::from_secs(5);

pub const PASS: i32 = 0;
pub const HANDLED: i32 = 1;
pub const HANDLED_CLOSE_MENU: i32 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EventIds {
    pub press: Option<u16>,
    pub long_press: Option<u16>,
    pub change: Option<u16>,
    pub row_press_down: Option<u16>,
    pub row_press: Option<u16>,
    pub row_double_tap: Option<u16>,
    pub index: Option<u16>,
    pub dismiss: Option<u16>,
    pub change_text: Option<u16>,
    pub submit: Option<u16>,
    pub range: Option<u16>,
    pub scroll_settle: Option<u16>,
    pub scroll_offset: Option<u16>,
}

static IDS: OnceLock<EventIds> = OnceLock::new();
static NAMES: OnceLock<Vec<(String, u16)>> = OnceLock::new();

fn position(names: &[String], wanted: &str) -> Option<u16> {
    names
        .iter()
        .position(|name| name == wanted)
        .and_then(|index| u16::try_from(index).ok())
}

pub fn ids_from(names: &[String]) -> EventIds {
    EventIds {
        press: position(names, "press"),
        long_press: position(names, "longPress"),
        change: position(names, "change"),
        row_press_down: position(names, "rowPressDown"),
        row_press: position(names, "rowPress"),
        row_double_tap: position(names, "rowDoubleTap"),
        index: position(names, "index"),
        dismiss: position(names, "dismiss"),
        change_text: position(names, "changeText"),
        submit: position(names, "submit"),
        range: position(names, "range"),
        scroll_settle: position(names, "scrollSettle"),
        scroll_offset: position(names, "scrollOffset"),
    }
}

pub fn remember(names: &[String]) {
    if names.is_empty() {
        return;
    }

    let _ = IDS.set(ids_from(names));
    let _ = NAMES.set(
        names
            .iter()
            .enumerate()
            .filter_map(|(index, name)| Some((name.clone(), u16::try_from(index).ok()?)))
            .collect(),
    );
}

fn u16_at(event: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        event.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn i32_at(event: &[u8], offset: usize) -> Option<i32> {
    Some(i32::from_le_bytes(
        event.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

pub fn row_index(event: &[u8], index_property: Option<u16>) -> i64 {
    let Some(index_property) = index_property else {
        return NO_ROW;
    };

    if event.get(PAYLOAD_OFFSET) != Some(&OBJECT_TAG) {
        return NO_ROW;
    }

    let Some(fields) = i32_at(event, PAYLOAD_OFFSET + 1) else {
        return NO_ROW;
    };

    let mut offset = PAYLOAD_OFFSET + OBJECT_HEADER;

    for _ in 0..fields.max(0) {
        let (Some(property), Some(&INT_TAG)) = (u16_at(event, offset), event.get(offset + 2))
        else {
            return NO_ROW;
        };

        if property == index_property {
            return i32_at(event, offset + 3).map_or(NO_ROW, i64::from);
        }

        offset += INT_FIELD;
    }

    NO_ROW
}

#[derive(Debug, PartialEq)]
pub enum Event<'a> {
    Press(i32),
    LongPress(i32),
    Change(i32, &'a [u8]),
    RowPressDown(i32, i64),
    RowPress(i32, i64),
    RowDoubleTap(i32, i64),
    Dismiss(i32),
    ChangeText(i32, &'a [u8]),
    Submit(i32),
    Other(i32),
}

pub fn decode<'a>(event: &'a [u8], ids: &EventIds) -> Event<'a> {
    if event.len() < PAYLOAD_OFFSET || event[0] != EVENT_FRAME || event[1] != EVENT_FRAME {
        return Event::Other(0);
    }

    let (Some(kind), Some(node)) = (u16_at(event, EVENT_OFFSET), i32_at(event, NODE_OFFSET)) else {
        return Event::Other(0);
    };

    match Some(kind) {
        kind if kind == ids.press => Event::Press(node),
        kind if kind == ids.long_press => Event::LongPress(node),
        kind if kind == ids.change => Event::Change(node, &event[PAYLOAD_OFFSET..]),
        kind if kind == ids.row_press_down => {
            Event::RowPressDown(node, row_index(event, ids.index))
        }
        kind if kind == ids.row_press => Event::RowPress(node, row_index(event, ids.index)),
        kind if kind == ids.row_double_tap => {
            Event::RowDoubleTap(node, row_index(event, ids.index))
        }
        kind if kind == ids.dismiss => Event::Dismiss(node),
        kind if kind == ids.change_text => Event::ChangeText(node, &event[PAYLOAD_OFFSET..]),
        kind if kind == ids.submit => Event::Submit(node),
        _ => Event::Other(node),
    }
}

/// The addon's row `event` presses, when a press on it closes Discord's menu. The menu has to be gone before the
/// addon runs, or closing it closes what the addon opens instead.
pub fn closing_row(event: &[u8]) -> Option<String> {
    let Event::Press(node) = decode(event, IDS.get()?) else {
        return None;
    };

    super::identifier_of(node).filter(|identifier| {
        super::pressable::pressable(identifier) == super::pressable::Pressable::MessageAction
    })
}

fn press(node: i32) -> i32 {
    if crate::wire::profile_tabs::native_pressed(node) {
        crate::lua::host::platform(crate::lua::host::platform_call::Call::RefreshDecorations);
    }

    match super::press(node) {
        Some(super::pressable::Pressable::MessageAction) => HANDLED_CLOSE_MENU,
        Some(_) => HANDLED,
        None => {
            super::touch_message(node, NO_ROW);
            PASS
        }
    }
}

fn plugins_event(event: &[u8]) -> Option<i32> {
    if crate::wire::view_events::nothing_wanted()
        || event.first_chunk() != Some(&[EVENT_FRAME, EVENT_FRAME])
    {
        return None;
    }

    let names = NAMES.get()?;
    let (name, _) = names.get(usize::from(u16_at(event, EVENT_OFFSET)?))?;

    if !crate::wire::view_events::is_wanted(name) {
        return None;
    }

    let node = i32_at(event, NODE_OFFSET)?;
    let listened = {
        let _held = super::wire();
        crate::wire::patch::listened(node, name)
    }?;
    let payload = crate::wire::view_events::payload(event.get(PAYLOAD_OFFSET..)?, names);

    let is_claimed = listened.names.iter().any(|(identifier, kind)| {
        let target = crate::lua::host::events::ViewTarget {
            node,
            identifier: &String::from_utf8_lossy(identifier),
            kind: &String::from_utf8_lossy(kind),
        };

        crate::lua::host::events::view_event(&target, name, &payload.arguments, payload.shortened)
    });

    (is_claimed || !listened.is_discords).then_some(HANDLED)
}

/// Follows which messages are on screen, from what a list reports about its visible rows.
fn note_scrolling(event: &[u8]) {
    let Some(ids) = IDS.get() else { return };

    if event.first_chunk() != Some(&[EVENT_FRAME, EVENT_FRAME]) {
        return;
    }

    let (Some(kind), Some(list)) = (u16_at(event, EVENT_OFFSET), i32_at(event, NODE_OFFSET)) else {
        return;
    };

    if Some(kind) == ids.scroll_settle {
        crate::diagnostics::frame_blame::settled_at(Instant::now());
        super::visible_messages::settled(list);
    } else if Some(kind) == ids.range
        && let (Some(payload), Some(names)) = (event.get(PAYLOAD_OFFSET..), NAMES.get())
    {
        let range = crate::wire::view_events::payload(payload, names).arguments;

        if range["scrolling"] == true
            && crate::diagnostics::frame_blame::scrolling_at(Instant::now())
        {
            super::host::request(super::host::Request::CountScrollFrames);
        }

        super::visible_messages::moved(list, &range);
    }
}

/// Hands Discord the event it expects: about more rows than the screen asked for when an addon orders them, and about
/// its own picture when an addon swapped it.
fn replaced(event: &[u8]) -> Option<i32> {
    let replacement = {
        let _held = super::wire();
        crate::wire::row_order::widened(event)
            .or_else(|| crate::wire::patch::with_own_picture(event))
    }?;

    crate::wire::send_event::deliver(&replacement).then_some(HANDLED)
}

/// Tells an addon that one of its own lists moved.
fn addons_scroll(event: &[u8]) -> Option<i32> {
    let ids = IDS.get()?;

    if event.first_chunk() != Some(&[EVENT_FRAME, EVENT_FRAME]) {
        return None;
    }

    let kind = Some(u16_at(event, EVENT_OFFSET)?);
    let has_settled = kind == ids.scroll_settle;

    if !has_settled && kind != ids.scroll_offset {
        return None;
    }

    let node = i32_at(event, NODE_OFFSET)?;
    let identifier = crate::wire::identifiers::identifier(node)?;
    let identifier = core::str::from_utf8(&identifier)
        .ok()
        .filter(|identifier| identifier.starts_with(crate::lua::host::INSERTED_SCROLL_PREFIX))?;
    let payload =
        crate::wire::view_events::payload(event.get(PAYLOAD_OFFSET..)?, NAMES.get()?).arguments;

    super::scrolled::moved(identifier, &payload, has_settled);

    Some(HANDLED)
}

pub fn handle(event: &[u8]) -> i32 {
    note_scrolling(event);
    addons_scroll(event)
        .or_else(|| plugins_event(event))
        .or_else(|| replaced(event))
        .unwrap_or_else(|| handle_builtin(event))
}

fn handle_builtin(event: &[u8]) -> i32 {
    let Some(ids) = IDS.get() else { return PASS };

    match decode(event, ids) {
        Event::Press(node) => press(node),
        Event::LongPress(node) => {
            if super::long_press(node) {
                HANDLED
            } else {
                super::hold_media(node);
                PASS
            }
        }
        Event::Change(node, payload) => {
            if super::slide(node, payload) {
                HANDLED
            } else {
                PASS
            }
        }
        Event::RowPressDown(node, row) => {
            super::touch_message(node, row);
            PASS
        }
        Event::RowPress(node, _) | Event::RowDoubleTap(node, _) if super::overlays::owns(node) => {
            HANDLED
        }
        Event::RowPress(node, row) => {
            row_pressed(crate::lua::enums::Event::MessagePress, node, row)
        }
        Event::RowDoubleTap(node, row) => {
            row_pressed(crate::lua::enums::Event::MessageDoublePress, node, row)
        }
        Event::Dismiss(node) if super::overlays::dismissed(node) => HANDLED,
        Event::ChangeText(node, payload)
            if super::phoenix_sheets::input_event(node, Some(payload)) =>
        {
            HANDLED
        }
        Event::ChangeText(node, payload) if typed_in_insert(node, Some(payload)) => HANDLED,
        Event::ChangeText(node, payload) if settings_search(node, payload) => HANDLED,
        Event::Submit(node) if super::phoenix_sheets::input_event(node, None) => HANDLED,
        Event::Submit(node) if typed_in_insert(node, None) => HANDLED,
        Event::ChangeText(node, _) | Event::Submit(node) if super::overlays::owns(node) => HANDLED,
        Event::ChangeText(..) | Event::Submit(_) => PASS,
        Event::Dismiss(node) | Event::Other(node) => {
            if super::overlays::owns(node) {
                HANDLED
            } else {
                PASS
            }
        }
    }
}

pub fn handle_beside_native(event: &[u8]) -> i32 {
    note_scrolling(event);

    if let Some(outcome) = addons_scroll(event)
        .or_else(|| plugins_event(event))
        .or_else(|| replaced(event))
    {
        return outcome;
    }

    let Some(ids) = IDS.get() else { return PASS };

    match decode(event, ids) {
        Event::Press(node) => {
            if super::pressable_node(node) {
                return PASS;
            }

            if crate::wire::profile_tabs::native_pressed(node) {
                crate::lua::host::platform(
                    crate::lua::host::platform_call::Call::RefreshDecorations,
                );
            }

            super::touch_message(node, NO_ROW);
            PASS
        }
        Event::LongPress(node) => {
            super::hold_media(node);
            PASS
        }
        Event::RowPressDown(..)
        | Event::RowPress(..)
        | Event::RowDoubleTap(..)
        | Event::Dismiss(_)
        | Event::Submit(_) => handle_builtin(event),
        Event::ChangeText(node, payload) if typed_in_insert(node, Some(payload)) => HANDLED,
        _ => PASS,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Remaining {
    Everything,
    Nothing,
    Only(Vec<u8>),
}

fn is_view_frame(frame: &[u8]) -> bool {
    frame.starts_with(&VIEW_PREFIX)
}

fn length_at(bytes: &[u8], offset: usize) -> Option<usize> {
    usize::try_from(u32::from_le_bytes(
        bytes
            .get(offset..offset.checked_add(LENGTH_PREFIX)?)?
            .try_into()
            .ok()?,
    ))
    .ok()
}

fn batched_frames(batch: &[u8]) -> Option<(usize, Vec<&[u8]>)> {
    let first = BATCH_HEADER.checked_add(length_at(batch, BATCH_EXTRA_OFFSET)?)?;
    let mut frames = Vec::new();
    let mut offset = first;

    while offset < batch.len() {
        let start = offset + LENGTH_PREFIX;
        let end = start.checked_add(length_at(batch, offset)?)?;
        frames.push(batch.get(start..end)?);
        offset = end;
    }

    Some((first, frames))
}

pub fn filter(dispatch: &[u8], handle: impl FnMut(&[u8]) -> i32) -> Remaining {
    filter_of(None, dispatch, handle)
}

fn filter_of(
    guest: Option<u64>,
    dispatch: &[u8],
    mut handle: impl FnMut(&[u8]) -> i32,
) -> Remaining {
    let mut taken = |frame: &[u8]| {
        super::bridge_compare::bridge_event(frame);
        crate::wire::host_taps::observe_event(frame);

        if crate::wire::uploads::answers(frame) {
            return true;
        }

        if guest.is_some_and(|guest| super::bridge_traffic::takes_event(guest, frame)) {
            return true;
        }

        is_view_frame(frame) && handle(&frame[VIEW_EVENT_OFFSET..]) != PASS
    };

    if dispatch.first() != Some(&BATCH_FRAME) {
        return if taken(dispatch) {
            Remaining::Nothing
        } else {
            Remaining::Everything
        };
    }

    let Some((header, frames)) = batched_frames(dispatch) else {
        return Remaining::Everything;
    };

    let kept: Vec<&[u8]> = frames
        .iter()
        .copied()
        .filter(|frame| !taken(frame))
        .collect();

    if kept.len() == frames.len() {
        return Remaining::Everything;
    }

    if kept.is_empty() {
        return Remaining::Nothing;
    }

    let mut batch = dispatch[..header].to_vec();

    for frame in kept {
        batch.extend_from_slice(&(frame.len() as u32).to_le_bytes());
        batch.extend_from_slice(frame);
    }

    Remaining::Only(batch)
}

enum Waiting {
    Event(Vec<u8>),
    Act { message: u64, action: String },
}

struct Queued {
    waiting: Waiting,
    since: Instant,
}

impl Queued {
    /// Whether nobody expects it any more. Which rows a list needs stays true.
    fn is_too_late(&self) -> bool {
        let is_range = matches!(&self.waiting, Waiting::Event(event)
            if u16_at(event, EVENT_OFFSET).is_some_and(|kind| IDS.get().and_then(|ids| ids.range) == Some(kind)));

        !is_range && self.since.elapsed() >= LONGEST_QUEUED
    }
}

static QUEUED: Mutex<VecDeque<Queued>> = Mutex::new(VecDeque::new());

fn queued() -> MutexGuard<'static, VecDeque<Queued>> {
    QUEUED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn keep(waiting: Waiting) -> bool {
    let mut queued = queued();
    queued.retain(|queued| !queued.is_too_late());

    if queued.len() == MAX_QUEUED {
        return false;
    }

    queued.push_back(Queued {
        waiting,
        since: Instant::now(),
    });

    true
}

/// Keeps an event until Discord's own thread is ready for it, since nothing else may hand it one.
pub fn queue(event: &[u8]) -> bool {
    let kept = keep(Waiting::Event(event.to_vec()));
    ask_for_dispatch();

    kept
}

/// Has Phoenix call Discord soon, so that what waits need not wait for a touch: a timer that is not Discord's ends at
/// once. Discord passes over ids it does not know, as a timer may end while it is being cleared.
fn ask_for_dispatch() {
    use crate::wire::host_send::{HostValue, call};

    let _ = call(
        "Timing.set",
        vec![
            ("id".to_owned(), HostValue::Int(OWN_TIMER)),
            ("delay".to_owned(), HostValue::Int(0)),
        ],
    );
}

/// Keeps an action for a message, whose row may move before Discord's thread is ready.
pub fn queue_act(message: u64, action: &str) -> bool {
    let kept = keep(Waiting::Act {
        message,
        action: action.to_owned(),
    });
    ask_for_dispatch();

    kept
}

/// Hands what waits to Discord after the dispatch it is getting now, until `send` answers something. The rest
/// stays for the next one, except what has waited so long that nobody expects it any more.
pub fn send_queued<T>(mut send: impl FnMut(&[u8]) -> Option<T>) -> Option<T> {
    // What Discord does with one may queue more, which has to wait for its next dispatch.
    let count = queued().len();

    for _ in 0..count {
        let next = queued().pop_front()?;

        if next.is_too_late() {
            continue;
        }

        let event = match next.waiting {
            Waiting::Event(event) => event,
            Waiting::Act { message, action } => {
                let _held = super::wire();

                match crate::wire::send_event::prepared_act(message, &action) {
                    Ok(event) => event,
                    Err(_) => continue,
                }
            }
        };

        let outcome = send(&[&VIEW_PREFIX[..VIEW_EVENT_OFFSET], &event].concat());

        if outcome.is_some() {
            return outcome;
        }
    }

    None
}

pub fn observe(dispatch: &[u8]) -> Remaining {
    filter(dispatch, |_| PASS)
}

/// Like `observe`, for a platform whose traffic `bridge_traffic` handles.
pub fn observe_of(guest: u64, dispatch: &[u8]) -> Remaining {
    filter_of(Some(guest), dispatch, |_| PASS)
}

fn row_pressed(event: crate::lua::enums::Event, list: i32, row: i64) -> i32 {
    if super::press_row(event, list, row) {
        HANDLED
    } else {
        PASS
    }
}

fn typed_in_insert(node: i32, payload: Option<&[u8]>) -> bool {
    let Some(identifier) = crate::wire::identifiers::identifier(node) else {
        return false;
    };

    let identifier = String::from_utf8_lossy(&identifier).into_owned();

    if !identifier.starts_with(crate::lua::host::INSERTED_INPUT_PREFIX) {
        return false;
    }

    match payload {
        Some(payload) => {
            let text = crate::wire::events::event_text(payload).unwrap_or_default();
            crate::lua::host::nodes::type_in_inserted_node(&identifier, &text)
        }
        None => {
            crate::support::executor::spawn(move || {
                crate::lua::host::nodes::submit_inserted_node(&identifier);
            });
            true
        }
    }
}

fn settings_search(node: i32, payload: &[u8]) -> bool {
    let Some(identifier) = crate::wire::identifiers::identifier(node) else {
        return false;
    };

    let text = crate::wire::events::event_text(payload).unwrap_or_default();

    crate::settings::navigator::search(&String::from_utf8_lossy(&identifier), &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> EventIds {
        ids_from(&[
            "x".into(),
            "press".into(),
            "change".into(),
            "rowPressDown".into(),
            "index".into(),
            "longPress".into(),
            "rowPress".into(),
            "rowDoubleTap".into(),
        ])
    }

    fn frame(kind: u16, node: i32, payload: &[u8]) -> Vec<u8> {
        let mut event = vec![EVENT_FRAME, EVENT_FRAME];
        event.extend_from_slice(&node.to_le_bytes());
        event.extend_from_slice(&kind.to_le_bytes());
        event.extend_from_slice(payload);

        event
    }

    #[test]
    fn an_empty_table_leaves_room_for_the_real_names() {
        remember(&[]);
        assert_eq!(NAMES.get(), None);

        remember(&["press".into(), "rowPress".into()]);
        assert_eq!(IDS.get().and_then(|ids| ids.row_press), Some(1));
    }

    #[test]
    fn decodes_presses_and_changes() {
        assert_eq!(decode(&frame(1, 7, &[]), &ids()), Event::Press(7));
        assert_eq!(
            decode(&frame(2, 9, &[4, 5]), &ids()),
            Event::Change(9, &[4, 5])
        );
        assert_eq!(decode(&frame(5, 3, &[]), &ids()), Event::LongPress(3));
        assert_eq!(decode(&frame(42, 9, &[]), &ids()), Event::Other(9));
        assert_eq!(decode(&[0, 1, 2], &ids()), Event::Other(0));
    }

    #[test]
    fn reads_the_pressed_row_index() {
        let mut payload = vec![OBJECT_TAG];
        payload.extend_from_slice(&2i32.to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload.push(INT_TAG);
        payload.extend_from_slice(&5i32.to_le_bytes());
        payload.extend_from_slice(&4u16.to_le_bytes());
        payload.push(INT_TAG);
        payload.extend_from_slice(&31i32.to_le_bytes());
        assert_eq!(
            decode(&frame(3, 2, &payload), &ids()),
            Event::RowPressDown(2, 31)
        );
        assert_eq!(
            decode(&frame(6, 2, &payload), &ids()),
            Event::RowPress(2, 31)
        );
        assert_eq!(
            decode(&frame(7, 2, &payload), &ids()),
            Event::RowDoubleTap(2, 31)
        );
        assert_eq!(row_index(&frame(3, 2, &[1]), Some(4)), NO_ROW);
    }

    #[test]
    fn missing_names_never_match() {
        let none = ids_from(&[]);
        assert_eq!(decode(&frame(0, 1, &[]), &none), Event::Other(1));
    }

    fn dispatched(kind: u16, node: i32) -> Vec<u8> {
        [vec![0; VIEW_EVENT_OFFSET], frame(kind, node, &[])].concat()
    }

    fn batch(frames: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = vec![0; BATCH_HEADER];
        bytes[0] = BATCH_FRAME;
        bytes[BATCH_EXTRA_OFFSET] = 2;
        bytes.extend_from_slice(&[9, 9]);

        for frame in frames {
            bytes.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            bytes.extend_from_slice(frame);
        }

        bytes
    }

    fn take_node_seven(event: &[u8]) -> i32 {
        i32::from(decode(event, &ids()) == Event::Press(7))
    }

    #[test]
    fn a_dispatch_loses_only_the_events_astral_takes() {
        let host = vec![3, 0, 5, 0];
        let (mine, other) = (dispatched(1, 7), dispatched(1, 8));
        assert_eq!(filter(&mine, take_node_seven), Remaining::Nothing);
        assert_eq!(filter(&other, take_node_seven), Remaining::Everything);
        assert_eq!(filter(&host, |_| HANDLED), Remaining::Everything);
        assert_eq!(
            filter(
                &batch(&[other.clone(), mine.clone(), host.clone()]),
                take_node_seven
            ),
            Remaining::Only(batch(&[other.clone(), host.clone()]))
        );
        assert_eq!(
            filter(&batch(&[other, host]), take_node_seven),
            Remaining::Everything
        );
        assert_eq!(
            filter(&batch(&[mine.clone(), mine.clone()]), take_node_seven),
            Remaining::Nothing
        );
    }

    #[test]
    fn queued_events_wait_for_the_next_dispatch() {
        let sent = |stops_at: Option<usize>| {
            let mut sent = Vec::new();
            let outcome = send_queued(|event| {
                sent.push(event.to_vec());
                (Some(sent.len()) == stops_at).then_some(())
            });
            assert_eq!(outcome.is_some(), stops_at.is_some());
            sent
        };

        for node in [7, 8, 9] {
            assert!(queue(&frame(1, node, &[])));
        }

        assert!(queue_act(5, "reply"), "its message is gone by then");
        assert_eq!(sent(Some(1)), [dispatched(1, 7)]);
        assert_eq!(sent(None), [dispatched(1, 8), dispatched(1, 9)]);
        assert!(sent(None).is_empty());

        assert!(queue(&frame(1, 7, &[])));
        queued()[0].since -= LONGEST_QUEUED;
        assert!(sent(None).is_empty(), "too late to be expected");
    }

    #[test]
    fn a_damaged_batch_passes_untouched() {
        let mut damaged = batch(&[dispatched(1, 7)]);
        damaged.pop();
        assert_eq!(filter(&damaged, take_node_seven), Remaining::Everything);
        assert_eq!(
            filter(&[BATCH_FRAME, 0], take_node_seven),
            Remaining::Everything
        );
        assert_eq!(filter(&[], take_node_seven), Remaining::Everything);
    }
}
