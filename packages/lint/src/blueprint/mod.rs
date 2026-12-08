pub mod build;
pub mod graph;
pub mod layout;
pub mod lower;
pub mod origin;
pub mod palette;
pub mod spec;

use std::collections::BTreeMap;

use crate::syntax::{parse, print};
use build::Builder;
use graph::Graph;
use layout::{Layout, arrange};
use lower::Lowering;
use spec::Api;

pub fn to_graph(source: &str, api: &Api, layout: &Layout) -> Result<Graph, String> {
    let block = parse(source)?;
    let mut builder = Builder::new();
    builder.root(&block);
    let mut graph = builder.graph;
    arrange(&mut graph, api, layout);
    Ok(graph)
}

pub fn to_lua(graph: &Graph, source: &str) -> Result<String, String> {
    let block = Lowering::new(graph).root()?;
    Ok(print(&block, Some(source)))
}

pub fn refresh(previous: &Graph, source: &str, api: &Api) -> Result<Graph, String> {
    let saved = layout::layout_of(previous);
    let mut graph = to_graph(source, api, &saved)?;
    let ids: BTreeMap<&str, u32> = previous
        .nodes
        .iter()
        .map(|node| (node.key.as_str(), node.id))
        .collect();
    let mut next =
        previous.nodes.iter().map(|node| node.id).max().unwrap_or(0) + graph.nodes.len() as u32 + 1;
    let mut renamed = BTreeMap::new();
    for node in &mut graph.nodes {
        let id = ids.get(node.key.as_str()).copied().unwrap_or_else(|| {
            next += 1;
            next
        });
        renamed.insert(node.id, id);
        node.id = id;
    }
    for link in &mut graph.links {
        link.from.node = renamed[&link.from.node];
        link.to.node = renamed[&link.to.node];
    }
    Ok(graph)
}
