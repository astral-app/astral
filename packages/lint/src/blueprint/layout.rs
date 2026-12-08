use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::graph::Graph;
use super::spec::{Api, spec_of};

const COLUMN: f64 = 300.0;
const INDENT: f64 = 300.0;
const GAP: f64 = 28.0;
const TITLE_HEIGHT: f64 = 40.0;
const ROW_HEIGHT: f64 = 28.0;
pub const LAYOUT_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub positions: BTreeMap<String, [f64; 2]>,
}

struct Placer<'a> {
    graph: &'a Graph,
    api: &'a Api,
    positions: BTreeMap<u32, (f64, f64)>,
    placed: BTreeSet<u32>,
}

impl Placer<'_> {
    fn height(&self, id: u32) -> f64 {
        let Some(node) = self.graph.node(id) else {
            return TITLE_HEIGHT;
        };
        let linked = self.graph.source_of(id, "callee").is_some();
        let spec = spec_of(&node.kind, &node.values, linked, self.api);
        let rows = spec.fields.len() + spec.inputs.len().max(spec.outputs.len());
        TITLE_HEIGHT + ROW_HEIGHT * rows as f64
    }

    fn data_inputs(&self, id: u32) -> Vec<u32> {
        self.graph
            .links
            .iter()
            .filter(|link| link.to.node == id && link.from.pin == "value")
            .map(|link| link.from.node)
            .collect()
    }

    fn exec_children(&self, id: u32) -> Vec<u32> {
        self.graph
            .links
            .iter()
            .filter(|link| link.from.node == id && link.to.pin == "exec" && link.from.pin != "next")
            .map(|link| link.to.node)
            .collect()
    }

    fn place(&mut self, id: u32, x: f64, y: f64) {
        self.positions.insert(id, (x, y));
        self.placed.insert(id);
    }

    fn data(&mut self, id: u32, x: f64, top: f64, closures: &mut Vec<u32>) -> f64 {
        if self.placed.contains(&id) {
            return top;
        }
        self.place(id, x, top);
        if !self.exec_children(id).is_empty() {
            closures.push(id);
        }
        let mut cursor = top;
        for child in self.data_inputs(id) {
            cursor = self.data(child, x - COLUMN, cursor, closures);
        }
        (top + self.height(id) + GAP).max(cursor)
    }

    fn chain(&mut self, first: Option<u32>, x: f64, mut y: f64) -> f64 {
        let mut current = first;
        while let Some(id) = current {
            if self.placed.contains(&id) {
                break;
            }
            self.place(id, x, y);
            let mut closures = Vec::new();
            let mut cursor = y;
            for child in self.data_inputs(id) {
                cursor = self.data(child, x - COLUMN, cursor, &mut closures);
            }
            let mut below = (y + self.height(id) + GAP).max(cursor);
            for child in self.exec_children(id) {
                below = self.chain(Some(child), x + INDENT, below);
            }
            for closure in closures {
                let start = self
                    .positions
                    .get(&closure)
                    .map_or(x, |position| position.0);
                for child in self.exec_children(closure) {
                    below = self.chain(Some(child), start + INDENT, below);
                }
            }
            y = below;
            current = self.graph.target_of(id, "next");
        }
        y
    }
}

pub fn arrange(graph: &mut Graph, api: &Api, layout: &Layout) {
    let positions = {
        let mut placer = Placer {
            graph,
            api,
            positions: BTreeMap::new(),
            placed: BTreeSet::new(),
        };
        let roots: Vec<u32> = graph
            .nodes
            .iter()
            .filter(|node| node.kind == "chunk")
            .map(|node| node.id)
            .collect();
        let mut bottom = 0.0;
        for root in roots {
            placer.place(root, 0.0, bottom);
            bottom = placer.chain(
                graph.target_of(root, "body"),
                INDENT,
                bottom + TITLE_HEIGHT * 2.0,
            );
        }
        let loose: Vec<u32> = graph
            .nodes
            .iter()
            .map(|node| node.id)
            .filter(|id| !placer.placed.contains(id))
            .collect();
        for id in loose {
            bottom = placer.chain(Some(id), INDENT, bottom + GAP);
        }
        placer.positions
    };
    for node in &mut graph.nodes {
        if let Some(saved) = layout.positions.get(&node.key) {
            node.x = saved[0];
            node.y = saved[1];
            node.moved = true;
        } else if let Some((x, y)) = positions.get(&node.id) {
            node.x = *x;
            node.y = *y;
        }
    }
}

pub fn layout_of(graph: &Graph) -> Layout {
    Layout {
        version: LAYOUT_VERSION,
        positions: graph
            .nodes
            .iter()
            .filter(|node| node.moved && !node.key.is_empty())
            .map(|node| (node.key.clone(), [node.x, node.y]))
            .collect(),
    }
}
