use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{Value, json};

use super::{Crowd, Deed, Intent, Member, Pace, Plan, Speech, Step, display_name};
use crate::ids;
use crate::people::{Act, Tie, VoiceState};
use crate::permissions::{CONNECT, SEND_MESSAGES, VIEW_CHANNEL};
use crate::state::{BLOCKED, FRIEND, REQUESTED, World, text};

const LIFE_SEED: u64 = 0x11FE;
const FIRST_EVENT_MS: i64 = 15_000;
const TEXT_CHANNEL: i64 = 0;
const VOICE_CHANNEL: i64 = 2;
const ELSEWHERE: u64 = 350;
const JOINING_OTHERS: u64 = 700;
const MUTED: u64 = 350;
const LIVE: u64 = 120;
const LISTENING: u64 = 400;
const ACCEPTING: u64 = 850;
const ACCEPTING_MS: i64 = 4_000;
const ACCEPTING_RANGE_MS: u64 = 15_000;
const CALL_MS: i64 = 60_000;
const CALL_RANGE_MS: u64 = 240_000;
const GAME_MS: i64 = 180_000;
const GAME_RANGE_MS: u64 = 420_000;
const PLAYING_TYPE: i64 = 0;
const LISTENING_TYPE: i64 = 2;
const ASKED: i64 = 4;

const NEWS: [News; 8] = [
    News::Write,
    News::Write,
    News::Write,
    News::Befriend,
    News::Call,
    News::Call,
    News::Play,
    News::Ring,
];

#[derive(Clone, Copy)]
enum News {
    Write,
    Befriend,
    Call,
    Play,
    Ring,
}

impl Pace {
    fn news_ms(self) -> (i64, u64) {
        match self {
            Pace::Calm => (150_000, 150_000),
            Pace::Normal => (40_000, 50_000),
            Pace::Busy => (10_000, 15_000),
        }
    }
}

impl Step {
    pub(super) fn is_ending(&self) -> bool {
        matches!(self, Step::HangUp | Step::StopPlaying)
    }
}

pub(super) fn dice(seed: u64) -> crate::dice::Dice {
    crate::dice::Dice::new(seed ^ LIFE_SEED)
}

impl Crowd {
    /// Gives the invented friends a persona each, so they can write in direct messages.
    pub(super) fn enlist(&mut self, world: &World) {
        for user in &world.acquaintances {
            if self.member_of(user).is_some() {
                continue;
            }

            let likeness = usize::try_from(ids::number(user)).unwrap_or_default() % self.cast;
            let mut persona = self.members[likeness].persona.clone();
            display_name(&world.users[user]).clone_into(&mut persona.name);

            self.members.push(Member {
                persona,
                user: Some(user.clone()),
                is_acquaintance: true,
                joined: BTreeSet::new(),
                idle: false,
                activity: None,
                has_asked: false,
                said_ms: BTreeMap::new(),
                recent: VecDeque::new(),
            });
        }
    }

    pub(super) fn takes_part(&self, world: &World, member: usize, channel: &str) -> bool {
        self.members[member].user.as_deref().is_some_and(|user| {
            world.relationship(user) != BLOCKED
                && world.channels[channel]["recipient_ids"]
                    .as_array()
                    .is_some_and(|people| people.iter().any(|person| person == user))
        })
    }

    /// Where the next conversation starts: mostly the open channel, at times another one.
    pub(super) fn somewhere(&mut self, world: &World) -> String {
        if !self.life.chance(ELSEWHERE) {
            return self.place.clone();
        }

        let Some(user) = self
            .members
            .iter()
            .filter(|member| !member.is_acquaintance)
            .find_map(|member| member.user.as_deref())
        else {
            return self.place.clone();
        };

        let others = channels(world, &self.place, user, TEXT_CHANNEL, SEND_MESSAGES);

        self.life
            .pick(&others)
            .cloned()
            .unwrap_or_else(|| self.place.clone())
    }

    /// Lets something happen to one of the members away from the open channel.
    pub(super) fn live(&mut self, world: &World) {
        let now = world.now_ms;
        let due = *self.life_ms.get_or_insert(now + FIRST_EVENT_MS);

        if now < due {
            return;
        }

        let (shortest, range) = self.pace.news_ms();
        self.life_ms = Some(now + shortest + self.life.below(range) as i64);

        if !self.has_room() {
            return;
        }

        match self.life.pick(&NEWS) {
            Some(News::Write) => self.plan_message(world),
            Some(News::Befriend) => self.plan_request(world),
            Some(News::Call) => self.plan_call(world),
            Some(News::Play) => self.plan_game(world),
            Some(News::Ring) => self.plan_ring(world),
            None => {}
        }
    }

    fn anyone(&mut self, suits: impl Fn(&Member, &str) -> bool) -> Option<usize> {
        let able: Vec<usize> = self
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                member
                    .user
                    .as_deref()
                    .is_some_and(|user| suits(member, user))
            })
            .map(|(index, _)| index)
            .collect();

        self.life.pick(&able).copied()
    }

    fn plan_message(&mut self, world: &World) {
        let writer = self.anyone(|_, user| {
            world.relationship(user) == FRIEND && !has_the_last_word(world, user)
        });

        if let Some(member) = writer {
            let step = Step::Write(Intent::Private);
            self.plan(world.now_ms, member, &self.place.clone(), step);
        }
    }

    fn plan_request(&mut self, world: &World) {
        let asking = self.anyone(|member, user| {
            !member.is_acquaintance && !member.has_asked && world.relationship(user) == 0
        });

        if let Some(member) = asking {
            self.members[member].has_asked = true;
            let step = Step::Tie(REQUESTED);
            self.plan(world.now_ms, member, &self.place.clone(), step);
        }
    }

    fn plan_call(&mut self, world: &World) {
        let caller =
            self.anyone(|member, user| !member.is_acquaintance && !world.voices.contains_key(user));

        let Some((member, user)) = caller.zip(caller.and_then(|at| self.members[at].user.clone()))
        else {
            return;
        };

        let rooms = channels(world, &self.place, &user, VOICE_CHANNEL, CONNECT);
        let lively: Vec<String> = rooms
            .iter()
            .filter(|room| {
                world
                    .voices
                    .values()
                    .any(|state| text(state, "channel_id") == room.as_str())
            })
            .cloned()
            .collect();

        let chosen = if self.life.chance(JOINING_OTHERS) && !lively.is_empty() {
            self.life.pick(&lively).cloned()
        } else {
            self.life.pick(&rooms).cloned()
        };

        if let Some(voice) = chosen {
            let step = Step::PickUp {
                voice,
                muted: self.life.chance(MUTED),
                stream: self.life.chance(LIVE),
            };

            let place = self.place.clone();
            self.plan(world.now_ms, member, &place, step);
        }
    }

    fn plan_ring(&mut self, world: &World) {
        let is_free = world.calls.is_empty() && world.voice_of(&world.me).is_none();
        let caller = self.anyone(|_, user| {
            is_free && world.relationship(user) == FRIEND && !world.voices.contains_key(user)
        });

        if let Some(member) = caller {
            self.plan(world.now_ms, member, &self.place.clone(), Step::Ring);
        }
    }

    fn plan_game(&mut self, world: &World) {
        let Some(member) = self.anyone(|member, _| member.activity.is_none()) else {
            return;
        };

        let persona = &self.members[member].persona;

        let (kind, names) = if self.life.chance(LISTENING) && !persona.listening.is_empty() {
            (LISTENING_TYPE, &persona.listening)
        } else {
            (PLAYING_TYPE, &persona.playing)
        };

        if let Some(name) = self.life.pick(names).cloned() {
            let place = self.place.clone();
            self.plan(world.now_ms, member, &place, Step::Play { kind, name });
        }
    }

    pub(super) fn heard_tie(&mut self, world: &World, tie: &Value) {
        let Some(member) = self.member_of(text(tie, "id")) else {
            return;
        };

        let due = world.now_ms + ACCEPTING_MS + self.life.below(ACCEPTING_RANGE_MS) as i64;
        let place = self.place.clone();

        match tie["type"].as_i64() {
            Some(ASKED) if self.life.chance(ACCEPTING) => {
                self.plan(due, member, &place, Step::Tie(FRIEND));
            }
            Some(FRIEND) => self.plan(due, member, &place, Step::Write(Intent::Greeting)),
            _ => {}
        }
    }

    /// Does what a step of someone's own life asks for.
    pub(super) fn go_on(&mut self, world: &World, plan: &Plan) -> Option<Deed> {
        let user = self.members[plan.member].user.clone()?;

        match &plan.step {
            Step::Write(intent) => (world.relationship(&user) != BLOCKED).then(|| {
                let mut deed = self.deed(world, plan, "direct", Act::Direct);
                deed.after = super::After::Opened(Speech {
                    intent: *intent,
                    answering: None,
                    name: display_name(&world.users[&world.me]).to_owned(),
                    depth: 1,
                });

                deed
            }),
            Step::Tie(tie) => {
                let known = world.relationship(&user);

                let (tie, is_apt) = if *tie == FRIEND {
                    (Tie::Friend, known == ASKED)
                } else {
                    (Tie::Requested, known == 0)
                };

                is_apt.then(|| self.deed(world, plan, "tie", Act::Tie { tie }))
            }
            Step::PickUp {
                voice,
                muted,
                stream,
            } => {
                let due = world.now_ms + CALL_MS + self.life.below(CALL_RANGE_MS) as i64;
                self.plan(due, plan.member, &plan.channel, Step::HangUp);

                Some(self.deed(
                    world,
                    plan,
                    "voice",
                    Act::Voice(VoiceState {
                        voice: voice.clone(),
                        stream: *stream,
                        muted: *muted,
                        deafened: false,
                    }),
                ))
            }
            Step::Ring => Some(self.deed(world, plan, "ring", Act::Ring)),
            Step::HangUp => world
                .voices
                .contains_key(&user)
                .then(|| self.deed(world, plan, "voice", Act::Voice(VoiceState::default()))),
            Step::Play { kind, name } => {
                self.members[plan.member].activity = Some(json!({
                    "id": format!("{user}:{kind}"),
                    "type": kind,
                    "name": name,
                    "created_at": world.now_ms,
                    "timestamps": { "start": world.now_ms },
                }));
                let due = world.now_ms + GAME_MS + self.life.below(GAME_RANGE_MS) as i64;
                self.plan(due, plan.member, &plan.channel, Step::StopPlaying);

                Some(self.presence(world, plan, false))
            }
            Step::StopPlaying => {
                self.members[plan.member].activity.take()?;
                let is_idle = self.members[plan.member].idle;

                Some(self.presence(world, plan, is_idle))
            }
            _ => None,
        }
    }
}

fn has_the_last_word(world: &World, user: &str) -> bool {
    world
        .direct_with(user)
        .and_then(|channel| world.messages.get(channel))
        .and_then(|messages| messages.values().next_back())
        .is_some_and(|message| text(&message["author"], "id") == user)
}

fn channels(world: &World, place: &str, user: &str, kind: i64, needed: u64) -> Vec<String> {
    let guild = world.guild_of(place).unwrap_or_default();
    let needed = needed | VIEW_CHANNEL;

    world
        .channels
        .iter()
        .filter(|(id, channel)| {
            channel["type"] == kind
                && text(channel, "guild_id") == guild
                && id.as_str() != place
                && world.permissions(user, id) & needed == needed
                && world.permissions(&world.me, id) & VIEW_CHANNEL != 0
        })
        .map(|(id, _)| id.clone())
        .collect()
}
