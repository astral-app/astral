use crate::compose::{Composer, all, children, id_of, named, of_kind, prop};
use crate::forum;
use crate::ink;
use crate::message::{avatar_uri, name_color, rows};
use crate::node::{Node, Prop};
use crate::snapshot::{Channel, Message, Thread};
use serde_json::Value;

const SORT: &str = "Sort & View";
const TAGS: &str = "Tags";
const TAG_ROW: &str = "forum-tag";
const FORM: &str = "forum-composer-author-avatar";
const DETAILS: &str = "channel.details";
const SETTINGS_NAME: &str = "channel.settings.name";
const DISABLED: f64 = 0.5;
const GUIDELINE_SCALE: f64 = 16.0 / 14.0;

fn labelled<'a>(tree: &'a Value, label: &str) -> Vec<&'a Value> {
    all(tree, &|node| prop(node, "accessibilityLabel") == label)
}

fn texts_under<'a>(tree: &'a Value, label: &str) -> Vec<&'a Value> {
    labelled(tree, label)
        .into_iter()
        .flat_map(|node| of_kind(node, "text"))
        .collect()
}

impl<'a> Composer<'a> {
    pub fn forum(&self) -> Option<&'a Channel> {
        let channel = self.snapshot.channel(&self.view.channel)?;

        if channel.kind == "forum" {
            return Some(channel);
        }

        self.snapshot
            .channel(channel.parent.as_deref()?)
            .filter(|parent| parent.kind == "forum")
    }

    pub fn thread(&self) -> Option<&'a Thread> {
        self.snapshot.thread(&self.view.channel)
    }

    pub fn post_rows(
        &self,
        post: &Thread,
        messages: &[Message],
        replying: Option<&str>,
    ) -> Vec<Node> {
        let mut shown = rows(messages, &self.writing(), replying);

        if messages
            .first()
            .is_some_and(|message| message.id == post.channel.id)
        {
            shown.remove(0);

            if let Some(first) = shown.first_mut() {
                first.children.push(forum::bar(post, &messages[0]));
            }

            shown.insert(0, forum::intro(post));
        }

        shown
    }

    pub fn forum_page(&mut self) {
        let Some(forum) = self.forum() else {
            return;
        };
        let tree = self.tree;

        if named(tree, SORT).is_some()
            && let Some(page) = named(tree, "panels-chat")
        {
            let title = of_kind(page, "text")
                .into_iter()
                .find(|text| prop(text, "role") == "header");
            let is_icon = |node: &&Value| prop(node, "uri").starts_with("res://ic_mana_forum");
            self.update(
                title,
                &[
                    ("text", forum.name.clone().into()),
                    (
                        "accessibilityLabel",
                        format!("{} (forum channel)", forum.name).into(),
                    ),
                ],
            );
            self.update(
                of_kind(page, "image").into_iter().find(is_icon),
                &[("uri", "res://ic_mana_forum".into())],
            );
            self.forum_posts(page, forum);

            if forum.tags.is_empty() {
                let button = named(page, TAGS);
                self.update(
                    button,
                    &[("opacity", 0.0.into()), ("pointerEvents", "none".into())],
                );
            }

            if !forum.writable {
                let button = labelled(page, "New Post").first().copied();
                self.update(
                    button,
                    &[("opacity", 0.0.into()), ("pointerEvents", "none".into())],
                );
            }
        }

        self.tag_sheet(forum);
        self.guidelines(forum);
        self.post_form(forum);
    }

    fn forum_posts(&mut self, page: &Value, forum: &Channel) {
        let picked = &self.view.tags;
        let rows = forum::list(&self.writing(), forum, self.view.order, picked);
        let Some(list) = of_kind(page, "list").first().copied() else {
            return;
        };

        if !rows.is_empty() {
            self.fill(list, Vec::new(), &rows);
            return;
        }

        let holds = |node: &Value| children(node).any(|child| child["id"] == list["id"]);

        if let Some(column) = all(page, &holds).first().copied() {
            let kept = children(column)
                .filter(|child| child["id"] != list["id"])
                .filter_map(id_of)
                .collect();
            let shown = forum::empty(forum, !picked.is_empty());
            self.fill(column, kept, &[shown]);
        }
    }

    fn tag_sheet(&mut self, forum: &Channel) {
        let rows = all(self.tree, &|node| prop(node, "accessibilityId") == TAG_ROW);
        let Some(row) = rows.last() else {
            return;
        };
        let holds = |node: &Value| children(node).any(|child| child["id"] == row["id"]);
        let card = all(self.tree, &holds).first().copied();
        let picked = &self.view.tags;
        self.replace(card, &forum::tag_rows(&forum.tags, picked));
        let words = if picked.is_empty() {
            "None Selected".to_owned()
        } else {
            format!("{} Selected", picked.len())
        };
        let selected = all(self.tree, &|node| prop(node, "text").ends_with(" Selected"));
        self.update(selected.last().copied(), &[("text", words.into())]);
    }

    fn guidelines(&mut self, forum: &Channel) {
        let tree = self.tree;
        let holders = all(tree, &|node| {
            node["kind"] == "sheet" && named(node, "forum-guidelines-footer").is_some()
        });
        let Some(text) = holders.last().and_then(|sheet| {
            of_kind(sheet, "text")
                .into_iter()
                .find(|text| text["props"]["spans"].is_array())
        }) else {
            return;
        };
        let words = self
            .writing()
            .plain(forum.topic.as_deref().unwrap_or_default());
        self.update(
            Some(text),
            &[(
                "spans",
                Prop::List(vec![Prop::Map(vec![
                    ("text", words.into()),
                    ("weight", 500.into()),
                    ("color", ink::NORMAL.into()),
                    ("scale", GUIDELINE_SCALE.into()),
                ])]),
            )],
        );
    }

    fn post_form(&mut self, forum: &Channel) {
        let tree = self.tree;
        let Some(face) = named(tree, FORM) else {
            return;
        };
        let Some(form) = all(tree, &|node| {
            node["props"]["presentation"] == "modal" && named(node, FORM).is_some()
        })
        .last()
        .copied() else {
            return;
        };
        let me = self.writing().person(crate::ME);
        let title = of_kind(form, "text");
        self.update(
            title.get(1).copied(),
            &[("text", forum.name.clone().into())],
        );
        self.update(
            title.get(2).copied(),
            &[
                ("text", me.name.clone().into()),
                ("color", name_color(&me).into()),
            ],
        );
        self.update(
            title.get(3).copied(),
            &[("text", format!(" to #{}", forum.name).into())],
        );
        let pictures = of_kind(face, "image");
        self.update(
            pictures.first().copied(),
            &[("uri", avatar_uri(&me).to_owned().into())],
        );
        self.update(
            pictures.get(1).copied(),
            &[("uri", me.decoration.clone().unwrap_or_default().into())],
        );

        let draft = self.view.form.clone().unwrap_or_default();
        self.update(
            named(form, "post-title"),
            &[("value", draft.title.clone().into())],
        );
        self.update(
            named(form, "post-message"),
            &[("value", draft.message.clone().into())],
        );

        if !draft.title.trim().is_empty() && !draft.message.trim().is_empty() {
            self.enable(labelled(form, "Post").last().copied());
        }
    }

    fn enable(&mut self, button: Option<&Value>) {
        self.update(
            button,
            &[
                ("opacity", 1.0.into()),
                ("pointerEvents", "auto".into()),
                ("accessibilityDisabled", false.into()),
                ("on", Prop::List(vec!["press".into()])),
            ],
        );
    }

    pub fn thread_details(&mut self) {
        let (Some(details), Some(thread)) = (named(self.tree, DETAILS), self.thread()) else {
            return;
        };
        let parent = thread
            .channel
            .parent
            .as_deref()
            .and_then(|parent| self.snapshot.channel(parent))
            .map(|parent| parent.name.clone())
            .unwrap_or_default();
        let shown = named(details, "channel-details-information")
            .map(|information| of_kind(information, "text"))
            .unwrap_or_default();
        self.update(
            shown.first().copied(),
            &[("text", thread.channel.name.clone().into())],
        );
        self.update(
            shown.get(1).copied(),
            &[(
                "spans",
                Prop::List(vec![
                    Prop::Map(vec![("text", "Thread in ".into())]),
                    Prop::Map(vec![
                        ("text", format!("#{parent}").into()),
                        ("color", ink::FOLLOWED.into()),
                    ]),
                ]),
            )],
        );
        self.thread_settings(thread);
    }

    fn thread_settings(&mut self, thread: &Thread) {
        let tree = self.tree;
        let Some(field) = named(tree, SETTINGS_NAME) else {
            return;
        };
        let name = self
            .view
            .renaming
            .clone()
            .unwrap_or_else(|| thread.channel.name.clone());
        let changed = name != thread.channel.name && !name.trim().is_empty();
        self.update(Some(field), &[("value", name.into())]);

        for (shown, wanted) in [
            (
                "Open Post",
                if thread.archived {
                    "Open Post"
                } else {
                    "Close Post"
                },
            ),
            (
                "Lock Post",
                if thread.locked {
                    "Unlock Post"
                } else {
                    "Lock Post"
                },
            ),
            (
                "Unfollow Post",
                if thread.followed {
                    "Unfollow Post"
                } else {
                    "Follow Post"
                },
            ),
        ] {
            for text in texts_under(tree, shown) {
                self.update(Some(text), &[("text", wanted.into())]);
            }
        }

        let save = labelled(tree, "Save").last().copied();

        if changed {
            self.enable(save);
        } else {
            self.update(save, &[("opacity", DISABLED.into())]);
        }
    }
}
