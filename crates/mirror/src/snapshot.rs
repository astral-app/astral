use astral_base::local_clock::LocalZone;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use crate::window::InView;

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Server {
    pub name: String,
    pub icon: Option<String>,
    pub members: u64,
    pub online: u64,
    pub community: bool,
    pub boost_tier: Option<u8>,
    pub about: Option<String>,
    pub allowed: u64,
    pub rank: i64,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Tag {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub image: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub parent: Option<String>,
    pub topic: Option<String>,
    pub writable: bool,
    pub tags: Vec<Tag>,
    pub private: bool,
    pub unread: bool,
    pub mentions: u64,
    pub muted: bool,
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
    pub shade: u8,
    pub roles: Vec<String>,
    pub doing: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct InVoice {
    pub id: String,
    pub muted: bool,
    pub deafened: bool,
    pub live: bool,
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
    pub position: i64,
    pub holders: usize,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Picture {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub described: bool,
    pub spoiler: bool,
}

/// A fact in a bot's card.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
    pub inline: bool,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Embed {
    pub kind: String,
    pub url: Option<String>,
    pub provider: Option<String>,
    pub author: Option<String>,
    pub author_icon: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub fields: Vec<EmbedField>,
    pub footer: Option<String>,
    pub footer_icon: Option<String>,
    pub sent_ms: Option<i64>,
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
    pub of: String,
    pub author: String,
    pub content: String,
    pub media: bool,
    pub pictured: bool,
    pub pinged: bool,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Sticker {
    pub id: String,
    pub name: String,
    pub format_type: u8,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(from = "FileSource")]
pub struct File {
    pub name: String,
    pub bytes: u64,
}

/// A recording sent as a voice message, with how loud it is over time.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Voice {
    pub url: String,
    pub seconds: f64,
    pub levels: Vec<u8>,
}

/// How far the voice message someone listens to is.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Playing {
    pub message: String,
    pub seconds: f64,
    pub speed: f64,
    pub is_on: bool,
}

/// A picture or video the full-screen viewer can show.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Seen {
    pub source: String,
    pub picture: Picture,
    pub is_video: bool,
    pub is_clip: bool,
}

/// What the full-screen viewer shows.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Viewing {
    pub message: Option<String>,
    pub author: String,
    pub media: Vec<Seen>,
    pub place: usize,
    pub is_paused: bool,
    pub is_muted: bool,
    pub is_bare: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum FileSource {
    Name(String),
    Known { name: String, bytes: u64 },
}

impl From<FileSource> for File {
    fn from(source: FileSource) -> Self {
        match source {
            FileSource::Name(name) => Self { name, bytes: 0 },
            FileSource::Known { name, bytes } => Self { name, bytes },
        }
    }
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Notice {
    Boost,
    Pin(String),
    Thread(String, String),
    Poll(String, String, String),
    Call { missed: bool, minutes: Option<u64> },
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Button {
    pub id: String,
    pub label: String,
    pub style: u8,
    pub url: Option<String>,
    pub icon: String,
    pub disabled: bool,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BotMenu {
    pub id: String,
    pub kind: u64,
    pub placeholder: String,
    pub options: Vec<ChoiceOption>,
    pub picked: Vec<String>,
    pub least: usize,
    pub most: usize,
    pub disabled: bool,
}

/// One row of what a bot lets people press.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ControlRow {
    pub buttons: Vec<Button>,
    pub menu: Option<BotMenu>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct PollAnswer {
    pub id: u64,
    pub text: String,
    pub icon: String,
    pub votes: u64,
    pub percent: u64,
    pub voted: bool,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Poll {
    pub question: String,
    pub answers: Vec<PollAnswer>,
    pub takes_several: bool,
    pub ends_ms: i64,
    pub is_closed: bool,
}

impl Poll {
    pub fn votes(&self) -> u64 {
        self.answers.iter().map(|answer| answer.votes).sum()
    }

    pub fn is_answered(&self) -> bool {
        self.answers.iter().any(|answer| answer.voted)
    }

    /// Whether nobody got more votes than this answer.
    pub fn leads(&self, answer: &PollAnswer) -> bool {
        answer.votes > 0 && self.answers.iter().all(|other| other.votes <= answer.votes)
    }
}

/// What the phone's owner picked in polls without having voted yet, and whose results they look at.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Polling {
    pub picked: BTreeMap<String, Vec<u64>>,
    pub peeked: BTreeSet<String>,
}

impl Polling {
    pub fn is_picked(&self, message: &str, answer: u64) -> bool {
        self.picked
            .get(message)
            .is_some_and(|picked| picked.contains(&answer))
    }

    pub fn has_picked(&self, message: &str) -> bool {
        self.picked
            .get(message)
            .is_some_and(|picked| !picked.is_empty())
    }

    pub fn shows_results(&self, message: &str, poll: &Poll) -> bool {
        poll.is_closed || poll.is_answered() || self.peeked.contains(message)
    }
}

/// A picture or video in one of a bot's galleries.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct MediaItem {
    pub picture: Picture,
    pub is_video: bool,
}

/// What a section shows next to its words.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Beside {
    Button(Button),
    Picture(Picture),
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BotSection {
    pub texts: Vec<String>,
    pub beside: Option<Beside>,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Divider {
    pub is_drawn: bool,
    pub is_large: bool,
}

/// A box a bot put other parts in.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BotContainer {
    pub color: Option<String>,
    pub is_spoiler: bool,
    pub parts: Vec<BotPart>,
}

/// One of the parts a bot builds a message from.
#[derive(Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BotPart {
    Controls(ControlRow),
    Words(String),
    Section(BotSection),
    Pictures(Vec<MediaItem>),
    File(File),
    Divider(Divider),
    Container(BotContainer),
}

impl BotPart {
    fn rows(&self) -> Vec<ControlRow> {
        match self {
            BotPart::Controls(row) => vec![row.clone()],
            BotPart::Section(BotSection {
                beside: Some(Beside::Button(button)),
                ..
            }) => vec![ControlRow {
                buttons: vec![button.clone()],
                menu: None,
            }],
            BotPart::Container(container) => {
                container.parts.iter().flat_map(BotPart::rows).collect()
            }
            _ => Vec::new(),
        }
    }

    fn pictures(&self) -> Vec<MediaItem> {
        match self {
            BotPart::Section(BotSection {
                beside: Some(Beside::Picture(picture)),
                ..
            }) => vec![MediaItem {
                picture: picture.clone(),
                is_video: false,
            }],
            BotPart::Pictures(items) => items.clone(),
            BotPart::Container(container) => {
                container.parts.iter().flat_map(BotPart::pictures).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// The command a bot answered.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Used {
    pub person: String,
    pub command: String,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct FormField {
    pub id: String,
    pub label: String,
    pub placeholder: String,
    pub value: String,
    pub long: bool,
    pub required: bool,
    pub limit: i32,
}

/// A form a bot opened.
#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct BotForm {
    pub id: String,
    pub bot: String,
    pub title: String,
    pub fields: Vec<FormField>,
}

impl BotForm {
    pub fn is_complete(&self) -> bool {
        self.fields
            .iter()
            .all(|field| !field.required || !field.value.trim().is_empty())
    }
}

/// How far an own message got that Discord has not taken.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Unsent {
    Sending,
    Failed,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Message {
    pub id: String,
    pub unsent: Option<Unsent>,
    pub thinking: bool,
    pub whispered: bool,
    pub used: Option<Used>,
    pub parts: Vec<BotPart>,
    pub author: String,
    pub edited: bool,
    pub joined: bool,
    pub pinned: bool,
    pub forwarded: bool,
    pub notice: Option<Notice>,
    pub content: String,
    pub reply: Option<Reply>,
    pub images: Vec<Picture>,
    pub videos: Vec<Picture>,
    pub files: Vec<File>,
    pub voice: Option<Voice>,
    pub poll: Option<Poll>,
    pub embeds: Vec<Embed>,
    pub stickers: Vec<Sticker>,
    pub reactions: Vec<Reaction>,
}

impl Embed {
    /// What of the embed opens in the full-screen viewer, whether it is a video, and whether it is a GIF.
    pub fn opened(&self) -> Vec<(&Picture, bool, bool)> {
        if self.kind == "video" && !self.is_media() {
            return Vec::new();
        }

        if self.is_media() {
            let moving = self.video.as_ref().filter(|_| self.kind != "image");

            return moving
                .map(|video| (video, true, true))
                .or_else(|| self.thumbnail.as_ref().map(|image| (image, false, false)))
                .into_iter()
                .collect();
        }

        [self.small(), self.large()]
            .into_iter()
            .flatten()
            .map(|image| (image, false, false))
            .collect()
    }

    /// The picture drawn across the card.
    pub fn large(&self) -> Option<&Picture> {
        let leads = (self.kind == "article")
            .then_some(self.thumbnail.as_ref())
            .flatten();

        self.image.as_ref().or(leads)
    }

    /// The picture drawn in the card's corner.
    pub fn small(&self) -> Option<&Picture> {
        self.thumbnail.as_ref().filter(|_| self.kind != "article")
    }

    pub fn is_media(&self) -> bool {
        match self.kind.as_str() {
            "gifv" | "image" => self.thumbnail.is_some(),
            "video" => self.title.is_none() && self.video.is_some(),
            _ => false,
        }
    }
}

impl Message {
    /// Every row of buttons and menus of the message, those inside boxes too.
    pub fn controls(&self) -> Vec<ControlRow> {
        self.parts.iter().flat_map(BotPart::rows).collect()
    }

    /// How many pictures come before those in the parts of the message.
    pub fn first_part_picture(&self) -> usize {
        let carded = self.embeds.iter().map(|embed| embed.opened().len());

        self.images.len() + self.videos.len() + carded.sum::<usize>()
    }

    pub fn part_pictures(&self) -> Vec<MediaItem> {
        self.parts.iter().flat_map(BotPart::pictures).collect()
    }

    pub fn quoted(&self) -> Reply {
        Reply {
            of: self.id.clone(),
            author: self.author.clone(),
            content: self.content.clone(),
            media: self.content.is_empty() || self.is_only_media(),
            pictured: self.has_media(),
            pinged: true,
        }
    }

    fn has_media(&self) -> bool {
        !self.images.is_empty()
            || !self.videos.is_empty()
            || !self.files.is_empty()
            || self.voice.is_some()
            || !self.embeds.is_empty()
            || !self.parts.is_empty()
            || self.poll.is_some()
    }

    pub fn is_only_media(&self) -> bool {
        if self.content.is_empty() {
            return self.has_media();
        }

        let link = self.content.trim().trim_matches(['<', '>']);

        self.embeds
            .iter()
            .any(|embed| embed.is_media() && embed.url.as_deref() == Some(link))
    }

    pub fn is_empty(&self) -> bool {
        !self.joined
            && self.notice.is_none()
            && self.content.is_empty()
            && !self.has_media()
            && !self.thinking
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
    /// The oldest message of each chat the app has loaded, or nothing when it holds them all.
    pub loaded: Option<BTreeMap<String, u64>>,
    pub threads: Vec<Thread>,
    pub me: String,
    pub directs: Vec<Direct>,
    pub contacts: BTreeMap<String, Person>,
    pub friends: Vec<Friend>,
    pub requests: Vec<Friend>,
    pub voices: BTreeMap<String, Vec<InVoice>>,
    pub statuses: BTreeMap<String, String>,
}

impl Snapshot {
    /// The messages of a chat that the app has loaded without a gap.
    pub fn chat(&self, id: &str) -> &[Message] {
        let messages = self.messages.get(id).map_or(&[][..], Vec::as_slice);

        match self.oldest_loaded(id) {
            None => &[],
            Some(oldest) => {
                let start = messages
                    .partition_point(|message| message.id.parse().is_ok_and(|id: u64| id < oldest));

                &messages[start..]
            }
        }
    }

    /// Whether older messages of a chat are still missing.
    pub fn is_missing_older(&self, id: &str) -> bool {
        self.oldest_loaded(id) != Some(0)
    }

    fn oldest_loaded(&self, id: &str) -> Option<u64> {
        self.loaded
            .as_ref()
            .map_or(Some(0), |loaded| loaded.get(id).copied())
    }

    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels
            .iter()
            .chain(self.threads.iter().map(|thread| &thread.channel))
            .chain(self.directs.iter().map(|direct| &direct.channel))
            .find(|channel| channel.id == id)
    }

    pub fn contact(&self, id: &str) -> Person {
        self.contacts.get(id).cloned().unwrap_or_else(|| Person {
            color: None,
            group: None,
            ..self.person(id)
        })
    }

    pub fn direct(&self, id: &str) -> Option<&Direct> {
        self.directs.iter().find(|direct| direct.channel.id == id)
    }

    pub fn status(&self, id: &str) -> &str {
        self.statuses.get(id).map_or("offline", String::as_str)
    }

    pub fn thread(&self, id: &str) -> Option<&Thread> {
        self.threads.iter().find(|thread| thread.channel.id == id)
    }

    pub fn person(&self, id: &str) -> Person {
        self.people
            .get(id)
            .or_else(|| self.contacts.get(id))
            .cloned()
            .unwrap_or_else(|| Person {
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
pub struct Managing {
    pub channel: String,
    pub role: String,
    pub query: String,
    pub values: Value,
    pub changed: bool,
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
    pub quiet_reply: bool,
    pub editing: bool,
    pub reaction: usize,
    pub reactors: Vec<String>,
    pub reaction_names: Vec<String>,
    pub details_tab: usize,
    pub forwarding: Forwarding,
    pub gathering: Gathering,
    pub tags: Vec<String>,
    pub managing: Managing,
    pub collapsed: BTreeSet<String>,
    pub revealed: BTreeSet<String>,
    pub polling: Polling,
    pub playing: Option<Playing>,
    pub viewing: Option<Viewing>,
    pub screen: (f64, f64),
    pub read_to: Option<String>,
    pub is_away: bool,
    pub is_past_new: bool,
    pub in_view: InView,
    pub suggested: Suggested,
    pub search: Option<Search>,
    pub order: Order,
    pub form: Option<Form>,
    pub renaming: Option<String>,
    pub friend_query: Option<String>,
    pub person: Option<String>,
    pub picker: Option<Picker>,
    pub channel_menu: Option<ChannelMenu>,
    pub invited: Vec<String>,
    pub invite_query: String,
    pub favorites: Vec<String>,
    pub unfollowed: Vec<String>,
    pub browse_query: String,
    pub status_text: String,
    pub status_draft: Option<String>,
    pub own_name: Option<String>,
    pub name_draft: Option<String>,
    pub server_muted: bool,
    pub voice_mode: Option<String>,
    pub call: Option<Calling>,
    pub incoming: Option<String>,
    pub choice: Option<Choice>,
    pub bot_form: Option<BotForm>,
    pub answers: Vec<(String, String)>,
    pub clear_after: usize,
    pub server_profile: bool,
    pub event: Option<EventDraft>,
    pub listed: Vec<Listed>,
    pub saved: Vec<(String, String)>,
    pub request: Form,
    pub hides_role_mentions: bool,
    pub hides_indirect_mentions: bool,
    pub pressed: Option<String>,
    pub channel: String,
    pub now_ms: i64,
    pub zone: LocalZone,
    pub sent: Vec<Sent>,
}

/// The server event being made on the phone.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct EventDraft {
    pub place: String,
    pub details: bool,
    pub name: String,
    pub location: String,
    pub about: String,
    pub after_minutes: i64,
}

impl EventDraft {
    pub fn is_elsewhere(&self) -> bool {
        self.place == "Somewhere Else"
    }
}

/// Something the server holds, such as an event, a webhook or an invite.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub detail: String,
    pub icon: String,
    pub is_face: bool,
}

/// A call on the screen, as a page or in the small floating window.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Calling {
    pub channel: String,
    pub is_page: bool,
    pub is_joined: bool,
    pub is_muted: bool,
    pub is_deafened: bool,
    pub speaking: Vec<String>,
    pub ringing: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Choice {
    pub title: String,
    pub detail: String,
    pub options: Vec<ChoiceOption>,
    pub chosen: String,
    pub picked: Vec<String>,
    pub submits: Option<bool>,
    pub media: Vec<MediaTile>,
    pub preview: Option<MediaTile>,
}

/// A photo or video in the media picker.
#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct MediaTile {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub seconds: u32,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct ChoiceOption {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub detail: String,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Gathering {
    pub query: String,
    pub picked: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Forwarding {
    pub query: String,
    pub picked: Vec<String>,
    pub note: String,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Thread {
    #[serde(flatten)]
    pub channel: Channel,
    pub owner: String,
    pub count: u64,
    pub pinned: bool,
    pub locked: bool,
    pub archived: bool,
    pub followed: bool,
    pub applied: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Friend {
    pub id: String,
    pub since_ms: i64,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Direct {
    #[serde(flatten)]
    pub channel: Channel,
    pub people: Vec<String>,
    pub unread: bool,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Active,
    Posted,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Form {
    pub title: String,
    pub message: String,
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
pub struct ChannelMenu {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub in_group: bool,
    pub favorite: bool,
    pub muted: bool,
    pub can_invite: bool,
    pub can_manage: bool,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pickings {
    #[default]
    Emoji,
    Gifs,
    Stickers,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub emoji: Vec<NamedEmoji>,
    pub stickers: Vec<Sticker>,
    pub cover: Option<Sticker>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Picker {
    pub shows: Pickings,
    pub shelf: String,
    pub query: String,
    pub shelves: Vec<Shelf>,
    pub rows: usize,
    pub held: Option<NamedEmoji>,
    pub is_favorite: bool,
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
