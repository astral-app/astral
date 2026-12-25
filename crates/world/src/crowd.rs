use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::dice::Dice;
use crate::ids;
use crate::people::Act;
use crate::permissions::{ATTACH_FILES, SEND_MESSAGES, VIEW_CHANNEL};
use crate::polls;
use crate::shares::Part;
use crate::state::{World, is_private, text};

mod lives;

const CAST: &str = include_str!("crowd.toml");
const FIRST_JOIN_MS: i64 = 500;
const EARLY_MEMBERS: usize = 4;
const EARLY_JOIN_GAP_MS: i64 = 700;
const LATE_JOIN_GAP_MS: i64 = 120_000;
const FIRST_OPENER_MS: i64 = 6_000;
const IDLE_CHECK_MS: i64 = 1_000;
const ONE_AT_A_TIME_MS: i64 = 1_500;
const OVERDUE_MS: i64 = 30_000;
const READING_MS: i64 = 1_200;
const READING_MS_PER_LETTER: i64 = 25;
const LONGEST_READING_MS: i64 = 6_000;
const PAUSE_RANGE_MS: u64 = 2_500;
const SHORTEST_TYPING_MS: i64 = 1_200;
const LONGEST_TYPING_MS: i64 = 9_000;
const MINUTE_MS: i64 = 60_000;
const LETTERS_PER_WORD: i64 = 5;
const MODEL_PATIENCE_MS: i64 = 20_000;
const STILL_TYPING_MS: i64 = 8_000;
const CORRECTION_MS: i64 = 3_000;
const CORRECTION_RANGE_MS: u64 = 5_000;
const SHORTEST_TYPO_WORD: usize = 5;
const DEEPEST_CHAIN: u32 = 4;
const REMEMBERED_LINES: usize = 3;
const REMEMBERED_MESSAGES: usize = 64;
const QUOTED_MESSAGES: usize = 8;
const ADDRESSED: u64 = 950;
const FIRST_RESPONDER: u64 = 980;
const SECOND_RESPONDER_SHARE: u64 = 5;
const INTERESTED: u64 = 200;
const VOTING: u64 = 750;
const VOTING_RANGE_MS: u64 = 25_000;
const THANKFUL: u64 = 300;
const WELCOMING: u64 = 600;
const WELCOMING_EARLY: u64 = 120;
const DRIFTING_OFF: u64 = 120;
const SHARING: u64 = 180;
const PLAIN_CHANNEL: i64 = 0;
const PLAIN_MESSAGE: i64 = 0;
const REPLY_MESSAGE: i64 = 19;
const GREETINGS: [&str; 7] = ["hi", "hey", "hello", "hii", "yo", "morning", "gm"];

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Pace {
    Calm,
    #[default]
    Normal,
    Busy,
}

impl Pace {
    fn quiet_ms(self) -> (i64, u64) {
        match self {
            Pace::Calm => (45_000, 60_000),
            Pace::Normal => (15_000, 25_000),
            Pace::Busy => (3_000, 5_000),
        }
    }

    pub fn at_once(self) -> usize {
        match self {
            Pace::Calm => 3,
            Pace::Normal => 6,
            Pace::Busy => 12,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Intent {
    Opener,
    Answer,
    Reply,
    Greeting,
    Thanks,
    Welcome,
    Private,
}

impl Intent {
    fn name(self) -> &'static str {
        match self {
            Intent::Opener => "opener",
            Intent::Answer => "answer",
            Intent::Reply => "reply",
            Intent::Greeting => "greeting",
            Intent::Thanks => "thanks",
            Intent::Welcome => "welcome",
            Intent::Private => "private",
        }
    }

    fn to(content: &str) -> Intent {
        let first = content
            .split(|letter: char| !letter.is_alphanumeric())
            .find(|word| !word.is_empty())
            .unwrap_or_default()
            .to_lowercase();

        if content.trim_end().ends_with('?') {
            Intent::Answer
        } else if GREETINGS.contains(&first.as_str()) {
            Intent::Greeting
        } else {
            Intent::Reply
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct Persona {
    name: String,
    talkative: u64,
    replies: u64,
    reacts: u64,
    edits: u64,
    words_per_minute: i64,
    tone: String,
    interests: Vec<String>,
    emoji: Vec<String>,
    playing: Vec<String>,
    listening: Vec<String>,
    lines: BTreeMap<Intent, Vec<String>>,
}

#[derive(Deserialize)]
struct Cast {
    personas: Vec<Persona>,
}

struct Member {
    persona: Persona,
    user: Option<String>,
    is_acquaintance: bool,
    joined: BTreeSet<String>,
    idle: bool,
    activity: Option<Value>,
    has_asked: bool,
    said_ms: BTreeMap<String, i64>,
    recent: VecDeque<String>,
}

#[derive(Clone, Debug)]
struct Speech {
    intent: Intent,
    answering: Option<String>,
    name: String,
    depth: u32,
}

#[derive(Clone, Debug)]
enum Step {
    Type(Speech),
    StillTyping(u64),
    Say {
        speech: Speech,
        text: String,
    },
    React {
        message: String,
        emoji: String,
    },
    Correct {
        message: String,
        content: String,
    },
    Vote {
        message: String,
    },
    Rest,
    Write(Intent),
    Tie(i64),
    PickUp {
        voice: String,
        muted: bool,
        stream: bool,
    },
    HangUp,
    Ring,
    Play {
        kind: i64,
        name: String,
    },
    StopPlaying,
}

struct Plan {
    due_ms: i64,
    member: usize,
    channel: String,
    step: Step,
}

struct Asked {
    member: usize,
    channel: String,
    speech: Speech,
    until_ms: i64,
}

enum After {
    Nothing,
    Joined(String),
    Opened(Speech),
    Said { depth: u32, fixed: Option<String> },
}

pub struct Deed {
    pub name: String,
    pub kind: &'static str,
    pub user: String,
    pub guild: String,
    pub channel: String,
    pub act: Act,
    member: usize,
    after: After,
}

pub struct Crowd {
    dice: Dice,
    life: Dice,
    cast: usize,
    pace: Pace,
    model: bool,
    awake: bool,
    members: Vec<Member>,
    plans: Vec<Plan>,
    depths: VecDeque<(String, u32)>,
    asking: BTreeMap<u64, Asked>,
    asks: Vec<Value>,
    requests: u64,
    place: String,
    opener_ms: Option<i64>,
    join_ms: Option<i64>,
    life_ms: Option<i64>,
}

fn cast() -> Vec<Persona> {
    toml::from_str::<Cast>(CAST).map_or_else(|_| Vec::new(), |cast| cast.personas)
}

fn display_name(user: &Value) -> &str {
    [text(user, "global_name"), text(user, "username")]
        .into_iter()
        .find(|name| !name.is_empty())
        .unwrap_or_default()
}

fn misspelled(line: &str, dice: &mut Dice) -> Option<String> {
    let words: Vec<&str> = line.split(' ').collect();
    let long: Vec<usize> = words
        .iter()
        .enumerate()
        .filter(|(_, word)| {
            word.len() >= SHORTEST_TYPO_WORD
                && word.chars().all(|letter| letter.is_ascii_lowercase())
        })
        .map(|(index, _)| index)
        .collect();
    let at = *dice.pick(&long)?;
    let mut letters: Vec<char> = words[at].chars().collect();
    let swapped = 1 + dice.index(letters.len() - 2);
    letters.swap(swapped, swapped + 1);
    let wrong: String = letters.into_iter().collect();

    (wrong != words[at]).then(|| {
        words
            .iter()
            .enumerate()
            .map(|(index, word)| if index == at { wrong.as_str() } else { word })
            .collect::<Vec<_>>()
            .join(" ")
    })
}

impl Crowd {
    pub fn new(seed: u64, pace: Pace, model: bool) -> Crowd {
        let members: Vec<Member> = cast()
            .into_iter()
            .map(|persona| Member {
                persona,
                user: None,
                is_acquaintance: false,
                joined: BTreeSet::new(),
                idle: false,
                activity: None,
                has_asked: false,
                said_ms: BTreeMap::new(),
                recent: VecDeque::new(),
            })
            .collect();

        Crowd {
            dice: Dice::new(seed),
            life: lives::dice(seed),
            cast: members.len(),
            pace,
            model,
            awake: true,
            members,
            plans: Vec::new(),
            depths: VecDeque::new(),
            asking: BTreeMap::new(),
            asks: Vec::new(),
            requests: 0,
            place: String::new(),
            opener_ms: None,
            join_ms: None,
            life_ms: None,
        }
    }

    pub fn following(mut self, previous: Crowd) -> Crowd {
        let mut known = previous.members.into_iter();

        for (member, known) in self.members.iter_mut().zip(known.by_ref()) {
            member.user = known.user;
            member.joined = known.joined;
            member.activity = known.activity;
            member.has_asked = known.has_asked;
        }

        self.members.extend(known);
        self.plans.extend(
            previous
                .plans
                .into_iter()
                .filter(|plan| plan.step.is_ending()),
        );
        self.requests = previous.requests;
        self
    }

    pub fn rest(&mut self) {
        self.awake = false;
        self.plans.retain(|plan| plan.step.is_ending());
        self.asking.clear();
        self.asks.clear();

        for plan in &mut self.plans {
            plan.due_ms = 0;
        }
    }

    pub fn is_awake(&self) -> bool {
        self.awake
    }

    pub fn users(&self) -> Vec<&str> {
        self.members
            .iter()
            .filter(|member| !member.is_acquaintance)
            .filter_map(|member| member.user.as_deref())
            .collect()
    }

    pub fn planned(&self) -> usize {
        let steps = self.plans.iter().filter(|plan| !plan.step.is_ending());

        steps.count() + self.asking.len()
    }

    fn is_member(&self, world: &World, member: usize, channel: &str) -> bool {
        if world.channels.get(channel).is_some_and(is_private) {
            return self.takes_part(world, member, channel);
        }

        let known = &self.members[member];

        let Some(user) = known.user.as_deref().filter(|_| !known.is_acquaintance) else {
            return false;
        };

        world
            .guild_of(channel)
            .and_then(|guild| world.guilds.get(&guild))
            .is_some_and(|guild| guild.members.contains_key(user))
    }

    fn may_write(&self, world: &World, member: usize, channel: &str) -> bool {
        let needed = SEND_MESSAGES | VIEW_CHANNEL;
        let known = &self.members[member];

        let Some(user) = known.user.as_deref() else {
            return false;
        };

        let silenced = world.guild_of(channel).is_some_and(|guild| {
            world.member(&guild, user)["communication_disabled_until"]
                .as_str()
                .is_some_and(|until| until > ids::timestamp(world.now_ms).as_str())
        });
        let slow_ms = world
            .channels
            .get(channel)
            .and_then(|found| found["rate_limit_per_user"].as_i64())
            .unwrap_or_default()
            * 1000;
        let waited = known
            .said_ms
            .get(channel)
            .is_none_or(|said| world.now_ms - said >= slow_ms);

        self.is_member(world, member, channel)
            && !silenced
            && waited
            && world.permissions(user, channel) & needed == needed
    }

    fn is_writing(&self, member: usize) -> bool {
        self.asking.values().any(|asked| asked.member == member)
            || self
                .plans
                .iter()
                .any(|plan| plan.member == member && matches!(plan.step, Step::Say { .. }))
    }

    fn has_room(&self) -> bool {
        self.planned() < self.pace.at_once()
    }

    fn plan(&mut self, due_ms: i64, member: usize, channel: &str, step: Step) {
        self.plans.push(Plan {
            due_ms,
            member,
            channel: channel.to_owned(),
            step,
        });
    }

    fn pause(&mut self) -> i64 {
        self.dice.below(PAUSE_RANGE_MS) as i64
    }

    fn member_of(&self, user: &str) -> Option<usize> {
        self.members
            .iter()
            .position(|member| member.user.as_deref() == Some(user))
    }

    pub fn heard(&mut self, world: &World, event: &Value) {
        if !self.awake {
            return;
        }

        match event["t"].as_str() {
            Some("MESSAGE_CREATE") => self.heard_message(world, &event["d"]),
            Some("MESSAGE_REACTION_ADD") => self.heard_reaction(world, &event["d"]),
            Some("GUILD_MEMBER_ADD") => self.heard_arrival(world, &event["d"]),
            Some("RELATIONSHIP_ADD") => self.heard_tie(world, &event["d"]),
            _ => {}
        }
    }

    fn heard_poll(&mut self, world: &World, message: &Value) {
        let channel = text(message, "channel_id");

        for index in 0..self.members.len() {
            if self.is_member(world, index, channel) && self.dice.chance(VOTING) {
                let due = world.now_ms + READING_MS + self.dice.below(VOTING_RANGE_MS) as i64;

                let step = Step::Vote {
                    message: text(message, "id").to_owned(),
                };

                self.plan(due, index, channel, step);
            }
        }
    }

    fn heard_message(&mut self, world: &World, message: &Value) {
        if message["poll"].is_object() {
            self.heard_poll(world, message);
        }

        let kind = message["type"].as_i64().unwrap_or_default();
        let content = text(message, "content");
        let channel = text(message, "channel_id");
        let author = text(&message["author"], "id");
        let id = text(message, "id");

        if content.is_empty() || ![PLAIN_MESSAGE, REPLY_MESSAGE].contains(&kind) {
            return;
        }

        let writer = self.member_of(author);
        let depth = self
            .depths
            .iter()
            .find(|(known, _)| known == id)
            .map_or(0, |(_, depth)| *depth);

        if writer.is_some() && depth >= DEEPEST_CHAIN {
            return;
        }

        let is_direct = world.channels.get(channel).is_some_and(is_private);
        let lowered = content.to_lowercase();
        let around: Vec<usize> = (0..self.members.len())
            .filter(|index| Some(*index) != writer && self.is_member(world, *index, channel))
            .collect();

        let alone = around.len() == 1;

        let responder = if writer.is_none() && self.dice.chance(FIRST_RESPONDER) {
            self.dice.pick(&around).copied()
        } else {
            None
        };

        let reading = (READING_MS + content.chars().count() as i64 * READING_MS_PER_LETTER)
            .min(LONGEST_READING_MS);

        for index in around {
            if !self.has_room() {
                return;
            }

            let persona = &self.members[index].persona;
            let user = self.members[index].user.clone().unwrap_or_default();
            let addressed = world.names(message, &user) || (is_direct && alone);

            let interest = if persona.interests.iter().any(|word| lowered.contains(word)) {
                INTERESTED
            } else {
                0
            };

            let reacts = persona.reacts / 4 + interest;

            let replies = if addressed || responder == Some(index) {
                ADDRESSED >> depth
            } else {
                (persona.replies / SECOND_RESPONDER_SHARE + interest) >> (depth * 2)
            };

            let emoji = persona.emoji.clone();
            let read_ms = world.now_ms + reading + self.pause();

            if self.dice.chance(reacts)
                && let Some(emoji) = self.dice.pick(&emoji).cloned()
            {
                let step = Step::React {
                    message: id.to_owned(),
                    emoji,
                };

                self.plan(read_ms, index, channel, step);
            }

            if self.dice.chance(replies) {
                let speech = Speech {
                    intent: Intent::to(content),
                    answering: (!is_direct).then(|| id.to_owned()),
                    name: display_name(&message["author"]).to_owned(),
                    depth: depth + 1,
                };

                let due = read_ms + self.pause();
                self.plan(due, index, channel, Step::Type(speech));
            }
        }
    }

    fn heard_reaction(&mut self, world: &World, reaction: &Value) {
        let channel = text(reaction, "channel_id");
        let from = text(reaction, "user_id");
        let author = world
            .message(channel, text(reaction, "message_id"))
            .and_then(|message| self.member_of(text(&message["author"], "id")));

        let Some(member) = author.filter(|_| self.member_of(from).is_none() && self.has_room())
        else {
            return;
        };

        if self.dice.chance(THANKFUL) {
            let speech = Speech {
                intent: Intent::Thanks,
                answering: None,
                name: world
                    .users
                    .get(from)
                    .map(display_name)
                    .unwrap_or_default()
                    .to_owned(),
                depth: DEEPEST_CHAIN,
            };

            let due = world.now_ms + READING_MS + self.pause();
            self.plan(due, member, channel, Step::Type(speech));
        }
    }

    fn heard_arrival(&mut self, world: &World, arrival: &Value) {
        let user = text(&arrival["user"], "id").to_owned();
        let place = self.place.clone();
        let present: Vec<usize> = (0..self.members.len())
            .filter(|index| {
                self.members[*index].user.as_deref() != Some(user.as_str())
                    && self.may_write(world, *index, &place)
            })
            .collect();

        let likely = if present.len() < EARLY_MEMBERS {
            WELCOMING_EARLY
        } else {
            WELCOMING
        };

        if !self.has_room() || !self.dice.chance(likely) {
            return;
        }

        if let Some(member) = self.dice.pick(&present).copied() {
            let speech = Speech {
                intent: Intent::Welcome,
                answering: None,
                name: display_name(&arrival["user"]).to_owned(),
                depth: DEEPEST_CHAIN,
            };

            let due = world.now_ms + READING_MS + self.pause();
            self.plan(due, member, &place, Step::Type(speech));
        }
    }

    fn open_place(&mut self, world: &World, channel: &str) -> Option<String> {
        if world.guild_of(channel).is_some() {
            channel.clone_into(&mut self.place);
        } else if self.place.is_empty()
            && let Some(first) = world.order.iter().find(|id| {
                world
                    .channels
                    .get(*id)
                    .is_some_and(|found| found["type"] == PLAIN_CHANNEL)
            })
        {
            first.clone_into(&mut self.place);
        }

        world.guild_of(&self.place)
    }

    fn joining(&mut self, world: &World, guild: &str) -> Option<Deed> {
        let now = world.now_ms;
        let due = *self.join_ms.get_or_insert(now + FIRST_JOIN_MS);

        if now < due {
            return None;
        }

        let index = self
            .members
            .iter()
            .position(|member| !member.is_acquaintance && !member.joined.contains(guild))?;
        let seated = self
            .members
            .iter()
            .filter(|member| member.joined.contains(guild))
            .count();

        let gap = if seated + 1 < EARLY_MEMBERS {
            EARLY_JOIN_GAP_MS
        } else {
            LATE_JOIN_GAP_MS
        };

        self.join_ms = Some(now + gap);
        let known = &mut self.members[index];
        known.joined.insert(guild.to_owned());
        let name = known.persona.name.clone();

        Some(Deed {
            name: name.clone(),
            kind: "join",
            user: known.user.clone().unwrap_or_default(),
            guild: guild.to_owned(),
            channel: self.place.clone(),
            act: Act::Join { name },
            member: index,
            after: After::Joined(guild.to_owned()),
        })
    }

    fn start_conversation(&mut self, world: &World) {
        let now = world.now_ms;
        let due = *self.opener_ms.get_or_insert(now + FIRST_OPENER_MS);

        if now < due {
            return;
        }

        let (shortest, range) = self.pace.quiet_ms();
        self.opener_ms = Some(now + shortest + self.dice.below(range) as i64);
        let place = self.somewhere(world);
        let mut able: Vec<usize> = (0..self.members.len())
            .filter(|index| self.may_write(world, *index, &place))
            .collect();

        if !self.has_room() || able.is_empty() {
            return;
        }

        let first = able.remove(self.dice.index(able.len()));
        let second = self.dice.pick(&able).copied().unwrap_or(first);

        let member = if self.dice.chance(self.members[first].persona.talkative) {
            first
        } else {
            second
        };

        let speech = Speech {
            intent: Intent::Opener,
            answering: None,
            name: String::new(),
            depth: 1,
        };

        self.plan(now, member, &place, Step::Type(speech));

        if second != member && self.dice.chance(DRIFTING_OFF) {
            self.plan(now, second, &place, Step::Rest);
        }
    }

    pub fn due(&mut self, world: &World, channel: &str) -> Option<Deed> {
        let now = world.now_ms;
        self.asking.retain(|_, asked| asked.until_ms > now);

        if self.awake
            && let Some(guild) = self.open_place(world, channel)
        {
            self.enlist(world);

            if let Some(joining) = self.joining(world, &guild) {
                return Some(joining);
            }

            self.start_conversation(world);
            self.live(world);
        }

        loop {
            let at = (0..self.plans.len())
                .filter(|index| self.plans[*index].due_ms <= now)
                .min_by_key(|index| self.plans[*index].due_ms)?;
            let plan = self.plans.remove(at);

            if (now - plan.due_ms <= OVERDUE_MS || plan.step.is_ending())
                && let Some(deed) = self.carry_out(world, plan)
            {
                return Some(deed);
            }
        }
    }

    fn deed(&self, world: &World, plan: &Plan, kind: &'static str, act: Act) -> Deed {
        let known = &self.members[plan.member];

        Deed {
            name: known.persona.name.clone(),
            kind,
            user: known.user.clone().unwrap_or_default(),
            guild: world.guild_of(&plan.channel).unwrap_or_default(),
            channel: plan.channel.clone(),
            act,
            member: plan.member,
            after: After::Nothing,
        }
    }

    fn presence(&mut self, world: &World, plan: &Plan, idle: bool) -> Deed {
        self.members[plan.member].idle = idle;
        let status = if idle { "idle" } else { "online" };

        self.deed(
            world,
            plan,
            "presence",
            Act::Presence {
                status: status.to_owned(),
                activities: self.members[plan.member].activity.iter().cloned().collect(),
            },
        )
    }

    fn carry_out(&mut self, world: &World, mut plan: Plan) -> Option<Deed> {
        let may_write = self.may_write(world, plan.member, &plan.channel);

        match plan.step.clone() {
            Step::Rest => Some(self.presence(world, &plan, true)),
            Step::Write(_)
            | Step::Tie(_)
            | Step::PickUp { .. }
            | Step::HangUp
            | Step::Ring
            | Step::Play { .. }
            | Step::StopPlaying => self.go_on(world, &plan),
            Step::Type(speech) => {
                if !may_write {
                    return None;
                }

                if self.is_writing(plan.member) {
                    plan.due_ms = world.now_ms + ONE_AT_A_TIME_MS;
                    self.plans.push(plan);

                    return None;
                }

                if self.members[plan.member].idle {
                    let awake = self.presence(world, &plan, false);
                    self.plans.push(plan);

                    return Some(awake);
                }

                self.think(world, &plan, speech);
                Some(self.deed(world, &plan, "typing", Act::Typing))
            }
            Step::StillTyping(request) => {
                if !may_write || !self.asking.contains_key(&request) {
                    return None;
                }

                let typing = self.deed(world, &plan, "typing", Act::Typing);
                plan.due_ms += STILL_TYPING_MS;
                self.plans.push(plan);

                Some(typing)
            }
            Step::Say { speech, text } => {
                if !may_write {
                    return None;
                }

                let edits = self.members[plan.member].persona.edits;

                let slip = if !self.model && self.dice.chance(edits) {
                    misspelled(&text, &mut self.dice)
                } else {
                    None
                };

                let fixed = slip.is_some().then(|| text.clone());
                let content = slip.unwrap_or(text);
                let reply = speech.answering.unwrap_or_default();

                let act = match self.shared(world, &plan, speech.intent) {
                    Some(part) if fixed.is_none() => Act::Share {
                        part,
                        content: if part.takes_words() {
                            content
                        } else {
                            String::new()
                        },
                        reply,
                    },
                    _ => Act::Message { content, reply },
                };

                let mut deed = self.deed(world, &plan, "message", act);

                deed.after = After::Said {
                    depth: speech.depth,
                    fixed,
                };

                Some(deed)
            }
            Step::React { message, emoji } => {
                let known = world.message(&plan.channel, &message).is_some();

                (known && self.is_member(world, plan.member, &plan.channel))
                    .then(|| self.deed(world, &plan, "react", Act::React { message, emoji }))
            }
            Step::Vote { message } => {
                let found = world
                    .message(&plan.channel, &message)
                    .filter(|found| polls::is_open(found))?;

                if !self.is_member(world, plan.member, &plan.channel) {
                    return None;
                }

                let answer = self.dice.pick(&polls::answers(found)).copied()?;
                let answers = vec![answer];

                Some(self.deed(world, &plan, "vote", Act::Vote { message, answers }))
            }
            Step::Correct { message, content } => {
                let known = world.message(&plan.channel, &message).is_some();

                (known && self.is_member(world, plan.member, &plan.channel))
                    .then(|| self.deed(world, &plan, "edit", Act::Edit { message, content }))
            }
        }
    }

    fn shared(&mut self, world: &World, plan: &Plan, intent: Intent) -> Option<Part> {
        let may_share = matches!(intent, Intent::Opener | Intent::Reply);

        if !may_share || !self.dice.chance(SHARING) {
            return None;
        }

        let user = self.members[plan.member].user.as_deref()?;
        let may_attach = world.permissions(user, &plan.channel) & ATTACH_FILES != 0;
        let has_stickers = !world.standard_stickers.is_empty();
        let parts: Vec<Part> = Part::MEDIA
            .into_iter()
            .filter(|part| may_attach || !part.attaches())
            .filter(|part| has_stickers || *part != Part::Sticker)
            .collect();

        self.dice.pick(&parts).copied()
    }

    fn think(&mut self, world: &World, plan: &Plan, speech: Speech) {
        if self.model {
            self.ask(world, plan, speech);
            return;
        }

        let text = self.line_of(world, plan, &speech);
        let speed = self.members[plan.member].persona.words_per_minute.max(1);
        let typing = (text.chars().count() as i64 * MINUTE_MS / (speed * LETTERS_PER_WORD))
            .clamp(SHORTEST_TYPING_MS, LONGEST_TYPING_MS);
        let step = Step::Say { speech, text };
        self.plan(world.now_ms + typing, plan.member, &plan.channel, step);
    }

    fn line_of(&mut self, world: &World, plan: &Plan, speech: &Speech) -> String {
        let known = &mut self.members[plan.member];
        let all = known
            .persona
            .lines
            .get(&speech.intent)
            .cloned()
            .unwrap_or_default();
        let fresh: Vec<String> = all
            .iter()
            .filter(|line| !known.recent.contains(line))
            .cloned()
            .collect();
        let line = self
            .dice
            .pick(if fresh.is_empty() { &all } else { &fresh })
            .cloned()
            .unwrap_or_default();
        known.recent.push_back(line.clone());

        if known.recent.len() > REMEMBERED_LINES {
            known.recent.pop_front();
        }

        let channel = world
            .channels
            .get(&plan.channel)
            .map_or("", |found| text(found, "name"));

        line.replace("{name}", &speech.name)
            .replace("{channel}", channel)
    }

    fn ask(&mut self, world: &World, plan: &Plan, speech: Speech) {
        self.requests += 1;
        let request = self.requests;
        let persona = &self.members[plan.member].persona;
        let mut messages: Vec<Value> = world
            .messages
            .get(&plan.channel)
            .into_iter()
            .flat_map(|messages| messages.values().rev())
            .filter(|message| !text(message, "content").is_empty())
            .take(QUOTED_MESSAGES)
            .map(|message| {
                json!({ "name": display_name(&message["author"]), "content": message["content"] })
            })
            .collect();
        messages.reverse();
        self.asks.push(json!({
            "kind": "line",
            "request": request,
            "persona": persona.name,
            "tone": persona.tone,
            "interests": persona.interests,
            "intent": speech.intent.name(),
            "to": speech.name,
            "messages": messages,
        }));
        self.asking.insert(
            request,
            Asked {
                member: plan.member,
                channel: plan.channel.clone(),
                speech,
                until_ms: world.now_ms + MODEL_PATIENCE_MS,
            },
        );
        self.plan(
            world.now_ms + STILL_TYPING_MS,
            plan.member,
            &plan.channel,
            Step::StillTyping(request),
        );
    }

    pub fn asked(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.asks)
    }

    pub fn line(&mut self, now_ms: i64, request: u64, line: Option<&str>) {
        let Some(asked) = self.asking.remove(&request) else {
            return;
        };

        if let Some(text) = line.map(str::trim).filter(|line| !line.is_empty()) {
            let step = Step::Say {
                speech: asked.speech,
                text: text.to_owned(),
            };

            self.plan(now_ms, asked.member, &asked.channel, step);
        }
    }

    pub fn did(&mut self, now_ms: i64, deed: &Deed, outcome: &Result<Value, String>) {
        let Ok(outcome) = outcome else {
            return;
        };

        match &deed.after {
            After::Nothing => {}
            After::Joined(guild) => {
                let known = &mut self.members[deed.member];
                known.user = outcome.as_str().map(str::to_owned);
                known.joined.insert(guild.clone());
                known.idle = true;
            }
            After::Opened(speech) => {
                if let Some(channel) = outcome.as_str() {
                    let step = Step::Type(speech.clone());
                    self.plan(now_ms, deed.member, channel, step);
                }
            }
            After::Said { depth, fixed } => {
                let message = text(outcome, "id").to_owned();
                self.members[deed.member]
                    .said_ms
                    .insert(deed.channel.clone(), now_ms);
                self.depths.push_back((message.clone(), *depth));

                if self.depths.len() > REMEMBERED_MESSAGES {
                    self.depths.pop_front();
                }

                if let Some(content) = fixed.clone() {
                    let due = now_ms + CORRECTION_MS + self.dice.below(CORRECTION_RANGE_MS) as i64;
                    let step = Step::Correct { message, content };
                    self.plan(due, deed.member, &deed.channel, step);
                }
            }
        }
    }

    pub fn next_ms(&self, now_ms: i64) -> Option<i64> {
        let waiting = [self.opener_ms, self.join_ms, self.life_ms]
            .into_iter()
            .filter(|_| self.awake)
            .map(|due| {
                due.filter(|due| *due > now_ms)
                    .unwrap_or(now_ms + IDLE_CHECK_MS)
            });

        self.plans
            .iter()
            .map(|plan| plan.due_ms)
            .chain(waiting)
            .min()
    }
}
