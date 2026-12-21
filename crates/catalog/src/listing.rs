use serde::Deserialize;

const DAY_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

#[derive(Deserialize)]
pub struct Addon {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub authors: Vec<String>,
    pub tags: Vec<String>,
    pub updated: Option<String>,
    pub created: Option<String>,
    pub updated_ms: Option<f64>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Field {
    Tag,
    Author,
    Updated,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Operator {
    Any,
    All,
    None,
}

#[derive(Deserialize)]
pub struct Filter {
    pub field: Field,
    pub operator: Operator,
    pub values: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Updated,
    Created,
    Name,
}

#[derive(Deserialize)]
pub struct Query {
    pub kinds: Vec<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub sort: Sort,
    #[serde(default)]
    pub filters: Vec<Filter>,
    pub now: f64,
}

fn values_of(addon: &Addon, field: Field) -> &[String] {
    match field {
        Field::Tag => &addon.tags,
        Field::Author | Field::Updated => &addon.authors,
    }
}

fn updated_within(addon: &Addon, filter: &Filter, now: f64) -> bool {
    let days = filter
        .values
        .first()
        .and_then(|days| days.parse::<f64>().ok())
        .unwrap_or(0.0);

    addon
        .updated_ms
        .is_some_and(|updated| now - updated <= days * DAY_MS)
}

pub fn matches(addon: &Addon, filter: &Filter, now: f64) -> bool {
    if filter.field == Field::Updated {
        let within = updated_within(addon, filter, now);
        return if filter.operator == Operator::None {
            !within
        } else {
            within
        };
    }

    let have = values_of(addon, filter.field);
    let hits = filter
        .values
        .iter()
        .filter(|value| have.contains(value))
        .count();

    match filter.operator {
        Operator::All => hits == filter.values.len(),
        Operator::None => hits == 0,
        Operator::Any => hits > 0,
    }
}

fn mentions(addon: &Addon, needle: &str) -> bool {
    let haystack = format!(
        "{} {} {}",
        addon.name,
        addon.description,
        addon.authors.join(" ")
    )
    .to_lowercase();

    haystack.contains(needle)
}

fn by_name(a: &Addon, b: &Addon) -> core::cmp::Ordering {
    a.name
        .to_lowercase()
        .cmp(&b.name.to_lowercase())
        .then_with(|| a.name.cmp(&b.name))
}

fn date_of(addon: &Addon, sort: Sort) -> &str {
    match sort {
        Sort::Created => addon.created.as_deref(),
        Sort::Updated | Sort::Name => addon.updated.as_deref(),
    }
    .unwrap_or_default()
}

pub fn list(addons: &[Addon], query: &Query) -> Vec<usize> {
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|needle| !needle.is_empty())
        .map(str::to_lowercase);

    let mut found: Vec<usize> = addons
        .iter()
        .enumerate()
        .filter(|(_, addon)| query.kinds.contains(&addon.kind))
        .filter(|(_, addon)| {
            query
                .filters
                .iter()
                .all(|filter| matches(addon, filter, query.now))
        })
        .filter(|(_, addon)| needle.as_deref().is_none_or(|needle| mentions(addon, needle)))
        .map(|(index, _)| index)
        .collect();

    found.sort_by(|&a, &b| {
        let (a, b) = (&addons[a], &addons[b]);

        match query.sort {
            Sort::Name => by_name(a, b),
            sort => date_of(b, sort)
                .cmp(date_of(a, sort))
                .then_with(|| by_name(a, b)),
        }
    });

    found
}
