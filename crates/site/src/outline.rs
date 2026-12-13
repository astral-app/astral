use markdown::mdast::Node;
use serde::Serialize;

use crate::mdast_text::{plain_text, to_string};
use crate::mdx::parse;
use crate::slug::Slugger;

const SNIPPET_LENGTH: usize = 280;

#[derive(Debug, PartialEq, Serialize)]
pub struct TocEntry {
    pub id: String,
    pub title: String,
    pub depth: u8,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct SearchEntry {
    pub page: String,
    pub id: String,
    pub heading: String,
    pub text: String,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    pub toc: Vec<TocEntry>,
    pub search: Vec<SearchEntry>,
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn utf16_prefix(text: &str, limit: usize) -> String {
    let mut length = 0;

    text.chars()
        .take_while(|character| {
            length += character.len_utf16();
            length <= limit
        })
        .collect()
}

fn skipped(node: &Node) -> bool {
    matches!(node, Node::Code(_) | Node::Yaml(_) | Node::MdxjsEsm(_))
}

pub fn outline(body: &str, key: &str) -> Result<Outline, String> {
    let tree = parse(body)?;
    let mut slug = Slugger::default();
    let mut outline = Outline::default();
    outline.search.push(SearchEntry {
        page: key.to_owned(),
        id: String::new(),
        heading: String::new(),
        text: String::new(),
    });

    for node in tree.children().into_iter().flatten() {
        if let Node::Heading(heading) = node {
            let title = to_string(node);
            let id = slug.slug(&title);

            if heading.depth == 2 || heading.depth == 3 {
                outline.toc.push(TocEntry {
                    id: id.clone(),
                    title: title.clone(),
                    depth: heading.depth,
                });
            }

            outline.search.push(SearchEntry {
                page: key.to_owned(),
                id,
                heading: title,
                text: String::new(),
            });
            continue;
        }

        if skipped(node) {
            continue;
        }

        if let Some(current) = outline.search.last_mut()
            && current.text.encode_utf16().count() < SNIPPET_LENGTH
        {
            let joined = collapsed(&format!("{} {}", current.text, plain_text(node)));
            current.text = utf16_prefix(&joined, SNIPPET_LENGTH);
        }
    }

    outline
        .search
        .retain(|entry| !entry.heading.is_empty() || !entry.text.is_empty());
    Ok(outline)
}

pub fn outline_json(body: &str, key: &str) -> String {
    match outline(body, key) {
        Ok(outline) => serde_json::json!({ "outline": outline }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}
