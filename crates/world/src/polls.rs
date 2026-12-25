use serde_json::{Map, Value, json};

use crate::ids;
use crate::permissions::READ_HISTORY;
use crate::rest::{Answer, invalid, public, refuse, unknown};
use crate::state::{World, text};

pub(crate) const VOTES: &str = "poll_votes";
pub(crate) const POLL_RESULT: u64 = 46;
const EXPIRED: u64 = 520_001;
const NOT_A_POLL: u64 = 520_006;
const WHOLE: u64 = 100;

fn number(answer: &Value) -> Option<u64> {
    answer
        .as_u64()
        .or_else(|| answer.as_str().and_then(|answer| answer.parse().ok()))
}

pub(crate) fn is_open(message: &Value) -> bool {
    message["poll"].is_object() && message["poll"]["results"]["is_finalized"] != true
}

pub(crate) fn answers(message: &Value) -> Vec<u64> {
    message["poll"]["answers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|answer| answer["answer_id"].as_u64())
        .collect()
}

fn voters(message: &Value, answer: u64) -> Vec<String> {
    message[VOTES][answer.to_string()]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|voter| voter.as_str().map(str::to_owned))
        .collect()
}

fn count(message: &Value, answer: u64) -> u64 {
    message["poll"]["results"]["answer_counts"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|counted| counted["id"] == answer)
        .and_then(|counted| counted["count"].as_u64())
        .unwrap_or_default()
}

/// Counts one vote more or less, in the shape Discord keeps with the poll.
pub(crate) fn count_vote(message: &mut Value, answer: u64, on: bool, mine: bool) {
    let counted = count(message, answer);
    let results = &mut message["poll"]["results"];

    if !results["answer_counts"].is_array() {
        results["answer_counts"] = json!([]);
    }

    let Some(counts) = results["answer_counts"].as_array_mut() else {
        return;
    };

    let known = counts.iter().position(|counted| counted["id"] == answer);
    let place = known.unwrap_or_else(|| {
        counts.push(json!({ "id": answer, "count": 0, "me_voted": false }));
        counts.len() - 1
    });
    counts[place]["count"] = json!(if on {
        counted + 1
    } else {
        counted.saturating_sub(1)
    });

    if mine {
        counts[place]["me_voted"] = json!(on);
    }
}

fn keep_vote(message: &mut Value, answer: u64, user: &str, on: bool) {
    let mut held = voters(message, answer);

    if on {
        held.push(user.to_owned());
    } else {
        held.retain(|voter| voter != user);
    }

    message[VOTES][answer.to_string()] = json!(held);
}

fn result_fields(message: &Value) -> Vec<Value> {
    let counted: Vec<(u64, u64)> = answers(message)
        .into_iter()
        .map(|answer| (answer, count(message, answer)))
        .collect();
    let total: u64 = counted.iter().map(|(_, votes)| votes).sum();
    let most = counted.iter().map(|(_, votes)| *votes).max().unwrap_or(0);
    let mut leading = counted.iter().filter(|(_, votes)| *votes == most);
    let winner = leading
        .next()
        .filter(|_| most > 0 && leading.next().is_none())
        .map(|(answer, _)| *answer);
    let mut fields = vec![
        (
            "poll_question_text",
            text(&message["poll"]["question"], "text").to_owned(),
        ),
        ("victor_answer_votes", most.to_string()),
        ("total_votes", total.to_string()),
    ];

    if let Some(winner) = winner {
        let words = message["poll"]["answers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|answer| answer["answer_id"] == winner)
            .map(|answer| text(&answer["poll_media"], "text").to_owned())
            .unwrap_or_default();
        fields.push(("victor_answer_id", winner.to_string()));
        fields.push(("victor_answer_text", words));
    }

    fields
        .into_iter()
        .map(|(name, value)| json!({ "name": name, "value": value, "inline": false }))
        .collect()
}

/// How many of a hundred votes went to one answer.
pub(crate) fn share(votes: u64, total: u64) -> u64 {
    if total == 0 {
        0
    } else {
        (votes * WHOLE + total / 2) / total
    }
}

impl World {
    /// Changes what one person voted for, and tells everyone about each vote that came or went.
    pub(crate) fn vote(&mut self, channel: &str, id: &str, user: &str, wanted: &[u64]) -> bool {
        let is_mine = user == self.me;
        let guild = self.guild_of(channel);
        let Some(message) = self
            .message_mut(channel, id)
            .filter(|message| is_open(message))
        else {
            return false;
        };
        let changed: Vec<(u64, bool)> = answers(message)
            .into_iter()
            .map(|answer| (answer, wanted.contains(&answer)))
            .filter(|(answer, on)| voters(message, *answer).iter().any(|held| held == user) != *on)
            .collect();

        for (answer, on) in &changed {
            keep_vote(message, *answer, user, *on);
            count_vote(message, *answer, *on, is_mine);
        }

        for (answer, on) in changed {
            let kind = if on {
                "MESSAGE_POLL_VOTE_ADD"
            } else {
                "MESSAGE_POLL_VOTE_REMOVE"
            };
            let mut event = json!({
                "user_id": user, "channel_id": channel, "message_id": id, "answer_id": answer,
            });

            if let Some(guild) = &guild {
                event["guild_id"] = json!(guild);
            }

            self.emit(kind, event);
        }

        true
    }

    fn polled(&self, channel: &str, id: &str) -> Result<&Value, crate::rest::Refusal> {
        self.require(channel, READ_HISTORY)?;
        let message = self
            .message(channel, id)
            .ok_or_else(|| unknown(10008, "Message"))?;

        if message["poll"].is_object() {
            Ok(message)
        } else {
            Err(refuse(400, NOT_A_POLL, "Cannot expire a non-poll message"))
        }
    }

    pub(crate) fn vote_mine(&mut self, channel: &str, id: &str, body: &Value) -> Answer {
        let message = self.polled(channel, id)?;

        if !is_open(message) {
            return Err(refuse(400, EXPIRED, "Poll expired"));
        }

        let wanted: Vec<u64> = body["answer_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(number)
            .collect();
        let offered = answers(message);
        let takes_several = message["poll"]["allow_multiselect"] == true;

        if wanted.iter().any(|answer| !offered.contains(answer))
            || (wanted.len() > 1 && !takes_several)
        {
            return Err(invalid(
                "answer_ids",
                "BASE_TYPE_CHOICES",
                "This poll has no such answer",
            ));
        }

        let me = self.me.clone();
        self.vote(channel, id, &me, &wanted);

        Ok(Value::Null)
    }

    pub(crate) fn poll_voters(
        &self,
        channel: &str,
        id: &str,
        answer: &str,
        after: &str,
        limit: usize,
    ) -> Answer {
        let message = self.polled(channel, id)?;
        let answer = answer.parse().unwrap_or_default();
        let mut held = voters(message, answer);
        held.sort_by_key(|voter| ids::number(voter));
        let users: Vec<&Value> = held
            .iter()
            .filter(|voter| ids::number(voter) > ids::number(after))
            .filter_map(|voter| self.users.get(voter))
            .take(limit)
            .collect();

        Ok(json!({ "users": users }))
    }

    pub(crate) fn end_poll(&mut self, channel: &str, id: &str) -> Answer {
        let message = self.polled(channel, id)?;

        if !is_open(message) {
            return Err(refuse(400, EXPIRED, "Poll expired"));
        }

        if message["author"]["id"] != self.me.as_str() {
            return Err(refuse(
                403,
                50005,
                "Cannot edit a message authored by another user",
            ));
        }

        self.finish_poll(channel, id);

        Ok(self
            .message(channel, id)
            .map(public)
            .unwrap_or(Value::Null))
    }

    fn finish_poll(&mut self, channel: &str, id: &str) {
        let Some(message) = self.message(channel, id) else {
            return;
        };
        let author = text(&message["author"], "id").to_owned();
        let fields = result_fields(message);
        let mut poll = message["poll"].clone();
        poll["results"]["is_finalized"] = json!(true);
        poll["expiry"] = json!(ids::timestamp(
            self.now_ms.min(ids::moment(text(&poll, "expiry")))
        ));
        self.edit_message(channel, id, &json!({ "poll": poll }));

        let mut result = self.compose(channel, &author, "");
        result["type"] = json!(POLL_RESULT);
        result["embeds"] = json!([{ "type": "poll_result", "fields": fields }]);
        result["message_reference"] = json!({
            "type": 0, "channel_id": channel, "message_id": id, "guild_id": self.guild_of(channel),
        });
        self.post(result);
    }

    fn open_polls(&self) -> impl Iterator<Item = (&str, &str, i64)> {
        self.messages
            .iter()
            .flat_map(|(channel, messages)| messages.values().map(move |found| (channel, found)))
            .filter(|(_, message)| is_open(message))
            .filter_map(|(channel, message)| {
                let ends = message["poll"]["expiry"].as_str().map(ids::moment)?;

                Some((channel.as_str(), text(message, "id"), ends))
            })
    }

    /// Closes the polls whose time is up.
    pub(crate) fn close_polls(&mut self) {
        let over: Vec<(String, String)> = self
            .open_polls()
            .filter(|(_, _, ends)| *ends <= self.now_ms)
            .map(|(channel, id, _)| (channel.to_owned(), id.to_owned()))
            .collect();

        for (channel, id) in over {
            self.finish_poll(&channel, &id);
        }
    }

    pub(crate) fn next_poll_ms(&self) -> Option<i64> {
        self.open_polls().map(|(_, _, ends)| ends).min()
    }

    pub(crate) fn receive_vote(&mut self, vote: &Value, on: bool) {
        let is_mine = vote["user_id"] == self.me.as_str();
        let answer = vote["answer_id"].as_u64().unwrap_or_default();

        if let Some(message) = self
            .message_mut(text(vote, "channel_id"), text(vote, "message_id"))
            .filter(|message| message["poll"].is_object())
        {
            count_vote(message, answer, on, is_mine);
        }
    }
}

pub(crate) fn without_voters(message: &mut Value) {
    if let Some(fields) = message.as_object_mut() {
        fields.remove(VOTES);
    }
}

/// What the closing message of a poll says, by the name of each part.
pub(crate) fn result_of(message: &Value) -> Map<String, Value> {
    message["embeds"][0]["fields"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|field| (text(field, "name").to_owned(), field["value"].clone()))
        .collect()
}
