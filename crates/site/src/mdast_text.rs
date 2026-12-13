use markdown::mdast::Node;

pub fn to_string(node: &Node) -> String {
    match node {
        Node::Text(text) => text.value.clone(),
        Node::InlineCode(code) => code.value.clone(),
        Node::Code(code) => code.value.clone(),
        Node::Html(html) => html.value.clone(),
        Node::Yaml(yaml) => yaml.value.clone(),
        Node::Toml(toml) => toml.value.clone(),
        Node::Math(math) => math.value.clone(),
        Node::InlineMath(math) => math.value.clone(),
        Node::MdxFlowExpression(expression) => expression.value.clone(),
        Node::MdxTextExpression(expression) => expression.value.clone(),
        Node::MdxjsEsm(esm) => esm.value.clone(),
        Node::Image(image) => image.alt.clone(),
        Node::ImageReference(image) => image.alt.clone(),
        _ => node
            .children()
            .map(|children| children.iter().map(to_string).collect())
            .unwrap_or_default(),
    }
}

fn spaced(node: &Node) -> bool {
    matches!(
        node,
        Node::Table(_)
            | Node::TableRow(_)
            | Node::TableCell(_)
            | Node::List(_)
            | Node::ListItem(_)
            | Node::MdxJsxFlowElement(_)
    )
}

pub fn plain_text(node: &Node) -> String {
    let Some(children) = node.children() else {
        return to_string(node);
    };
    let separator = if spaced(node) { " " } else { "" };

    children
        .iter()
        .map(plain_text)
        .collect::<Vec<_>>()
        .join(separator)
}
