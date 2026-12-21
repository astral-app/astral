use serde::Deserialize;

const DAY_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

#[derive(Deserialize)]
pub struct Addon {
    pub id: String,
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
    pub sort: Option<Sort>,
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

fn ranked(addons: &[Addon], candidates: Vec<usize>, query: &str) -> Vec<usize> {
    let authors: Vec<String> = candidates
        .iter()
        .map(|&index| addons[index].authors.join(" "))
        .collect();
    let entries: Vec<astral_search_rank::Entry> = candidates
        .iter()
        .zip(&authors)
        .map(|(&index, authors)| astral_search_rank::Entry {
            name: &addons[index].name,
            id: &addons[index].id,
            description: &addons[index].description,
            authors,
            popularity: 0.0,
        })
        .collect();

    astral_search_rank::rank_scored(query, &entries, &|_| 0.0)
        .into_iter()
        .map(|position| candidates[position])
        .collect()
}

fn sorted(addons: &[Addon], mut found: Vec<usize>, sort: Sort) -> Vec<usize> {
    found.sort_by(|&a, &b| {
        let (a, b) = (&addons[a], &addons[b]);

        match sort {
            Sort::Name => by_name(a, b),
            sort => date_of(b, sort)
                .cmp(date_of(a, sort))
                .then_with(|| by_name(a, b)),
        }
    });

    found
}

pub fn list(addons: &[Addon], query: &Query) -> Vec<usize> {
    let candidates: Vec<usize> = addons
        .iter()
        .enumerate()
        .filter(|(_, addon)| query.kinds.contains(&addon.kind))
        .filter(|(_, addon)| {
            query
                .filters
                .iter()
                .all(|filter| matches(addon, filter, query.now))
        })
        .map(|(index, _)| index)
        .collect();
    let text = query.q.as_deref().map(str::trim).unwrap_or_default();

    if text.is_empty() {
        return sorted(addons, candidates, query.sort.unwrap_or_default());
    }

    let found = ranked(addons, candidates, text);

    match query.sort {
        Some(sort) => sorted(addons, found, sort),
        None => found,
    }
}
