use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::ink;
use crate::member_list;
use crate::node::{Prop, node};
use crate::search;
use serde_json::Value;

const PAGES: &str = "channel-details-pages";

impl Composer<'_> {
    pub fn details_pages(&mut self, sheet: &Value) {
        let tabs = all(sheet, &|node| prop(node, "role") == "tab");
        let Some(channel) = self.snapshot.channel(&self.view.channel) else {
            return;
        };
        let picked = self.view.details_tab.min(tabs.len().saturating_sub(1));
        self.picked_tab(sheet, &tabs, picked);

        let Some(pager) = named(sheet, PAGES) else {
            return;
        };
        let Some((row, id)) = children(pager)
            .next()
            .and_then(|row| Some((row, id_of(row)?)))
        else {
            return;
        };
        let recorded: Vec<i32> = children(row).filter_map(id_of).collect();
        let keeps_members = self.direct().is_some() || self.thread().is_some();
        let people = self.everyone();
        let writing = self.writing();
        let shown: Vec<i32> = tabs
            .iter()
            .enumerate()
            .filter_map(|(place, tab)| {
                let name = prop(tab, "accessibilityLabel");

                if keeps_members && name == "Members" {
                    return recorded.get(place).copied();
                }

                search::details(&writing, channel, name, &people)
                    .map(|page| self.writer.create(&page))
                    .or_else(|| recorded.get(place).copied())
            })
            .collect();

        self.writer.children(id, &shown);

        let place = i32::try_from(picked).unwrap_or_default();
        self.update(
            Some(pager),
            &[(
                "page",
                Prop::Map(vec![
                    ("seq", place.into()),
                    ("index", place.into()),
                    ("animated", true.into()),
                ]),
            )],
        );
    }

    fn picked_tab(&mut self, sheet: &Value, tabs: &[&Value], picked: usize) {
        let underline = of_kind(sheet, "stack")
            .into_iter()
            .find(|stack| stack["props"]["background"] == member_list::UNDERLINE);

        for (place, tab) in tabs.iter().enumerate() {
            let is_picked = place == picked;
            let words = of_kind(tab, "text").first().copied();
            self.update(Some(tab), &[("accessibilitySelected", is_picked.into())]);
            self.update(
                words,
                &[(
                    "color",
                    if is_picked { ink::FOLLOWED } else { ink::MUTED }.into(),
                )],
            );
        }

        if picked == 0 {
            self.update(
                underline,
                &[
                    ("width", member_list::UNDERLINE_WIDTH.into()),
                    ("margin", [16.0, 0.0, 0.0, 0.0].into()),
                ],
            );
            return;
        }

        self.update(underline, &[("opacity", 0.0.into())]);

        let Some((tab, id)) = tabs.get(picked).and_then(|tab| Some((*tab, id_of(tab)?))) else {
            return;
        };
        let line = self.writer.create(
            &node("stack")
                .set("absolute", true)
                .set("paddingBox", true)
                .set("gravity", "bottom|start")
                .set("width", "fill")
                .set("height", 2.0)
                .set("background", ink::FOLLOWED)
                .set("radiusTopLeft", 4.0)
                .set("radiusTopRight", 4.0)
                .set("accessibilityHidden", true),
        );
        let shown: Vec<i32> = children(tab).filter_map(id_of).chain([line]).collect();

        self.writer.children(id, &shown);
    }
}
