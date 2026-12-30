use std::cell::RefCell;
use std::collections::BTreeSet;

/// The part of the screen something is looked up for.
#[derive(Clone, Debug)]
pub enum Asker {
    Message(u64),
    User(u64),
    Element(String),
    Unknown,
}

impl Asker {
    pub fn row(message: u64, user: u64) -> Self {
        match (message, user) {
            (0, 0) => Self::Unknown,
            (0, user) => Self::User(user),
            (message, _) => Self::Message(message),
        }
    }

    pub fn element(message: u64, identifier: &str) -> Self {
        if message == 0 {
            Self::Element(identifier.to_owned())
        } else {
            Self::Message(message)
        }
    }
}

thread_local! {
    static ASKER: RefCell<Option<Asker>> = const { RefCell::new(None) };
}

/// Names what this thread looks things up for until it is dropped.
pub struct Asking(Option<Asker>);

impl Asking {
    pub fn begin(asker: Asker) -> Self {
        Self(ASKER.replace(Some(asker)))
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        ASKER.set(self.0.take());
    }
}

/// What to draw again once Discord may have stored what was missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub messages: BTreeSet<u64>,
    pub users: BTreeSet<u64>,
    pub channels: BTreeSet<u64>,
    pub elements: BTreeSet<String>,
    pub is_everything: bool,
}

impl Missing {
    pub(crate) fn note(&mut self, key: &str, is_last_attempt: bool) {
        self.is_everything |= is_last_attempt || !self.note_key(key);

        ASKER.with_borrow(|asker| match asker {
            Some(Asker::Message(message)) => {
                self.messages.insert(*message);
            }
            Some(Asker::User(user)) => {
                self.users.insert(*user);
            }
            Some(Asker::Element(identifier)) => {
                self.elements.insert(identifier.clone());
            }
            Some(Asker::Unknown) => self.is_everything = true,
            None => {}
        });
    }

    fn note_key(&mut self, key: &str) -> bool {
        let kind = key.split(':').next().unwrap_or_default();

        let Some(id) = key.rsplit(':').next().and_then(|id| id.parse().ok()) else {
            return false;
        };

        let named = match kind {
            "user" | "relationship" | "member" => &mut self.users,
            "message" | "message-record" | "raw-message" => &mut self.messages,
            "channel" | "channel-name" | "channel-parent" => &mut self.channels,
            _ => return false,
        };

        named.insert(id);

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUILD: u64 = 100_000_000_000_000_001;
    const USER: u64 = 200_000_000_000_000_001;
    const MESSAGE: u64 = 300_000_000_000_000_001;

    fn noted(key: &str) -> Missing {
        let mut missing = Missing::default();
        missing.note(key, false);

        missing
    }

    #[test]
    fn a_missing_member_names_that_member_only() {
        assert_eq!(
            noted(&format!("member:{GUILD}:{USER}")),
            Missing {
                users: BTreeSet::from([USER]),
                ..Missing::default()
            }
        );
    }

    #[test]
    fn the_row_that_asked_is_drawn_again_as_well() {
        let _asking = Asking::begin(Asker::row(MESSAGE, 0));

        assert_eq!(
            noted(&format!("user:{USER}")),
            Missing {
                messages: BTreeSet::from([MESSAGE]),
                users: BTreeSet::from([USER]),
                ..Missing::default()
            }
        );
    }

    #[test]
    fn an_asker_is_forgotten_with_its_scope() {
        {
            let _outer = Asking::begin(Asker::row(0, USER));
            drop(Asking::begin(Asker::row(MESSAGE, USER)));
            assert_eq!(noted(&format!("user:{USER}")).messages, BTreeSet::new());
        }

        assert!(!noted(&format!("user:{USER}")).is_everything);
    }

    #[test]
    fn servers_names_emoji_and_last_attempts_draw_everything() {
        for key in [
            format!("guild:{GUILD}"),
            format!("member-named:{GUILD}:Ada"),
            format!("member-named:{GUILD}:{USER}"),
            "emoji-name::wave".into(),
            format!("emoji:{USER}"),
            format!("overwrites:{GUILD}:{USER}"),
        ] {
            assert!(noted(&key).is_everything, "{key}");
        }

        let mut last = Missing::default();
        last.note(&format!("user:{USER}"), true);
        assert!(last.is_everything);
    }
}
