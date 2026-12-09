use std::path::Path;

use astral_tools::site_meta::{annotate, page_url, with_favicon};

const BASE: &str = "https://astral.llc";

fn embed_of(html: &str) -> serde_json::Value {
    let start = html
        .find("type=\"application/json\">")
        .expect("embed script")
        + "type=\"application/json\">".len();
    let end = html[start..].find("</script>").expect("script end") + start;

    serde_json::from_str(&html[start..end]).expect("embed json")
}

#[test]
fn adds_open_graph_and_a_discord_embed_before_the_head_closes() {
    let html = "<html><head><title>astral playground</title><meta name=\"description\" content=\"Write a plugin &amp; watch it.\"></head><body></body></html>";
    let annotated = annotate(html, "https://astral.llc/playground/", BASE).expect("annotated");
    assert!(annotated.contains("<meta property=\"og:title\" content=\"astral playground\">"));
    assert!(
        annotated.contains(
            "<meta property=\"og:description\" content=\"Write a plugin &amp; watch it.\">"
        )
    );
    assert!(
        annotated.contains("<meta property=\"og:image\" content=\"https://astral.llc/icon.png\">")
    );
    assert!(annotated.find("og:title").unwrap() < annotated.find("</head>").unwrap());
    let embed = embed_of(&annotated);
    let container = &embed["component"];
    assert_eq!(container["type"], 17);
    assert_eq!(
        container["components"][0]["components"][1]["content"],
        "**astral playground**"
    );
    assert_eq!(
        container["components"][2]["components"][0]["url"],
        "https://astral.llc/playground/"
    );
}

#[test]
fn falls_back_to_the_first_paragraph_and_escapes_markdown() {
    let html = "<html><head><title>astral.ui.toast · astral SDK</title></head><body><p><a href=\"index.html\">astral SDK</a></p><main><p>Shows a <code>toast</code>.</p></main></body></html>";
    let annotated =
        annotate(html, "https://astral.llc/docs/ui.toast.html", BASE).expect("annotated");
    assert!(annotated.contains("og:description\" content=\"Shows a toast.\""));
    let embed = embed_of(&annotated);
    assert_eq!(
        embed["component"]["components"][0]["components"][1]["content"],
        "**astral\\.ui\\.toast · astral SDK**"
    );
}

#[test]
fn leaves_pages_that_already_have_tags_alone() {
    assert!(
        annotate(
            "<head><meta property=\"og:title\" content=\"x\"></head>",
            "https://astral.llc/",
            BASE
        )
        .is_none()
    );
    assert!(annotate("<p>no head</p>", "https://astral.llc/", BASE).is_none());
}

#[test]
fn index_pages_map_to_their_folder() {
    assert_eq!(
        page_url(BASE, Path::new("index.html")),
        "https://astral.llc/"
    );
    assert_eq!(
        page_url(BASE, Path::new("docs/index.html")),
        "https://astral.llc/docs/"
    );
    assert_eq!(
        page_url(BASE, Path::new("docs/ui.toast.html")),
        "https://astral.llc/docs/ui.toast.html"
    );
}

#[test]
fn every_page_gets_the_star_favicon_in_place_of_its_own() {
    let html = "<html><head>\n<link rel=\"icon\" href=\"CydiaIcon.png\">\n<title>repo</title>\n</head><body></body></html>";
    let iconed = with_favicon(html).expect("iconed");
    assert!(!iconed.contains("CydiaIcon.png"));
    assert!(iconed.contains("<link rel=\"icon\" type=\"image/svg+xml\" href=\"/favicon.svg\">"));
    assert!(iconed.contains("<link rel=\"apple-touch-icon\" href=\"/icon.png\">"));
    assert!(iconed.find("favicon.svg").unwrap() < iconed.find("</head>").unwrap());
    assert!(with_favicon(&iconed).is_none());
    assert!(with_favicon("<p>no head</p>").is_none());
}
