use crate::compose::{Composer, all, named, of_kind};

const FORM: &str = "create-thread-form";
const NAME: &str = "thread.name";
const STARTER: &str = "create-thread-starter";
const NAME_LENGTH: usize = 40;

pub fn suggested(content: &str) -> String {
    let words = content.split_whitespace();
    let mut name = String::new();

    for word in words {
        let longer = name.chars().count() + word.chars().count() + 1;

        if !name.is_empty() && longer > NAME_LENGTH {
            break;
        }

        if !name.is_empty() {
            name.push(' ');
        }

        name.push_str(word);
    }

    if name.is_empty() {
        return "New Thread".to_owned();
    }

    name.chars().take(NAME_LENGTH).collect()
}

impl Composer<'_> {
    pub fn thread_form(&mut self) {
        let tree = self.tree;
        let Some(form) = named(tree, FORM) else {
            return;
        };
        let typed = self
            .view
            .form
            .as_ref()
            .map(|form| form.title.clone())
            .unwrap_or_default();
        let source = self.pressed_message();
        let hint = source.as_ref().map_or_else(
            || "New Thread".to_owned(),
            |message| suggested(&self.writing().plain(&message.content)),
        );
        self.update(
            named(form, NAME),
            &[("value", typed.into()), ("placeholder", hint.into())],
        );

        if let Some(holder) = named(form, STARTER) {
            let shown = source
                .map(|message| crate::message::rows(&[message], &self.writing(), None))
                .unwrap_or_default();
            let shown: Vec<_> = shown.into_iter().skip(1).collect();
            self.replace(Some(holder), &shown);
        }

        let page = all(tree, &|node| {
            node["props"]["fullScreenBack"] == true && named(node, FORM).is_some()
        })
        .last()
        .copied();
        let channel = self.snapshot.channel(&self.view.channel);
        let place = page.and_then(|page| of_kind(page, "text").get(1).copied());

        if let Some(channel) = channel {
            self.update(place, &[("text", channel.name.clone().into())]);
        }

        let written = self
            .view
            .form
            .as_ref()
            .map(|form| form.message.clone())
            .unwrap_or_default();
        let field = page.and_then(|page| named(page, "composer"));
        self.update(field, &[("value", written.into())]);
    }
}
