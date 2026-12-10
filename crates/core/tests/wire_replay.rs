use astral_core::wire::replay::replay;

const DUMP: &str = concat!(
    "{\"properties\":[\"text\",\"background\",\"borderColor\",\"spans\"]}\n",
    "{\"v\":1,\"ops\":[[1,1,\"view\",[[1,4,4281414456]]],[1,2,\"text\",[[0,6,{\"n\":10,\"h\":\"00\"}]]],[1,3,\"view\",[[2,3,-1]]],[3,1,[2,3]],[5,1]]}\n",
    "{\"v\":1,\"ops\":[[10,1,[[0,1,[]]]],[2,3,[[1,0,null]]],[4,[2]]]}\n",
);

#[test]
fn replays_creates_children_and_props() {
    let first = replay(DUMP, 1);
    assert_eq!(first["batches"], 2);
    let tree = &first["tree"];
    assert_eq!(tree["kind"], "view");
    assert_eq!(tree["props"]["background"], "#313338ff");
    assert_eq!(
        tree["children"][0]["props"]["text"],
        "\u{2592}\u{2592}\u{2592}\u{2592}\u{2592}"
    );
    assert_eq!(tree["children"][1]["props"]["borderColor"], "#ffffffff");
}

#[test]
fn replays_child_edits_and_removals() {
    let tree = &replay(DUMP, 2)["tree"];
    let children = tree["children"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0]["id"], 3);
}

#[test]
fn diffs_two_points_of_a_dump() {
    let result = astral_core::wire::replay::diff(DUMP, 1, DUMP, 2);
    let changes: Vec<(String, String)> = result["differences"]
        .as_array()
        .unwrap()
        .iter()
        .map(|difference| {
            (
                difference["change"].as_str().unwrap().to_owned(),
                difference["path"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        changes,
        vec![("removed".to_owned(), "view#0 > text#0".to_owned())]
    );
}
