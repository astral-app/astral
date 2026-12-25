use serde_json::json;

use super::Simulator;
use crate::routes::PollTap;

impl Simulator {
    pub(super) fn touch_poll(&mut self, message: &str, tap: PollTap) {
        match tap {
            PollTap::Answer(answer) => self.pick_answer(message, answer),
            PollTap::Results => {
                self.polling.peeked.insert(message.to_owned());
            }
            PollTap::Vote => self.vote(message),
            PollTap::Remove => self.send_vote(message, &[]),
        }

        self.stale = true;
    }

    fn pick_answer(&mut self, message: &str, answer: u64) {
        let takes_several = self
            .message_anywhere(message)
            .and_then(|message| message.poll)
            .is_some_and(|poll| poll.takes_several);
        let picked = self.polling.picked.entry(message.to_owned()).or_default();

        if picked.contains(&answer) {
            picked.retain(|known| *known != answer);
            return;
        }

        if !takes_several {
            picked.clear();
        }

        picked.push(answer);
    }

    fn vote(&mut self, message: &str) {
        if self.polling.peeked.remove(message) {
            return;
        }

        if let Some(picked) = self.polling.picked.remove(message) {
            self.send_vote(message, &picked);
        }
    }

    fn send_vote(&mut self, message: &str, answers: &[u64]) {
        let answers: Vec<String> = answers.iter().map(u64::to_string).collect();

        self.discord_request(
            "PUT",
            &format!("/channels/{}/polls/{message}/answers/@me", self.channel),
            &json!({ "answer_ids": answers }),
        );
    }
}
