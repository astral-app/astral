mod builder;
mod category;
mod navigators;
mod specs;
mod switches;
mod templates;

use super::tag::{Op, Tag};
use core::ffi::{CStr, c_char, c_int};
use std::ffi::CString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};

use super::clone::{Change, Edit, clone_creation};

use super::format::{
    Span, batch_of, child, find_string, spans_of, type_is, wire_child_list, wire_creation,
    wire_first_of_type, wire_parent_of,
};

use super::out::{AstralWireBuffer, Out, PropertyOut};
use super::properties::{self, AstralWireProperties};

mod buttons;
mod card;
mod empty;
mod header;
mod hero;
mod pictures;
mod toolbar;

use buttons::{Size, Variant};

use builder::{Builder, style};
use category::{corner, create_category, settings_category_anchors};
use navigators::track_navigators;
pub use specs::*;
pub use switches::*;
use templates::{capture_templates, integer_property};

const LOGO_ICON: &[u8] = b"res://astral_logo";
const TITLE_DEPTH: c_int = 4;
const ANCHOR: &[u8] = b"settings.row.account";
const MAX_CATEGORY_ROWS: usize = 8;
const CATEGORY_TEXT: usize = 96;
const FIRST_PAGE_ID: i32 = 0x7a00_0100;
const PAGE_ID_STRIDE: i32 = 0x40000;
const MAX_NAVIGATOR_CHILDREN: usize = 64;
const MAX_PAGE_NODES: usize = 8192;
const MAX_PAGES: usize = 4;
const MAX_CHILDREN: usize = 4096;

pub static IMAGE_GENERATION: AtomicU32 = AtomicU32::new(0);
pub static PACK_ICONS_SHOWN: AtomicBool = AtomicBool::new(false);
pub static PACKED_SIMPLE_LOGO: AtomicBool = AtomicBool::new(false);
const SIMPLE_LOGO_ICON: &[u8] = b"res://astral_logo-simple";

fn untinted_icon(icon: &[u8]) -> bool {
    icon == LOGO_ICON || (icon == SIMPLE_LOGO_ICON && PACKED_SIMPLE_LOGO.load(Ordering::Acquire))
}

fn generational(uri: &[u8]) -> Vec<u8> {
    let generation = IMAGE_GENERATION.load(Ordering::Acquire);
    let pack_shown = PACK_ICONS_SHOWN.load(Ordering::Acquire);

    if !pack_shown || generation == 0 || !super::images::packable_icon(uri) || uri.contains(&b'#') {
        return uri.to_vec();
    }

    [uri, format!("#{generation}").as_bytes()].concat()
}

const SLIDER_INACTIVE: u32 = 0xFF4E_5058;
const MUTED_TEXT: u32 = 0xFF94_9BA4;

const TRANSLUCENT_FILL: u32 = 0x1FFF_FFFF;
const DESTRUCTIVE_FILL: u32 = 0xFFDA_373C;
const SUBTLE_BORDER: u32 = 0x1F97_979F;
const CRITICAL_TEXT: u32 = 0xFFF2_3F43;

/// Discord's `TEXT_BRAND`, which no captured settings template carries.
const BRAND_TEXT: u32 = 0xFF94_9CF7;

const ROW_SEGMENTED: c_int = 9;

// Discord's `TableRow` draws its sub-label as text-sm (14/18) and trailing text as text-md (16/20), both muted.

#[derive(Clone, Default)]
struct Navigator {
    id: i32,
    children: Vec<i32>,
    index: i32,
}

#[derive(Default)]
struct Page {
    ids: Vec<i32>,
    first_id: i32,
    next_id: i32,
    list: i32,
    content_start: usize,
    content_end: usize,
    previous_children: Vec<i32>,
    previous_index: i32,
    built: Vec<BuiltSection>,
    reusable: Vec<BuiltSection>,
    search: Option<SearchNodes>,
}

/// The toolbar search field's input and clear button, updated in place when the controls are reused.
struct SearchNodes {
    input: i32,
    clear: i32,
    shown: bool,
}

struct BuiltSection {
    signature: String,
    root: i32,
    ids: Vec<i32>,
}

struct CategoryRow {
    key: Vec<u8>,
    title: Vec<u8>,
    icon: Vec<u8>,
}

struct State {
    category_list: i32,
    category_ids: Vec<i32>,
    category_active: bool,
    /// Whether the list starts with Discord's own settings, so astral goes above them, rather than with the search.
    leads_list: bool,
    category_title: Vec<u8>,
    category_rows: Vec<CategoryRow>,
    templates: Vec<Option<Vec<u8>>>,
    templates_ready: bool,
    header_has_pad: bool,
    title_has_inner: bool,
    template_failure: String,
    navigators: Vec<Navigator>,
    navigations: u64,
    settings_navigator: i32,
    settings_screen: i32,
    pages: Vec<Page>,
}

impl State {
    fn new() -> Self {
        State {
            category_list: 0,
            category_ids: Vec::new(),
            category_active: false,
            leads_list: false,
            category_title: b"astral".to_vec(),
            category_rows: Vec::new(),
            templates: vec![None; ROLE_COUNT],
            templates_ready: false,
            header_has_pad: false,
            title_has_inner: false,
            template_failure: "no settings batch seen".into(),
            navigators: Vec::new(),
            navigations: 0,
            settings_navigator: 0,
            settings_screen: 0,
            pages: Vec::new(),
        }
    }

    fn navigator(&mut self, id: i32) -> Option<&mut Navigator> {
        self.navigators
            .iter_mut()
            .find(|navigator| navigator.id == id)
    }

    fn open_settings(&self) -> Option<&Navigator> {
        self.navigators.iter().find(|navigator| {
            navigator.id == self.settings_navigator
                && navigator.children.contains(&self.settings_screen)
        })
    }
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static TEMPLATE_SOURCE: AtomicPtr<u8> = AtomicPtr::new(core::ptr::null_mut());
static STATUS: Mutex<Option<CString>> = Mutex::new(None);

fn with_state<T>(work: impl FnOnce(&mut State) -> T) -> Option<T> {
    let mut state = STATE.lock().ok()?;
    Some(work(state.get_or_insert_with(State::new)))
}

fn clipped(value: Vec<u8>) -> Vec<u8> {
    value.into_iter().take(CATEGORY_TEXT - 1).collect()
}

pub unsafe fn astral_wire_set_category(
    title: *const c_char,
    rows: *const AstralRowSpec,
    count: usize,
) {
    let title = clipped(text_or_empty(title));
    let rows: Vec<CategoryRow> = list(rows, count.min(MAX_CATEGORY_ROWS))
        .iter()
        .map(|row| CategoryRow {
            key: clipped(text_or_empty(row.key)),
            title: clipped(text_or_empty(row.title)),
            icon: clipped(text_or_empty(row.icon)),
        })
        .collect();
    with_state(|state| {
        state.category_title = title;
        state.category_rows = rows;
    });
}

pub fn wire_set_template_source(raw: *const u8) {
    TEMPLATE_SOURCE.store(raw.cast_mut(), Ordering::Relaxed);
}

struct Batch<'a> {
    bytes: *const u8,
    spans: &'a [Span],
}

impl Batch<'_> {
    fn parent(&self, id: i32) -> i32 {
        if id == 0 {
            0
        } else {
            unsafe { wire_parent_of(self.bytes, self.spans.as_ptr(), self.spans.len(), id) }
        }
    }

    fn children(&self, id: i32) -> Vec<i32> {
        let Some(list) = (id != 0)
            .then(|| unsafe {
                wire_child_list(self.bytes, self.spans.as_ptr(), self.spans.len(), id).as_ref()
            })
            .flatten()
        else {
            return Vec::new();
        };

        let data = batch_of(self.bytes, list);
        (0..list.child_count)
            .map(|position| child(data, list, position))
            .collect()
    }

    fn child_at(&self, id: i32, position: usize) -> i32 {
        self.children(id).get(position).copied().unwrap_or(0)
    }

    fn creation(&self, id: i32) -> Option<&Span> {
        (id != 0)
            .then(|| unsafe { wire_creation(self.spans.as_ptr(), self.spans.len(), id).as_ref() })
            .flatten()
    }

    fn first_text(&self, id: i32) -> i32 {
        unsafe {
            wire_first_of_type(
                self.bytes,
                self.spans.as_ptr(),
                self.spans.len(),
                id,
                c"text".as_ptr(),
                TITLE_DEPTH,
            )
        }
    }
}

fn put_children(out: &mut Out, parent: i32, children: &[i32]) {
    out.put_children(parent, children);
}

fn put_removal(out: &mut Out, ids: &[i32]) {
    super::shader::forget_all(ids);
    out.put_op(Op::Remove);
    out.put32(ids.len() as u32);

    for id in ids {
        out.put(&id.to_le_bytes());
    }
}

fn put_list_with_astral(out: &mut Out, state: &State, batch: &Batch, list: i32) {
    let first = state.category_ids.first().copied().unwrap_or(0);
    let mut children = Vec::new();

    if state.leads_list {
        children.push(first);
    }

    for id in batch.children(list) {
        if children.len() >= MAX_CHILDREN - 1 {
            break;
        }

        if id == first {
            continue;
        }

        children.push(id);

        if children.len() == 1 && !state.leads_list {
            children.push(first);
        }
    }

    put_children(out, list, &children);
}

fn empty_buffer(buffer: *mut AstralWireBuffer) -> Option<&'static mut AstralWireBuffer> {
    let buffer = unsafe { buffer.as_mut() }?;

    *buffer = AstralWireBuffer {
        bytes: core::ptr::null_mut(),
        length: 0,
    };

    Some(buffer)
}

fn put_index(out: &mut Out, navigator: i32, index: i32) {
    out.update(navigator, 1);
    out.prop_int(properties::current().index, index);
}

pub fn navigations() -> u64 {
    with_state(|state| state.navigations).unwrap_or(0)
}

pub fn push_blocker() -> Option<String> {
    with_state(|state| {
        let Some(navigator) = state.open_settings() else {
            let is_unknown = state.category_active && !state.template_failure.is_empty();

            return Some(if is_unknown {
                state.template_failure.clone()
            } else {
                "Discord's settings are not open".to_string()
            });
        };

        if !state.templates_ready {
            return Some(if state.template_failure.is_empty() {
                "the settings templates are not ready".to_string()
            } else {
                state.template_failure.clone()
            });
        }

        if state.pages.len() >= MAX_PAGES {
            return Some(format!("{MAX_PAGES} astral pages are already open"));
        }

        (navigator.children.len() >= MAX_NAVIGATOR_CHILDREN).then(|| {
            format!("Discord's settings navigator already holds {MAX_NAVIGATOR_CHILDREN} screens")
        })
    })
    .flatten()
}

pub unsafe fn astral_page_push(
    spec: *const AstralPageSpec,
    buffer: *mut AstralWireBuffer,
) -> c_int {
    let (Some(buffer), Some(spec)) = (empty_buffer(buffer), unsafe { spec.as_ref() }) else {
        return 0;
    };

    let page = page_of(spec);
    with_state(|state| {
        let Some(navigator) = state.open_settings().cloned() else {
            return 0;
        };

        if !state.templates_ready
            || state.pages.len() >= MAX_PAGES
            || navigator.children.len() >= MAX_NAVIGATOR_CHILDREN
        {
            return 0;
        }

        let current = properties::current();

        let mut new_page = Page {
            first_id: FIRST_PAGE_ID + state.pages.len() as i32 * PAGE_ID_STRIDE,
            ..Page::default()
        };

        let mut builder = Builder {
            out: Out::batch(),
            page: &mut new_page,
            templates: &state.templates,
            properties: current,
        };

        let root = builder.clone_role(
            Role::Root,
            &[
                Change::drop(current.presentation),
                Change {
                    property: current.full_screen_back,
                    edit: Edit::Flag(true),
                },
                Change {
                    property: current.uikit_push,
                    edit: Edit::Flag(true),
                },
            ],
        );
        let phone = builder.clone_role(Role::Phone, &[]);
        let column = builder.clone_role(Role::Column, &[]);
        let container = builder.clone_role(Role::Container, &[]);
        let spacer = builder.clone_role(Role::Spacer, &[]);
        let hairline = builder.clone_role(Role::Hairline, &[]);
        let scroll = builder.clone_role(Role::Scroll, &[]);
        let list = builder.clone_role(Role::List, &[]);
        let content_start = builder.page.ids.len();
        let sections = builder.sections(&page);
        let content_end = builder.page.ids.len();
        let header_bar = builder.clone_role(Role::HeaderBar, &[]);
        let left = builder.clone_role(Role::HeaderLeft, &[]);
        let left_inner = builder.clone_role(Role::HeaderLeftInner, &[]);

        let left_pad = if state.header_has_pad {
            builder.clone_role(Role::HeaderLeftPad, &[])
        } else {
            0
        };

        let back = builder.clone_role(
            Role::Back,
            &[Change::text(current.accessibility_id, b"astral.back")],
        );
        let back_stack = builder.clone_role(Role::BackStack, &[]);
        let back_stack_inner = builder.clone_role(Role::BackStackInner, &[]);
        let back_icon = builder.clone_role(
            Role::BackIcon,
            &[Change::text(current.uri, b"res://ic_mana_arrow_large_left")],
        );
        let title_wrap = builder.clone_role(Role::TitleWrap, &[]);

        let title_inner = if state.title_has_inner {
            builder.clone_role(Role::TitleInner, &[])
        } else {
            0
        };

        let title = builder.clone_role(
            Role::Title,
            &[
                Change::text(current.accessibility_id, b"settings-astral-title"),
                Change::text(current.text, &page.title),
            ],
        );
        builder.children(root, &[phone]);
        builder.children(phone, &[column]);
        builder.children(column, &[container]);
        builder.children(container, &[spacer, hairline, scroll, header_bar]);
        builder.children(scroll, &[list]);
        builder.children(list, &sections);
        builder.children(header_bar, &[left, title_wrap]);
        builder.children(left, &[left_inner]);

        if left_pad != 0 {
            builder.children(left_inner, &[left_pad]);
            builder.children(left_pad, &[back]);
        } else {
            builder.children(left_inner, &[back]);
        }

        builder.children(back, &[back_stack]);
        builder.children(back_stack, &[back_stack_inner]);
        builder.children(back_stack_inner, &[back_icon]);

        if title_inner != 0 {
            builder.children(title_wrap, &[title_inner]);
            builder.children(title_inner, &[title]);
        } else {
            builder.children(title_wrap, &[title]);
        }

        let mut stack = navigator.children.clone();
        stack.push(root);
        builder.children(navigator.id, &stack);
        put_index(
            &mut builder.out,
            navigator.id,
            navigator.children.len() as i32,
        );
        let out = builder.out;

        if out.failed != 0 || new_page.ids.len() >= MAX_PAGE_NODES {
            out.discard();
            return 0;
        }

        new_page.list = list;
        new_page.content_start = content_start;
        new_page.content_end = content_end;
        new_page.previous_children = navigator.children.clone();
        new_page.previous_index = navigator.index;

        if let Some(live) = state.navigator(navigator.id) {
            live.index = live.children.len() as i32;
            live.children.push(root);
        }

        state.pages.push(new_page);
        c_int::from(out.finish(buffer))
    })
    .unwrap_or(0)
}

pub unsafe fn astral_page_refresh(
    spec: *const AstralPageSpec,
    buffer: *mut AstralWireBuffer,
) -> c_int {
    let (Some(buffer), Some(spec)) = (empty_buffer(buffer), unsafe { spec.as_ref() }) else {
        return 0;
    };

    let page = page_of(spec);
    with_state(|state| {
        let templates = state.templates.clone();

        let Some(current) = state.pages.last_mut() else {
            return 0;
        };

        let previous: Vec<i32> = current.ids[current.content_start..current.content_end].to_vec();
        let saved = current.ids.clone();
        let saved_built = core::mem::take(&mut current.built);
        current.reusable = saved_built
            .iter()
            .map(|built| BuiltSection {
                signature: built.signature.clone(),
                root: built.root,
                ids: built.ids.clone(),
            })
            .collect();
        let highest = saved.iter().copied().max().unwrap_or(0);
        current.ids = saved
            .iter()
            .enumerate()
            .filter(|(index, _)| *index < current.content_start || *index >= current.content_end)
            .map(|(_, id)| *id)
            .collect();
        current.next_id = highest + 1;
        let content_start = current.ids.len();
        let list = current.list;

        let mut builder = Builder {
            out: Out::batch(),
            page: current,
            templates: &templates,
            properties: properties::current(),
        };

        let sections = builder.sections(&page);
        builder.children(list, &sections);
        let kept: super::fast_map::HashSet<i32> =
            builder.page.ids[content_start..].iter().copied().collect();
        let stale: Vec<i32> = previous
            .into_iter()
            .filter(|id| !kept.contains(id))
            .collect();
        put_removal(&mut builder.out, &stale);
        let out = builder.out;
        current.reusable.clear();

        if out.failed != 0 || current.ids.len() >= MAX_PAGE_NODES {
            out.discard();
            current.ids = saved;
            current.built = saved_built;
            return 0;
        }

        current.content_start = content_start;
        current.content_end = current.ids.len();
        c_int::from(out.finish(buffer))
    })
    .unwrap_or(0)
}

pub unsafe fn astral_page_pop(buffer: *mut AstralWireBuffer) -> c_int {
    let Some(buffer) = empty_buffer(buffer) else {
        return 0;
    };

    with_state(|state| {
        let settings = state.settings_navigator;

        if state.pages.is_empty() || state.navigator(settings).is_none() {
            return 0;
        }

        let page = state.pages.pop().unwrap_or_default();
        let mut out = Out::batch();
        put_index(&mut out, settings, page.previous_index);
        put_children(&mut out, settings, &page.previous_children);
        put_removal(&mut out, &page.ids);

        if out.failed != 0 {
            out.discard();
            state.pages.push(page);
            return 0;
        }

        if let Some(navigator) = state.navigator(settings) {
            navigator.children = page.previous_children.clone();
            navigator.index = page.previous_index;
        }

        c_int::from(out.finish(buffer))
    })
    .unwrap_or(0)
}

pub fn astral_page_depth() -> c_int {
    with_state(|state| state.pages.len() as c_int).unwrap_or(0)
}

pub unsafe fn wire_rewrite_pages(
    bytes: *const u8,
    pointer: *const Span,
    count: usize,
    out: *mut Out,
    changed: *mut c_int,
    length: usize,
) {
    let (Some(out), Some(changed)) = (unsafe { out.as_mut() }, unsafe { changed.as_mut() }) else {
        return;
    };

    let batch = Batch {
        bytes,
        spans: spans_of(pointer, count),
    };

    let original = unsafe { core::slice::from_raw_parts(bytes, length) };
    let accessibility = properties::current().accessibility_id;
    with_state(|state| {
        track_navigators(state, &batch, out, changed, original);

        if state.category_active {
            let list = state.category_list;
            let removed = batch.spans.iter().any(|span| {
                span.op == Op::Remove
                    && (0..span.child_count)
                        .any(|position| child(batch_of(bytes, span), span, position) == list)
            });

            if removed {
                if *changed == 0 {
                    out.put(original);
                }

                let ids = state.category_ids.clone();
                put_removal(out, &ids);
                state.category_active = false;
                *changed = 1;
            }
        }

        if state.category_active {
            let list = state.category_list;

            if !unsafe { wire_child_list(bytes, batch.spans.as_ptr(), batch.spans.len(), list) }
                .is_null()
            {
                if *changed == 0 {
                    out.put(original);
                }

                put_list_with_astral(out, state, &batch, list);
                *changed = 1;
            }

            return;
        }

        for anchor in settings_category_anchors(&batch, accessibility) {
            let mut category = Out::default();

            if create_category(&mut category, state, &batch, anchor) && category.failed == 0 {
                capture_templates(state, &batch, anchor);

                if *changed == 0 {
                    out.put(original);
                }

                out.put(unsafe { core::slice::from_raw_parts(category.bytes, category.length) });
                *changed = 1;
                category.discard();
                break;
            }

            category.discard();
            state.category_active = false;
        }
    });
}

pub fn astral_page_template_status() -> *const c_char {
    let status = with_state(|state| {
        if state.templates_ready {
            "ready".to_string()
        } else {
            state.template_failure.clone()
        }
    })
    .unwrap_or_default();

    let Ok(mut stored) = STATUS.lock() else {
        return core::ptr::null();
    };

    let text = CString::new(status).unwrap_or_default();
    stored.insert(text).as_ptr()
}

pub fn astral_page_navigator_count() -> u32 {
    with_state(|state| state.navigators.len() as u32).unwrap_or(0)
}

#[cfg(test)]
mod tests;
