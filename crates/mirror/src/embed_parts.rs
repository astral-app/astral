use crate::ink;
use crate::message::picture;
use crate::node::{Node, node};
use crate::snapshot::{Embed, EmbedField};
use crate::text::{Writing, label};

const FACE: f64 = 20.0;
const IN_A_ROW: usize = 3;

fn with_face(face: Option<&String>, words: Node) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 8.0)
        .set("width", "fill")
        .maybe(face.map(|face| picture(face, FACE, FACE, FACE / 2.0)))
        .with(words)
}

pub fn author(embed: &Embed) -> Option<Node> {
    embed.author.as_ref().map(|name| {
        let words = label(name.clone(), 14.0, 600, 18.0, ink::NORMAL)
            .set("maxLines", 2)
            .set("shrink", true);

        with_face(embed.author_icon.as_ref(), words)
    })
}

fn field(shown: &EmbedField, writing: &Writing) -> Node {
    node("view")
        .set("direction", "column")
        .set("align", "stretch")
        .set("flex", 1.0)
        .set("gap", 4.0)
        .all(writing.embed(&shown.name, 600))
        .all(writing.embed(&shown.value, 400))
}

fn shares_row(row: &[&EmbedField], next: &EmbedField) -> bool {
    next.inline && row.len() < IN_A_ROW && row.iter().all(|before| before.inline)
}

fn in_rows(fields: &[EmbedField]) -> Vec<Vec<&EmbedField>> {
    let mut rows: Vec<Vec<&EmbedField>> = Vec::new();

    for field in fields {
        match rows.last_mut().filter(|row| shares_row(row, field)) {
            Some(row) => row.push(field),
            None => rows.push(vec![field]),
        }
    }

    rows
}

pub fn fields(embed: &Embed, writing: &Writing) -> Option<Node> {
    (!embed.fields.is_empty()).then(|| {
        let rows = in_rows(&embed.fields).into_iter().map(|row| {
            node("view")
                .set("direction", "row")
                .set("align", "start")
                .set("gap", 8.0)
                .set("width", "fill")
                .all(row.into_iter().map(|shown| field(shown, writing)))
        });

        node("view")
            .set("direction", "column")
            .set("align", "stretch")
            .set("gap", 8.0)
            .set("width", "fill")
            .all(rows)
    })
}

pub fn footer(embed: &Embed, writing: &Writing) -> Option<Node> {
    let said: Vec<String> = embed
        .footer
        .iter()
        .cloned()
        .chain(embed.sent_ms.map(|sent| writing.clock.short(sent)))
        .collect();

    (!said.is_empty()).then(|| {
        let words = label(said.join(" • "), 12.0, 400, 16.0, ink::SUBTLE).set("shrink", true);

        with_face(embed.footer_icon.as_ref(), words)
    })
}
