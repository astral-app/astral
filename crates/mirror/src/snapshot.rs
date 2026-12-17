use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Server {
    pub name: String,
    pub icon: Option<String>,
    pub members: u64,
    pub online: u64,
    pub community: bool,
    pub boost_tier: Option<u8>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent: Option<String>,
    pub topic: Option<String>,
    pub writable: bool,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Person {
    pub name: String,
    pub avatar: Option<String>,
    pub color: Option<String>,
    pub bot: bool,
    pub tag: Option<ServerTag>,
    pub decoration: Option<String>,
    pub styled: bool,
    pub verified: bool,
    pub nameplate: Option<String>,
    pub username: String,
    pub banner: Option<String>,
    pub accent: Option<String>,
    pub group: Option<Group>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Group {
    pub name: String,
    pub position: i64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Role {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Picture {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub described: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Embed {
    pub kind: String,
    pub url: Option<String>,
    pub provider: Option<String>,
    pub author: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub image: Option<Picture>,
    pub thumbnail: Option<Picture>,
    pub video: Option<Picture>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Reaction {
    pub mine: bool,
    pub emoji: String,
    pub image: Option<String>,
    pub count: u64,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Reply {
    pub author: String,
    pub content: String,
    pub media: bool,
    pub pictured: bool,
    pub pinged: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Sticker {
    pub id: String,
    pub format_type: u8,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub author: String,
    pub edited: bool,
    pub joined: bool,
    pub pinned: bool,
    pub content: String,
    pub reply: Option<Reply>,
    pub images: Vec<Picture>,
    pub files: Vec<String>,
    pub embeds: Vec<Embed>,
    pub stickers: Vec<Sticker>,
    pub reactions: Vec<Reaction>,
}

impl Embed {
    pub fn is_media(&self) -> bool {
        match self.kind.as_str() {
            "gifv" | "image" => self.thumbnail.is_some(),
            "video" => self.title.is_none() && self.video.is_some(),
            _ => false,
        }
    }
}

impl Message {
    pub fn quoted(&self) -> Reply {
        Reply {
            author: self.author.clone(),
            content: self.content.clone(),
            media: self.content.is_empty() || self.is_only_media(),
            pictured: !self.images.is_empty() || !self.files.is_empty() || !self.embeds.is_empty(),
            pinged: true,
        }
    }

    pub fn is_only_media(&self) -> bool {
        if self.content.is_empty() {
            return !self.images.is_empty() || !self.files.is_empty() || !self.embeds.is_empty();
        }

        let link = self.content.trim().trim_matches(['<', '>']);

        self.embeds
            .iter()
            .any(|embed| embed.is_media() && embed.url.as_deref() == Some(link))
    }

    pub fn is_empty(&self) -> bool {
        !self.joined
            && self.content.is_empty()
            && self.images.is_empty()
            && self.files.is_empty()
            && self.embeds.is_empty()
            && self.stickers.is_empty()
    }
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Snapshot {
    pub server: Server,
    pub channels: Vec<Channel>,
    pub people: BTreeMap<String, Person>,
    pub roles: BTreeMap<String, Role>,
    pub messages: BTreeMap<String, Vec<Message>>,
    pub complete: Vec<String>,
}

impl Snapshot {
    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    pub fn person(&self, id: &str) -> Person {
        self.people.get(id).cloned().unwrap_or_else(|| Person {
            name: "Unknown User".to_owned(),
            ..Person::default()
        })
    }
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ServerTag {
    pub name: String,
    pub badge: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Profile {
    #[serde(flatten)]
    pub person: Person,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct View {
    pub me: Option<Profile>,
    pub draft: Option<String>,
    pub moderates: bool,
    pub revision: u64,
    pub drafting: bool,
    pub replying: Option<String>,
    pub suggested: Suggested,
    pub search: Option<Search>,
    pub pressed: Option<String>,
    pub channel: String,
    pub now_ms: i64,
    pub offset_minutes: i64,
    pub sent: Vec<Sent>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Sent {
    pub id: String,
    pub channel: String,
    pub content: String,
    pub reply: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Suggested {
    #[default]
    Nothing,
    Commands(Vec<CommandGroup>),
    Emoji(String, Vec<NamedEmoji>),
    People(Vec<String>),
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct CommandGroup {
    pub name: String,
    pub icon: String,
    pub commands: Vec<Command>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Command {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct NamedEmoji {
    pub name: String,
    pub surrogates: String,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Search {
    pub query: String,
    pub tab: usize,
}
