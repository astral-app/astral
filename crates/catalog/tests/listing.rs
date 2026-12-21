use astral_catalog::listing::{Addon, Query, list};

fn addon(kind: &str, name: &str, authors: &[&str], tags: &[&str], updated: &str, updated_ms: f64) -> Addon {
    Addon {
        id: name.to_lowercase(),
        kind: kind.into(),
        name: name.into(),
        description: format!("{name} does things"),
        authors: authors.iter().map(|&author| author.into()).collect(),
        tags: tags.iter().map(|&tag| tag.into()).collect(),
        updated: Some(updated.into()),
        created: Some(updated.into()),
        updated_ms: Some(updated_ms),
    }
}

fn query(json: &str) -> Query {
    serde_json::from_str(json).expect("query")
}

fn pool() -> Vec<Addon> {
    vec![
        addon("plugin", "Zebra", &["adrian"], &["Media", "Web"], "2026-12-20", 1_000.0),
        addon("plugin", "apple", &["mario"], &["Media"], "2026-12-01", 0.0),
        addon("theme", "Night", &["adrian"], &["Theme"], "2026-12-21", 2_000.0),
        addon("plugin", "Mango", &["adrian", "mario"], &["Web"], "2026-11-01", -100.0 * 86_400_000.0),
    ]
}

#[test]
fn keeps_the_tab_and_sorts_by_update() {
    let found = list(&pool(), &query(r#"{"kinds":["plugin"],"now":2000}"#));
    assert_eq!(found, vec![0, 1, 3]);
}

#[test]
fn sorts_by_name_ignoring_case() {
    let found = list(&pool(), &query(r#"{"kinds":["plugin"],"sort":"name","now":0}"#));
    assert_eq!(found, vec![1, 3, 0]);
}

#[test]
fn searches_with_core_ranking() {
    let addons = pool();
    assert_eq!(list(&addons, &query(r#"{"kinds":["plugin"],"q":"  MARIO ","now":0}"#)), vec![1, 3]);
    assert_eq!(list(&addons, &query(r#"{"kinds":["plugin"],"q":"zebras","now":0}"#)), vec![0]);
    assert_eq!(list(&addons, &query(r#"{"kinds":["plugin"],"q":"mango thing","now":0}"#)), vec![3]);
}

#[test]
fn an_explicit_sort_reorders_search_results() {
    let addons = pool();
    let by_name = r#"{"kinds":["plugin"],"q":"does","sort":"name","now":0}"#;
    assert_eq!(list(&addons, &query(by_name)), vec![1, 3, 0]);
}

#[test]
fn applies_tag_author_and_updated_filters() {
    let addons = pool();
    let all = r#"{"kinds":["plugin"],"now":2000,"filters":[{"field":"tag","operator":"all","values":["Media","Web"]}]}"#;
    assert_eq!(list(&addons, &query(all)), vec![0]);
    let none = r#"{"kinds":["plugin"],"now":2000,"filters":[{"field":"author","operator":"none","values":["mario"]}]}"#;
    assert_eq!(list(&addons, &query(none)), vec![0]);
    let recent = r#"{"kinds":["plugin"],"now":2000,"filters":[{"field":"updated","operator":"any","values":["30"]}]}"#;
    assert_eq!(list(&addons, &query(recent)), vec![0, 1]);
    let stale = r#"{"kinds":["plugin"],"now":2000,"filters":[{"field":"updated","operator":"none","values":["30"]}]}"#;
    assert_eq!(list(&addons, &query(stale)), vec![3]);
}
