use std::fmt::Debug;

use astral_yoga::*;

use super::{almost_equal, intrinsic_size_measure, text_context};

const INDENT: usize = 2;
const COLUMN: &str = " | ";
const NO_PROPERTIES: &str = "-";

const ALIGNS: [Align; 11] = [
    Align::Auto,
    Align::FlexStart,
    Align::Center,
    Align::FlexEnd,
    Align::Stretch,
    Align::Baseline,
    Align::SpaceBetween,
    Align::SpaceAround,
    Align::SpaceEvenly,
    Align::Start,
    Align::End,
];

const BOX_SIZINGS: [BoxSizing; 2] = [BoxSizing::BorderBox, BoxSizing::ContentBox];
const DISPLAYS: [Display; 3] = [Display::Flex, Display::None, Display::Contents];

const EDGES: [Edge; 9] = [
    Edge::Left,
    Edge::Top,
    Edge::Right,
    Edge::Bottom,
    Edge::Start,
    Edge::End,
    Edge::Horizontal,
    Edge::Vertical,
    Edge::All,
];

const FLEX_DIRECTIONS: [FlexDirection; 4] = [
    FlexDirection::Column,
    FlexDirection::ColumnReverse,
    FlexDirection::Row,
    FlexDirection::RowReverse,
];

const GUTTERS: [Gutter; 3] = [Gutter::Column, Gutter::Row, Gutter::All];

const JUSTIFIES: [Justify; 10] = [
    Justify::Auto,
    Justify::FlexStart,
    Justify::Center,
    Justify::FlexEnd,
    Justify::SpaceBetween,
    Justify::SpaceAround,
    Justify::SpaceEvenly,
    Justify::Stretch,
    Justify::Start,
    Justify::End,
];

const OVERFLOWS: [Overflow; 4] = [
    Overflow::Visible,
    Overflow::Hidden,
    Overflow::Scroll,
    Overflow::Clip,
];

const POSITION_TYPES: [PositionType; 3] = [
    PositionType::Static,
    PositionType::Relative,
    PositionType::Absolute,
];

const WRAPS: [Wrap; 3] = [Wrap::NoWrap, Wrap::Wrap, Wrap::WrapReverse];

const FEATURES: [ExperimentalFeature; 2] = [
    ExperimentalFeature::WebFlexBasis,
    ExperimentalFeature::FixFlexBasisFitContent,
];

const ERRATA: [(&str, Errata); 4] = [
    ("none", Errata::NONE),
    ("stretch_flex_basis", Errata::STRETCH_FLEX_BASIS),
    (
        "min_size_undefined_instead_of_auto",
        Errata::MIN_SIZE_UNDEFINED_INSTEAD_OF_AUTO,
    ),
    (
        "flex_first_pass_uses_running_totals",
        Errata::FLEX_FIRST_PASS_USES_RUNNING_TOTALS,
    ),
];

pub type Sides = [f32; 4];

pub struct Case {
    pub name: &'static str,
    options: Vec<&'static str>,
    nodes: Vec<Row>,
}

struct Row {
    line: usize,
    depth: usize,
    properties: &'static str,
    boxes: [Sides; 2],
}

#[derive(Clone, Copy)]
enum Amount {
    Points(f32),
    Percent(f32),
    Word(&'static str),
}

fn amount(value: &'static str) -> Amount {
    if let Some(Ok(percent)) = value.strip_suffix('%').map(str::parse) {
        return Amount::Percent(percent);
    }

    value.parse().map_or(Amount::Word(value), Amount::Points)
}

fn named<T: Copy + Debug>(values: &[T], word: &str) -> T {
    let joined = word.replace('_', "");

    *values
        .iter()
        .find(|value| format!("{value:?}").eq_ignore_ascii_case(&joined))
        .unwrap_or_else(|| panic!("{word} is none of {values:?}"))
}

fn set_word(node: NodeRef, name: &str, word: &'static str) {
    match name {
        "align_content" => node_style_set_align_content(node, named(&ALIGNS, word)),
        "align_items" => node_style_set_align_items(node, named(&ALIGNS, word)),
        "align_self" => node_style_set_align_self(node, named(&ALIGNS, word)),
        "box_sizing" => node_style_set_box_sizing(node, named(&BOX_SIZINGS, word)),
        "display" => node_style_set_display(node, named(&DISPLAYS, word)),
        "flex_direction" => node_style_set_flex_direction(node, named(&FLEX_DIRECTIONS, word)),
        "flex_wrap" => node_style_set_flex_wrap(node, named(&WRAPS, word)),
        "justify_content" => node_style_set_justify_content(node, named(&JUSTIFIES, word)),
        "overflow" => node_style_set_overflow(node, named(&OVERFLOWS, word)),
        "position_type" => node_style_set_position_type(node, named(&POSITION_TYPES, word)),
        _ => panic!("{name}={word} is unknown"),
    }
}

fn set_size(node: NodeRef, name: &str, amount: Amount) {
    use Amount::{Percent, Points, Word};

    match (name, amount) {
        ("width", Points(value)) => node_style_set_width(node, value),
        ("width", Percent(value)) => node_style_set_width_percent(node, value),
        ("width", Word("auto")) => node_style_set_width_auto(node),
        ("width", Word("max_content")) => node_style_set_width_max_content(node),
        ("width", Word("fit_content")) => node_style_set_width_fit_content(node),
        ("width", Word("stretch")) => node_style_set_width_stretch(node),
        ("height", Points(value)) => node_style_set_height(node, value),
        ("height", Percent(value)) => node_style_set_height_percent(node, value),
        ("height", Word("auto")) => node_style_set_height_auto(node),
        ("height", Word("max_content")) => node_style_set_height_max_content(node),
        ("height", Word("fit_content")) => node_style_set_height_fit_content(node),
        ("height", Word("stretch")) => node_style_set_height_stretch(node),
        ("min_width", Points(value)) => node_style_set_min_width(node, value),
        ("min_width", Percent(value)) => node_style_set_min_width_percent(node, value),
        ("min_height", Points(value)) => node_style_set_min_height(node, value),
        ("min_height", Percent(value)) => node_style_set_min_height_percent(node, value),
        ("max_width", Points(value)) => node_style_set_max_width(node, value),
        ("max_width", Percent(value)) => node_style_set_max_width_percent(node, value),
        ("max_height", Points(value)) => node_style_set_max_height(node, value),
        ("max_height", Percent(value)) => node_style_set_max_height_percent(node, value),
        ("flex_basis", Points(value)) => node_style_set_flex_basis(node, value),
        ("flex_basis", Percent(value)) => node_style_set_flex_basis_percent(node, value),
        ("flex_basis", Word("auto")) => node_style_set_flex_basis_auto(node),
        ("flex_basis", Word("max_content")) => node_style_set_flex_basis_max_content(node),
        ("flex_basis", Word("fit_content")) => node_style_set_flex_basis_fit_content(node),
        ("flex_basis", Word("stretch")) => node_style_set_flex_basis_stretch(node),
        ("flex_grow", Points(value)) => node_style_set_flex_grow(node, value),
        ("flex_shrink", Points(value)) => node_style_set_flex_shrink(node, value),
        ("aspect_ratio", Points(value)) => node_style_set_aspect_ratio(node, value),
        ("order", Points(value)) => node_style_set_order(node, value as i32),
        (_, Word(word)) => set_word(node, name, word),
        _ => panic!("{name} takes no number"),
    }
}

fn set_side(node: NodeRef, name: &str, place: &str, amount: Amount) {
    use Amount::{Percent, Points, Word};

    let edge = || named(&EDGES, place);
    let gutter = || named(&GUTTERS, place);

    match (name, amount) {
        ("position", Points(value)) => node_style_set_position(node, edge(), value),
        ("position", Percent(value)) => node_style_set_position_percent(node, edge(), value),
        ("position", Word("auto")) => node_style_set_position_auto(node, edge()),
        ("margin", Points(value)) => node_style_set_margin(node, edge(), value),
        ("margin", Percent(value)) => node_style_set_margin_percent(node, edge(), value),
        ("margin", Word("auto")) => node_style_set_margin_auto(node, edge()),
        ("padding", Points(value)) => node_style_set_padding(node, edge(), value),
        ("padding", Percent(value)) => node_style_set_padding_percent(node, edge(), value),
        ("border", Points(value)) => node_style_set_border(node, edge(), value),
        ("gap", Points(value)) => node_style_set_gap(node, gutter(), value),
        ("gap", Percent(value)) => node_style_set_gap_percent(node, gutter(), value),
        _ => panic!("{name}.{place} is unknown"),
    }
}

fn set_text(node: NodeRef, text: &'static str) {
    node_set_context(node, text_context(text));
    node_set_measure_func(node, Some(intrinsic_size_measure));
}

fn style(node: NodeRef, properties: &'static str) {
    if properties == NO_PROPERTIES {
        return;
    }

    let (words, text) = match properties.split_once("text=\"") {
        Some((words, text)) => (words, text.strip_suffix('"')),
        None => (properties, None),
    };

    for property in words.split_whitespace() {
        let (name, value) = property
            .split_once('=')
            .unwrap_or_else(|| panic!("{property} has no value"));

        match name.split_once('.') {
            Some((name, place)) => set_side(node, name, place, amount(value)),
            None => set_size(node, name, amount(value)),
        }
    }

    if let Some(text) = text {
        set_text(node, text);
    }
}

fn sides(text: &str) -> Sides {
    let values: Vec<f32> = text
        .split(' ')
        .map(|value| value.parse().expect("a side is a number"))
        .collect();

    values.try_into().expect("a box has four sides")
}

fn row(line: usize, text: &'static str) -> Row {
    let content = text.trim_start();
    let mut columns = content.rsplitn(3, COLUMN);
    let right_to_left = sides(columns.next().expect("the right-to-left box"));
    let left_to_right = sides(columns.next().expect("the left-to-right box"));

    Row {
        line,
        depth: (text.len() - content.len()) / INDENT,
        properties: columns.next().expect("the node's properties"),
        boxes: [left_to_right, right_to_left],
    }
}

pub fn read(table: &'static str) -> Vec<Case> {
    let mut cases: Vec<Case> = Vec::new();

    for (index, line) in table.lines().enumerate().skip(1) {
        if let Some(heading) = line.strip_prefix("case ") {
            let mut words = heading.split(' ');
            cases.push(Case {
                name: words.next().expect("a case has a name"),
                options: words.collect(),
                nodes: Vec::new(),
            });
        } else if !line.is_empty() {
            let case = cases.last_mut().expect("a node belongs to a case");
            case.nodes.push(row(index + 1, line));
        }
    }

    cases
}

pub fn heading(cases: &[Case]) -> String {
    let boxes: usize = cases.iter().map(|case| case.nodes.len() * 2).sum();

    format!("{} cases, {boxes} boxes", cases.len())
}

fn configure(config: ConfigRef, option: &str) {
    match option.split_once('=') {
        Some(("errata", word)) => {
            let (_, errata) = ERRATA
                .iter()
                .find(|(name, _)| *name == word)
                .unwrap_or_else(|| panic!("{word} is no errata"));
            config_set_errata(config, *errata);
        }
        Some(("feature", word)) => {
            config_set_experimental_feature_enabled(config, named(&FEATURES, word), true);
        }
        _ => panic!("{option} is unknown"),
    }
}

impl Case {
    fn build(&self, config: ConfigRef) -> Vec<NodeRef> {
        let mut path: Vec<NodeRef> = Vec::new();
        let mut children = vec![0; self.nodes.len() + 1];
        let mut built = Vec::new();

        for row in &self.nodes {
            let node = node_new_with_config(config);
            style(node, row.properties);
            path.truncate(row.depth);

            if let Some(parent) = path.last() {
                node_insert_child(*parent, node, children[row.depth]);
                children[row.depth] += 1;
            }

            children[row.depth + 1] = 0;
            path.push(node);
            built.push(node);
        }

        built
    }

    /// Lays the case out both ways and names every side that differs, with its line in the table.
    pub fn differences(&self) -> Vec<String> {
        let config = config_new();
        self.options
            .iter()
            .for_each(|option| configure(config, option));
        let nodes = self.build(config);
        let mut found = Vec::new();

        for (way, direction) in [Direction::Ltr, Direction::Rtl].into_iter().enumerate() {
            node_calculate_layout(nodes[0], UNDEFINED, UNDEFINED, direction);

            for (node, row) in nodes.iter().zip(&self.nodes) {
                let actual = [
                    ("left", node_layout_get_left(*node)),
                    ("top", node_layout_get_top(*node)),
                    ("width", node_layout_get_width(*node)),
                    ("height", node_layout_get_height(*node)),
                ];

                for ((side, actual), expected) in actual.into_iter().zip(row.boxes[way]) {
                    if !almost_equal(expected, actual) {
                        found.push(format!(
                            "{} line {}, {direction:?}: {side} is {actual}, not {expected}",
                            self.name, row.line
                        ));
                    }
                }
            }
        }

        node_free_recursive(nodes[0]);
        config_free(config);

        found
    }
}
