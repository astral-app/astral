use astral_markdown::{MentionKind, parse};

use crate::ME;
use crate::clock::sent_at;
use crate::compose::{Composer, children, id_of, named, of_kind};
use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, Prop, node};
use crate::snapshot::{Channel, Message, Person};
use crate::text::{Writing, label};

const PAGE: &str = "inbox-page";
const MENTION_SCALE: f64 = 0.875;

enum News<'a> {
    Reply(&'a Channel, &'a Message),
    Mention(&'a Channel, &'a Message),
    Friend(&'a str),
    Request(&'a str),
}

struct Notice<'a> {
    at: i64,
    id: &'a str,
    news: News<'a>,
}

fn span(text: impl Into<String>, color: u32, weight: Option<i32>) -> Prop {
    let mut span: Vec<(&'static str, Prop)> =
        vec![("text", text.into().into()), ("color", color.into())];

    if let Some(weight) = weight {
        span.push(("weight", weight.into()));
    }

    Prop::Map(span)
}

impl Writing<'_> {
    fn pings_me(&self, content: &str, roles: bool, everyone: bool) -> bool {
        let own_role = self
            .snapshot
            .people
            .get(ME)
            .and_then(|me| me.group.as_ref());

        parse(content)
            .iter()
            .flat_map(|block| &block.runs)
            .filter_map(|run| run.mention.as_ref())
            .any(|mention| match mention.kind {
                MentionKind::User => mention.id == self.snapshot.me,
                MentionKind::Role => {
                    roles
                        && own_role.is_some_and(|own| {
                            self.snapshot
                                .roles
                                .get(&mention.id)
                                .is_some_and(|role| role.name == own.name)
                        })
                }
                MentionKind::Everyone | MentionKind::Here => everyone,
                MentionKind::Channel => false,
            })
    }

    fn said(&self, content: &str) -> Vec<Prop> {
        let mut spans = Vec::new();

        for (place, block) in parse(content).iter().enumerate() {
            if place > 0 {
                spans.push(span(" ", ink::MUTED, None));
            }

            for run in &block.runs {
                spans.push(match &run.mention {
                    Some(mention) => Prop::Map(vec![
                        ("text", self.mention(mention, &run.text).0.into()),
                        ("weight", 500.into()),
                        ("color", ink::MENTION.into()),
                        ("scale", MENTION_SCALE.into()),
                    ]),
                    None => {
                        let color = if run.url.is_some() {
                            ink::LINK
                        } else {
                            ink::MUTED
                        };

                        span(run.text.replace('\n', " "), color, None)
                    }
                });
            }
        }

        spans
    }
}

fn face(person: &Person) -> Node {
    let own = picture(avatar_uri(person), 32.0, 32.0, 9999.0)
        .set("placeholder", "res://rn_default_avatar_0");

    let shown = match &person.decoration {
        None => own,
        Some(worn) => node("stack")
            .set("margin", [-3.0, -3.0, -3.0, -3.0])
            .set("width", 38.0)
            .set("height", 38.0)
            .with(
                own.set("absolute", true)
                    .set("gravity", "top|start")
                    .set("margin", [3.0, 3.0, 0.0, 0.0]),
            )
            .with(
                picture(worn, 38.0, 38.0, 0.0)
                    .set("absolute", true)
                    .set("scale", "fit"),
            ),
    };

    node("view")
        .set("padding", [8.0, 0.0, 12.0, 0.0])
        .set("align", "stretch")
        .with(
            node("view")
                .set("align", "stretch")
                .on(&["press"])
                .with(shown),
        )
}

fn heading(spans: Vec<Prop>, short: String, long: String) -> Node {
    node("view")
        .set("direction", "row")
        .set("justify", "between")
        .set("align", "stretch")
        .with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, 30.0, 0.0])
                .set("fullBasis", true)
                .set("align", "stretch")
                .with(
                    node("view")
                        .set("direction", "row")
                        .set("align", "stretch")
                        .with(
                            node("text")
                                .set("spans", Prop::List(spans))
                                .set("color", ink::MUTED)
                                .set("fontSize", 16.0)
                                .set("fontWeight", 500)
                                .set("lineHeight", 20.0)
                                .set("lineHeightExact", true),
                        ),
                ),
        )
        .with(
            label(short, 12.0, 500, 20.0, ink::MUTED)
                .set("margin", [-24.0, 0.0, 0.0, 0.0])
                .set("accessibilityLabel", long),
        )
}

fn quoted(spans: Vec<Prop>, media: bool) -> Node {
    let words = node("view")
        .set("shrink", true)
        .set("align", "stretch")
        .with(
            node("text")
                .set("spans", Prop::List(spans))
                .set("color", ink::MUTED)
                .set("fontSize", 16.0)
                .set("fontWeight", 500)
                .set("lineHeight", 20.0)
                .set("lineHeightExact", true)
                .set("width", "fill"),
        );
    let attachment = media.then(|| {
        node("view")
            .set("padding", [0.0, 4.0, 0.0, 0.0])
            .set("margin", [4.0, 0.0, 0.0, 0.0])
            .set("align", "stretch")
            .with(
                picture("res://rn_notif_preview_attachment", 18.0, 18.0, 0.0)
                    .set("tint", ink::SUBTLE)
                    .set("scale", "fit"),
            )
    });

    node("view")
        .set("direction", "row")
        .set("padding", [0.0, 0.0, 16.0, 0.0])
        .set("margin", [0.0, 4.0, 0.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(
            node("view")
                .set("margin", [0.0, 0.0, 8.0, 0.0])
                .set("width", 3.0)
                .set("height", "fill")
                .set("background", ink::LINE)
                .set("radius", 2.0)
                .set("align", "stretch"),
        )
        .with(
            node("view")
                .set("direction", "row")
                .set("margin", [0.0, 0.0, -11.0, 0.0])
                .set("maxHeight", 60.0)
                .set("clip", true)
                .set("align", "stretch")
                .with(words)
                .maybe(attachment),
        )
}

fn choice(id: String, name: &str, background: u32) -> Node {
    node("view")
        .set("direction", "row")
        .set("align", "center")
        .set("justify", "center")
        .set("minHeight", 32.0)
        .set("padding", [16.0, 6.0, 16.0, 6.0])
        .set("background", background)
        .set("radius", 9999.0)
        .set("role", "button")
        .set("accessibilityLabel", name)
        .set("accessibilityId", id)
        .with(label(name, 14.0, 600, 18.0, ink::WHITE))
}

fn choices(person: &str) -> Node {
    node("view")
        .set("direction", "row")
        .set("gap", 8.0)
        .set("margin", [0.0, 8.0, 0.0, 4.0])
        .set("align", "center")
        .with(choice(
            format!("inbox.accept:{person}"),
            "Accept",
            ink::BLURPLE,
        ))
        .with(choice(
            format!("inbox.ignore:{person}"),
            "Ignore",
            ink::SELECTED,
        ))
}

fn item(writing: &Writing, notice: &Notice) -> Node {
    let (short, long) = writing.clock.ago(notice.at);
    let strong = |text: &str| span(text, ink::MUTED, Some(500));
    let soft = |text: &str| span(text, ink::MUTED, None);

    let (person, spans, quote) = match &notice.news {
        News::Friend(id) => {
            let person = writing.contact(id);
            let spans = vec![strong(&person.name), soft(" accepted your friend request.")];

            (person, spans, None)
        }
        News::Request(id) => {
            let person = writing.contact(id);
            let spans = vec![strong(&person.name), soft(" sent you a friend request.")];

            (person, spans, Some(choices(id)))
        }
        News::Reply(channel, message) | News::Mention(channel, message) => {
            let person = writing.person(&message.author);

            let did = if matches!(notice.news, News::Reply(..)) {
                " replied to you in "
            } else {
                " mentioned you in "
            };

            let spans = vec![
                strong(&person.name),
                soft(did),
                strong(&writing.snapshot.server.name),
                soft(" - "),
                strong(&channel.name),
                soft(":"),
            ];
            let media = message.quoted().pictured;

            (
                person,
                spans,
                Some(quoted(writing.said(&message.content), media)),
            )
        }
    };

    let spoken = match &notice.news {
        News::Friend(_) => format!("{} accepted your friend request.", person.name),
        News::Request(_) => format!("{} sent you a friend request.", person.name),
        News::Reply(channel, message) => format!(
            "{} replied to you in {} - {}: {}",
            person.name,
            writing.snapshot.server.name,
            channel.name,
            writing.plain(&message.content)
        ),
        News::Mention(channel, message) => format!(
            "{} mentioned you in {} - {}: {}",
            person.name,
            writing.snapshot.server.name,
            channel.name,
            writing.plain(&message.content)
        ),
    };

    node("stack")
        .set("margin", [4.0, 0.0, 4.0, 4.0])
        .set("width", "fill")
        .set("radius", 16.0)
        .set("pressFeedback", "none")
        .set("role", "button")
        .set("accessibilityLabel", spoken)
        .set("accessibilityId", format!("inbox.item:{}", notice.id))
        .with(
            node("view")
                .set("width", "fill")
                .set("direction", "row")
                .set("padding", [12.0, 6.0, 12.0, 6.0])
                .set("align", "stretch")
                .with(face(&person))
                .with(
                    node("view")
                        .set("direction", "column")
                        .set("flex", 1.0)
                        .set("align", "stretch")
                        .with(heading(spans, short, long))
                        .maybe(quote),
                ),
        )
}

impl Composer<'_> {
    fn notices(&self) -> Vec<Notice<'_>> {
        let writing = self.writing();
        let snapshot = self.snapshot;
        let channels = snapshot
            .channels
            .iter()
            .chain(snapshot.threads.iter().map(|thread| &thread.channel));
        let mut notices: Vec<Notice> = snapshot
            .friends
            .iter()
            .map(|friend| Notice {
                at: friend.since_ms,
                id: &friend.id,
                news: News::Friend(&friend.id),
            })
            .chain(snapshot.requests.iter().map(|request| Notice {
                at: request.since_ms,
                id: &request.id,
                news: News::Request(&request.id),
            }))
            .collect();

        for channel in channels {
            let messages = snapshot.messages.get(&channel.id).into_iter().flatten();

            for message in messages.filter(|message| message.author != ME) {
                let answers_me = message
                    .reply
                    .as_ref()
                    .is_some_and(|reply| reply.author == ME && reply.pinged);

                let news = if answers_me {
                    News::Reply(channel, message)
                } else if writing.pings_me(
                    &message.content,
                    !self.view.hides_role_mentions,
                    !self.view.hides_indirect_mentions,
                ) {
                    News::Mention(channel, message)
                } else {
                    continue;
                };

                notices.push(Notice {
                    at: sent_at(&message.id),
                    id: &message.id,
                    news,
                });
            }
        }

        notices.sort_by_key(|notice| std::cmp::Reverse(notice.at));

        notices
    }

    pub fn inbox(&mut self) {
        let Some(list) =
            named(self.tree, PAGE).and_then(|page| of_kind(page, "list").first().copied())
        else {
            return;
        };

        let writing = self.writing();
        let rows: Vec<Node> = self
            .notices()
            .iter()
            .map(|notice| item(&writing, notice))
            .collect();
        let kept = children(list).next().and_then(id_of).into_iter().collect();
        self.fill(list, kept, &rows);
    }
}
