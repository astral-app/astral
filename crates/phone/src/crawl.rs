use std::collections::BTreeSet;

use astral_core::app::ui_audit::screen_contrast;
use serde_json::{Value, json};

use crate::routes::SCREENS;
use crate::scrambled::{long_enough, scrambled};
use crate::simulator::Simulator;

const HOME: &str = "home";

fn is_error(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("error") || lower.contains("traceback")
}

fn visited(
    route: &str,
    opened: bool,
    effects: &[Value],
    tree: Option<&Value>,
    names: &BTreeSet<String>,
) -> Value {
    let lines = |kind: &str, field: &str| -> Vec<String> {
        effects
            .iter()
            .filter(|effect| effect["kind"] == kind)
            .filter_map(|effect| effect[field].as_str())
            .map(str::to_owned)
            .collect()
    };

    let errors: Vec<String> = lines("log", "line")
        .into_iter()
        .filter(|line| is_error(line))
        .collect();
    let unsimulated = [lines("unsupported", "name"), lines("unsimulated", "name")].concat();

    json!({
        "route": route,
        "opened": opened,
        "errors": errors,
        "unsimulated": unsimulated,
        "contrast": tree.map(screen_contrast).unwrap_or_default(),
        "scrambled": tree.map(|tree| scrambled(tree, names)).unwrap_or_default(),
    })
}

impl Simulator {
    fn names(&self) -> BTreeSet<String> {
        let world = self.server();
        let nicknames = world
            .guilds
            .values()
            .flat_map(|guild| guild.members.values())
            .map(|member| &member["nick"]);

        world
            .users
            .values()
            .flat_map(|user| [&user["global_name"], &user["username"]])
            .chain(nicknames)
            .filter_map(Value::as_str)
            .filter(|name| long_enough(name))
            .map(str::to_owned)
            .collect()
    }

    pub fn crawl(&mut self, now_ms: f64) -> Value {
        let started = self.facts()["route"].as_str().unwrap_or(HOME).to_owned();
        let names = self.names();
        let mut screens = Vec::with_capacity(SCREENS.len());

        for screen in SCREENS {
            let opened = self.visit(screen.route);
            let tick = self.tick(now_ms);
            let tree = self.phone().tree();

            screens.push(visited(
                screen.route,
                opened,
                &tick.effects,
                tree.as_ref(),
                &names,
            ));
        }

        self.visit(HOME);
        self.visit(&started);
        self.tick(now_ms);

        json!({ "screens": screens })
    }
}
