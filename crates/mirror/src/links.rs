use astral_markdown::{MentionKind, Run, parse};

use crate::snapshot::Message;
use crate::text::Writing;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Url(String),
    Person(String),
    Channel(String),
    Role(String),
    Everyone,
    Emoji(String),
    Spoiler,
}

fn mentioned(writing: &Writing, run: &Run, shown: &str) -> Option<Link> {
    let mention = run.mention.as_ref()?;
    let (name, _, _) = writing.mention(mention, &run.text);
    let id = mention.id.clone();

    (name == shown).then_some(match mention.kind {
        MentionKind::User => Link::Person(id),
        MentionKind::Channel => Link::Channel(id),
        MentionKind::Role => Link::Role(id),
        MentionKind::Everyone | MentionKind::Here => Link::Everyone,
    })
}

fn led_to(writing: &Writing, run: &Run, hidden: bool, shown: &str) -> Option<Link> {
    if run.style.spoiler && hidden && run.text.contains(shown) {
        return Some(Link::Spoiler);
    }

    mentioned(writing, run, shown).or_else(|| {
        let is_shown = run.text == shown;

        run.url
            .as_ref()
            .filter(|_| is_shown)
            .map(|url| Link::Url(url.clone()))
            .or_else(|| {
                run.emoji
                    .as_ref()
                    .filter(|_| is_shown)
                    .map(|_| Link::Emoji(run.text.clone()))
            })
    })
}

impl Writing<'_> {
    pub fn link(&self, message: &Message, shown: &str) -> Option<Link> {
        let shown = shown.trim_matches(|character: char| character.is_whitespace());
        let titles = message.embeds.iter().find_map(|embed| {
            (embed.title.as_deref() == Some(shown))
                .then(|| embed.url.clone().map(Link::Url))
                .flatten()
        });
        let hidden = !self.revealed.contains(&message.id);
        let described = message
            .embeds
            .iter()
            .filter_map(|embed| embed.description.as_deref());

        titles.or_else(|| {
            std::iter::once(message.content.as_str())
                .chain(described)
                .flat_map(parse)
                .flat_map(|block| block.runs)
                .find_map(|run| led_to(self, &run, hidden, shown))
        })
    }
}
