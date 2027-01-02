use super::{
    CStr, DefaultHasher, Hash, Hasher, ROW_SEGMENTED, c_char, c_int, empty, hero, pictures,
};

const ROW_SEGMENT: c_int = 10;
const MAX_TOOL_BUTTONS: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Root,
    Phone,
    Column,
    Container,
    Spacer,
    Hairline,
    Scroll,
    List,
    HeaderBar,
    HeaderLeft,
    HeaderLeftInner,
    HeaderLeftPad,
    Back,
    BackStack,
    BackStackInner,
    BackIcon,
    TitleWrap,
    TitleInner,
    Title,
    Group,
    GroupHeader,
    Card,
    Row,
    RowContent,
    RowIcon,
    RowTitle,
    RowTrailing,
    RowChevron,
    Separator,
    SeparatorLine,
}

pub(super) const ROLE_COUNT: usize = Role::SeparatorLine as usize + 1;

#[repr(C)]
pub struct AstralRowSpec {
    pub key: *const c_char,
    pub title: *const c_char,
    pub subtitle: *const c_char,
    pub detail: *const c_char,
    pub icon: *const c_char,
    pub kind: c_int,
    pub on: c_int,
    pub steps: i32,
    pub position: i32,
    pub button_key: *const c_char,
    pub button_title: *const c_char,
    pub button_destructive: c_int,
    /// A picture shown in place of the button's title, which then only names it.
    pub button_picture: *const c_char,
}

#[repr(C)]
pub struct AstralSectionSpec {
    pub title: *const c_char,
    pub rows: *const AstralRowSpec,
    pub count: usize,
}

#[repr(C)]
pub struct AstralChipSpec {
    pub key: *const c_char,
    pub title: *const c_char,
    pub selected: c_int,
}

#[repr(C)]
pub struct AstralToolButtonSpec {
    pub key: *const c_char,
    pub icon: *const c_char,
}

#[repr(C)]
pub struct AstralToolbarSpec {
    pub chips: *const AstralChipSpec,
    pub chip_count: usize,
    pub buttons: *const AstralToolButtonSpec,
    pub button_count: usize,
    pub search_key: *const c_char,
    pub search_placeholder: *const c_char,
    pub search_value: *const c_char,
}

#[repr(C)]
pub struct AstralCardSpec {
    pub key: *const c_char,
    pub title: *const c_char,
    pub authors: *const c_char,
    pub description: *const c_char,
    pub version: *const c_char,
    pub icon: *const c_char,
    pub error: *const c_char,
    pub avatars: [*const c_char; 3],
    pub avatar_count: usize,
    pub has_settings: c_int,
    pub on: c_int,
    pub failed: c_int,
    pub action: *const c_char,
    pub action_primary: c_int,
    /// A picture shown in place of the action's text, with the key it reports.
    pub action_picture: *const c_char,
    pub action_key: *const c_char,
    pub preview: *const c_char,
    /// Shows the ••• button next to the action, which cards with a switch always have.
    pub menu: c_int,
    pub locked: c_int,
    pub group: *const c_char,
    /// A tag after the title, such as Library.
    pub tag: *const c_char,
    /// 0 muted, 1 brand, 2 a red "new" pill.
    pub tag_variant: c_int,
    /// A brand tag before the version, such as Unsigned for a development copy.
    pub badge: *const c_char,
    /// Whether a tap beside the buttons opens the card, reported as `astral.row.open.<key>`.
    pub opens: c_int,
}

#[repr(C)]
pub struct AstralTileSpec {
    pub key: *const c_char,
    pub title: *const c_char,
    pub icon: *const c_char,
}

#[repr(C)]
pub struct AstralPictureSpec {
    pub key: *const c_char,
    pub source: *const c_char,
    pub title: *const c_char,
    /// The fill of a picture without a source.
    pub color: u32,
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
pub struct AstralPageSpec {
    pub title: *const c_char,
    pub sections: *const AstralSectionSpec,
    pub count: usize,
    pub toolbar: *const AstralToolbarSpec,
    pub cards: *const AstralCardSpec,
    pub card_count: usize,
    pub hero_title: *const c_char,
    pub hero_caption: *const c_char,
    pub hero_icon: *const c_char,
    pub hero_tone: *const c_char,
    pub tiles: *const AstralTileSpec,
    pub tile_count: usize,
    pub empty_icon: *const c_char,
    pub empty_title: *const c_char,
    pub empty_body: *const c_char,
    pub empty_button_key: *const c_char,
    pub empty_button_title: *const c_char,
    pub empty_brand: c_int,
    /// A plugin page's header: icon, name, version, authors and description.
    pub header: *const AstralCardSpec,
    pub pictures: *const AstralPictureSpec,
    pub picture_count: usize,
}

pub(super) fn text(pointer: *const c_char) -> Option<Vec<u8>> {
    (!pointer.is_null()).then(|| unsafe { CStr::from_ptr(pointer) }.to_bytes().to_vec())
}

pub(super) fn text_or_empty(pointer: *const c_char) -> Vec<u8> {
    text(pointer).unwrap_or_default()
}

pub(super) fn list<'a, T>(pointer: *const T, count: usize) -> &'a [T] {
    if pointer.is_null() || count == 0 {
        &[]
    } else {
        unsafe { core::slice::from_raw_parts(pointer, count) }
    }
}

#[derive(Hash)]
pub(super) struct Row {
    pub(super) key: Vec<u8>,
    pub(super) title: Vec<u8>,
    pub(super) subtitle: Vec<u8>,
    pub(super) detail: Vec<u8>,
    pub(super) icon: Option<Vec<u8>>,
    pub(super) kind: c_int,
    pub(super) on: bool,
    pub(super) steps: i32,
    pub(super) position: i32,
    pub(super) button: Option<RowButton>,
}

#[derive(Hash)]
pub(super) struct RowButton {
    pub(super) key: Vec<u8>,
    pub(super) title: Vec<u8>,
    pub(super) destructive: bool,
    pub(super) picture: Option<Vec<u8>>,
}

#[derive(Hash)]
pub(super) struct Section {
    pub(super) title: Vec<u8>,
    pub(super) rows: Vec<Row>,
}

#[derive(Hash)]
pub(super) struct Chip {
    pub(super) key: Vec<u8>,
    pub(super) title: Vec<u8>,
    pub(super) selected: bool,
}

#[derive(Hash)]
pub(super) struct Search {
    pub(super) key: Vec<u8>,
    pub(super) placeholder: Vec<u8>,
    pub(super) value: Vec<u8>,
}

#[derive(Hash)]
pub(super) struct Toolbar {
    pub(super) chips: Vec<Chip>,
    pub(super) buttons: Vec<(Vec<u8>, Vec<u8>)>,
    pub(super) search: Option<Search>,
}

pub(super) fn signature(kind: &str, value: &impl Hash) -> String {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);

    format!("{kind} {:016x}", hasher.finish())
}

impl Toolbar {
    pub(super) fn controls_signature(&self) -> String {
        let search = self
            .search
            .as_ref()
            .map(|search| (&search.key, &search.placeholder));

        signature("controls", &(search, &self.buttons, &self.chips))
    }

    pub(super) fn has_controls(&self) -> bool {
        self.search.is_some() || !self.buttons.is_empty()
    }
}

#[derive(Hash)]
pub(super) struct Card {
    pub(super) key: Vec<u8>,
    pub(super) title: Vec<u8>,
    pub(super) authors: Vec<u8>,
    pub(super) description: Vec<u8>,
    pub(super) version: Vec<u8>,
    pub(super) icon: Option<Vec<u8>>,
    pub(super) error: Vec<u8>,
    pub(super) avatars: Vec<Vec<u8>>,
    pub(super) has_settings: bool,
    pub(super) action: Option<Vec<u8>>,
    pub(super) action_primary: bool,
    pub(super) action_picture: Option<(Vec<u8>, Vec<u8>)>,
    pub(super) preview: Option<Vec<u8>>,
    pub(super) menu: bool,
    pub(super) on: bool,
    pub(super) failed: bool,
    pub(super) locked: bool,
    pub(super) group: Vec<u8>,
    pub(super) tag: Vec<u8>,
    pub(super) tag_variant: TagVariant,
    pub(super) badge: Vec<u8>,
    pub(super) opens: bool,
}

/// Unbound's addon tag variants: a muted label, a brand-coloured label, or a red pill with a white label.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) enum TagVariant {
    Muted,
    Brand,
    New,
}

impl TagVariant {
    pub(super) const fn of(value: c_int) -> Self {
        match value {
            1 => Self::Brand,
            2 => Self::New,
            _ => Self::Muted,
        }
    }
}

pub(super) struct PageSpec {
    pub(super) title: Vec<u8>,
    pub(super) hero: Option<hero::Hero>,
    pub(super) tiles: Vec<hero::Tile>,
    pub(super) sections: Vec<Section>,
    pub(super) toolbar: Option<Toolbar>,
    pub(super) cards: Vec<Card>,
    pub(super) empty: Option<empty::Empty>,
    pub(super) header: Option<Card>,
    pub(super) pictures: Vec<pictures::Picture>,
}

pub(super) const PLAIN_SEPARATOR: [f32; 4] = [12.0, 0.0, 0.0, 0.0];

impl Row {
    pub(super) fn has_icon(&self) -> bool {
        self.icon.as_ref().is_none_or(|icon| !icon.is_empty())
    }
}

pub(super) fn shown_rows(rows: &[Row]) -> Vec<(&Row, Vec<Chip>)> {
    let mut shown: Vec<(&Row, Vec<Chip>)> = Vec::with_capacity(rows.len());

    for row in rows {
        match shown.last_mut() {
            Some((header, segments)) if row.kind == ROW_SEGMENT && header.kind == ROW_SEGMENTED => {
                segments.push(Chip {
                    key: row.key.clone(),
                    title: row.title.clone(),
                    selected: row.on,
                });
            }
            _ if row.kind == ROW_SEGMENT => {}
            _ => shown.push((row, Vec::new())),
        }
    }

    shown
}

pub(super) fn row_of(spec: &AstralRowSpec) -> Row {
    Row {
        key: text_or_empty(spec.key),
        title: text_or_empty(spec.title),
        subtitle: text_or_empty(spec.subtitle),
        detail: text_or_empty(spec.detail),
        icon: text(spec.icon),
        kind: spec.kind,
        on: spec.on != 0,
        steps: spec.steps,
        position: spec.position,
        button: text(spec.button_key)
            .zip(text(spec.button_title))
            .map(|(key, title)| RowButton {
                key,
                title,
                destructive: spec.button_destructive != 0,
                picture: text(spec.button_picture),
            }),
    }
}

pub(super) fn page_of(spec: &AstralPageSpec) -> PageSpec {
    let toolbar = unsafe { spec.toolbar.as_ref() }.map(|toolbar| Toolbar {
        chips: list(toolbar.chips, toolbar.chip_count)
            .iter()
            .map(|chip| Chip {
                key: text_or_empty(chip.key),
                title: text_or_empty(chip.title),
                selected: chip.selected != 0,
            })
            .collect(),
        buttons: list(toolbar.buttons, toolbar.button_count)
            .iter()
            .take(MAX_TOOL_BUTTONS)
            .map(|button| (text_or_empty(button.key), text_or_empty(button.icon)))
            .collect(),
        search: text(toolbar.search_key).map(|key| Search {
            key,
            placeholder: text_or_empty(toolbar.search_placeholder),
            value: text_or_empty(toolbar.search_value),
        }),
    });

    PageSpec {
        title: text_or_empty(spec.title),
        hero: hero::hero_of(spec),
        tiles: hero::tiles_of(spec),
        pictures: pictures::pictures_of(spec),
        empty: empty::empty_of(spec),
        sections: list(spec.sections, spec.count)
            .iter()
            .map(|section| Section {
                title: text_or_empty(section.title),
                rows: list(section.rows, section.count)
                    .iter()
                    .map(row_of)
                    .collect(),
            })
            .collect(),
        toolbar,
        cards: list(spec.cards, spec.card_count)
            .iter()
            .map(card_of)
            .collect(),
        header: unsafe { spec.header.as_ref() }.map(card_of),
    }
}

pub(super) fn card_of(card: &AstralCardSpec) -> Card {
    Card {
        key: text_or_empty(card.key),
        title: text_or_empty(card.title),
        authors: text_or_empty(card.authors),
        description: text_or_empty(card.description),
        version: text_or_empty(card.version),
        icon: text(card.icon),
        error: text_or_empty(card.error),
        avatars: card.avatars[..card.avatar_count.min(3)]
            .iter()
            .map(|avatar| text_or_empty(*avatar))
            .collect(),
        has_settings: card.has_settings != 0,
        action: text(card.action),
        action_primary: card.action_primary != 0,
        action_picture: text(card.action_key).zip(text(card.action_picture)),
        preview: text(card.preview),
        menu: card.menu != 0,
        on: card.on != 0,
        failed: card.failed != 0,
        locked: card.locked != 0,
        group: text_or_empty(card.group),
        tag: text_or_empty(card.tag),
        tag_variant: TagVariant::of(card.tag_variant),
        badge: text_or_empty(card.badge),
        opens: card.opens != 0,
    }
}
