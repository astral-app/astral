use astral_core::lua::host::arrange::arranged;

fn ids(items: &[(&str, bool)]) -> Vec<String> {
    items.iter().map(|(name, _)| (*name).to_owned()).collect()
}

fn arrange(items: &[(&'static str, bool)], order: &[&str]) -> Vec<String> {
    let order: Vec<String> = order.iter().map(|id| (*id).to_owned()).collect();
    let arranged = arranged(items.to_vec(), &order, |(name, ranked)| {
        ranked.then(|| (*name).to_owned())
    });
    ids(&arranged)
}

#[test]
fn arranged_items_follow_the_saved_order() {
    assert_eq!(
        arrange(&[("a", true), ("b", true), ("c", true)], &["c", "a", "b"]),
        ["c", "a", "b"]
    );
}

#[test]
fn items_without_an_arrangement_key_keep_their_place() {
    assert_eq!(
        arrange(
            &[("plain", false), ("a", true), ("other", false), ("b", true)],
            &["b", "a"]
        ),
        ["plain", "b", "other", "a"]
    );
}

#[test]
fn items_the_order_does_not_name_go_last_in_their_natural_order() {
    assert_eq!(
        arrange(
            &[("new", true), ("a", true), ("later", true), ("b", true)],
            &["b", "a"]
        ),
        ["b", "a", "new", "later"]
    );
}

#[test]
fn an_empty_order_changes_nothing() {
    assert_eq!(
        arrange(&[("a", true), ("plain", false), ("b", true)], &[]),
        ["a", "plain", "b"]
    );
}
