use astral_site::mdx::{Hast, compile, to_hast};
use astral_site::outline::outline;

fn first(source: &str) -> Hast {
    to_hast(source).expect("compiles").remove(0)
}

fn texts(nodes: &[Hast]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Hast::Text(value) => value.clone(),
            Hast::Element { children, .. } | Hast::Jsx { children, .. } => texts(children),
            Hast::Expression(_) => String::new(),
        })
        .collect()
}

#[test]
fn headings_get_outline_ids_and_anchors() {
    let Hast::Element {
        tag,
        props,
        children,
    } = first("## Hello `astral.ui`")
    else {
        panic!("heading is an element");
    };

    assert_eq!(tag, "h2");
    assert_eq!(props[0].0, "id");
    assert!(matches!(&props[0].1, astral_site::mdx::Prop::Text(id) if id == "hello-astral-ui"));
    assert!(matches!(&children[0], Hast::Element { tag, .. } if tag == "a"));
}

#[test]
fn repeated_headings_count_up_like_the_outline() {
    let source = "## Setup\n\n## Setup\n";
    let compiled = compile(source).expect("compiles");
    let read = outline(source, "user/page").expect("outlines");

    assert!(compiled.contains("id=\"setup\""));
    assert!(compiled.contains("id=\"setup-1\""));
    assert_eq!(read.toc[1].id, "setup-1");
}

#[test]
fn tables_scroll_in_a_wrapper_without_whitespace_children() {
    let compiled = compile("| a | b |\n| - | - |\n| 1 | 2 |\n").expect("compiles");

    assert!(compiled.contains("<div class=\"doc-table\"><table><thead><tr><th>{\"a\"}</th>"));
}

#[test]
fn tight_list_items_unwrap_their_paragraph() {
    let compiled = compile("- one\n- two\n").expect("compiles");

    assert!(
        compiled
            .contains("<ul>{\"\\n\"}<li>{\"one\"}</li>{\"\\n\"}<li>{\"two\"}</li>{\"\\n\"}</ul>")
    );
}

#[test]
fn components_are_checked_and_markdown_links_route_through_them() {
    let compiled =
        compile("<Steps>\n<Step title='One'>\n\nSee [docs](/docs).\n\n</Step>\n</Steps>\n")
            .expect("compiles");

    assert!(compiled.contains("{Step, Steps} = _components"));
    assert!(compiled.contains("<Step title=\"One\"><p>{\"See \"}<_components.a href=\"/docs\">"));
}

#[test]
fn code_blocks_carry_language_and_title() {
    let compiled = compile("```toml title=\"manifest.toml\"\nid = \"x\"\n```\n").expect("compiles");

    assert!(compiled.contains("data-language=\"toml\" data-title=\"manifest.toml\""));
    assert!(compiled.contains("<code class=\"language-toml\"><span class=\"line\">"));
}

#[test]
fn inline_code_with_a_language_suffix_is_highlighted() {
    let nodes = to_hast("Call `astral.ui.toast(){:lua}`.").expect("compiles");

    assert!(
        compile("Call `x{:lua}`.")
            .expect("compiles")
            .contains("class=\"shiki-inline\"")
    );
    assert_eq!(texts(&nodes), "Call astral.ui.toast().");
}

#[test]
fn paragraphs_holding_only_jsx_unravel() {
    let nodes = to_hast("<Card title='a' /> <Card title='b' />").expect("compiles");

    assert_eq!(nodes.len(), 3);
    assert!(matches!(&nodes[0], Hast::Jsx { .. }));
}

#[test]
fn search_text_skips_code_and_joins_table_cells() {
    let read = outline(
        "Intro words.\n\n```lua\nhidden()\n```\n\n## Table\n\n| a | b |\n| - | - |\n| 1 | 2 |\n",
        "user/page",
    )
    .expect("outlines");

    assert_eq!(read.search[0].text, "Intro words.");
    assert_eq!(read.search[1].heading, "Table");
    assert_eq!(read.search[1].text, "a b 1 2");
}
