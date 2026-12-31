use std::collections::VecDeque;

const MOST_PLAYERS: usize = 8;

/// A sound or a spoken text, and the addon or the part of astral it belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    pub owner: String,
    pub id: u64,
}

/// What a stop ends: one sound of an owner, or all of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub owner: String,
    pub id: Option<u64>,
    /// Whether a sound gets quiet first.
    pub fades: bool,
}

impl Stop {
    fn ends(&self, sound: &Sound) -> bool {
        sound.owner == self.owner && self.id.is_none_or(|id| id == sound.id)
    }
}

/// The sounds that play at the same time, oldest first.
pub struct Players<P> {
    playing: VecDeque<(Sound, P)>,
    most: usize,
}

impl<P> Default for Players<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> Players<P> {
    pub const fn new() -> Self {
        Self::at_most(MOST_PLAYERS)
    }

    pub const fn at_most(most: usize) -> Self {
        Self {
            playing: VecDeque::new(),
            most,
        }
    }

    pub fn holds(&self, id: u64) -> bool {
        self.playing.iter().any(|(sound, _)| sound.id == id)
    }

    /// Adds a player and gives back the oldest one when there are too many.
    pub fn add(&mut self, sound: Sound, player: P) -> Option<P> {
        let oldest = (self.playing.len() >= self.most)
            .then(|| self.playing.pop_front())
            .flatten();
        self.playing.push_back((sound, player));

        oldest.map(|(_, player)| player)
    }

    pub fn stop(&mut self, stop: &Stop) -> Vec<P> {
        self.take(|sound, _| stop.ends(sound))
    }

    pub fn finished(&mut self, id: u64) -> Vec<P> {
        self.take(|sound, _| sound.id == id)
    }

    /// Gives back the players that came to their end without a word.
    pub fn take_silent(&mut self, is_playing: impl Fn(&P) -> bool) -> Vec<P> {
        self.take(|_, player| !is_playing(player))
    }

    fn take(&mut self, ends: impl Fn(&Sound, &P) -> bool) -> Vec<P> {
        let (ended, playing) = core::mem::take(&mut self.playing)
            .into_iter()
            .partition(|(sound, player)| ends(sound, player));
        self.playing = playing;

        VecDeque::into_iter(ended)
            .map(|(_, player)| player)
            .collect()
    }
}

/// Texts read aloud one after the other, whoever asked for them.
pub struct Speech<U> {
    speaking: Option<Sound>,
    waiting: VecDeque<(Sound, U)>,
}

/// What to do after a stop: silence the voice when `is_cut_off`, then read `next`.
#[derive(Debug, PartialEq, Eq)]
pub struct Stopped<U> {
    pub is_cut_off: bool,
    pub next: Option<(u64, U)>,
}

impl<U> Default for Speech<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> Speech<U> {
    pub const fn new() -> Self {
        Self {
            speaking: None,
            waiting: VecDeque::new(),
        }
    }

    /// Queues a text and gives it back when it is its turn already.
    pub fn add(&mut self, sound: Sound, text: U) -> Option<(u64, U)> {
        self.waiting.push_back((sound, text));

        self.next()
    }

    pub fn finished(&mut self, id: u64) -> Option<(u64, U)> {
        if self.speaking.as_ref().is_none_or(|sound| sound.id != id) {
            return None;
        }

        self.speaking = None;
        self.next()
    }

    pub fn stop(&mut self, stop: &Stop) -> Stopped<U> {
        self.waiting.retain(|(sound, _)| !stop.ends(sound));
        let is_cut_off = self.speaking.as_ref().is_some_and(|sound| stop.ends(sound));

        if is_cut_off {
            self.speaking = None;
        }

        Stopped {
            is_cut_off,
            next: self.next(),
        }
    }

    fn next(&mut self) -> Option<(u64, U)> {
        if self.speaking.is_some() {
            return None;
        }

        let (sound, text) = self.waiting.pop_front()?;
        let id = sound.id;
        self.speaking = Some(sound);

        Some((id, text))
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST_PLAYERS, Players, Sound, Speech, Stop, Stopped};

    fn sound(owner: &str, id: u64) -> Sound {
        Sound {
            owner: owner.to_owned(),
            id,
        }
    }

    fn stop(owner: &str, id: Option<u64>) -> Stop {
        Stop {
            owner: owner.to_owned(),
            id,
            fades: false,
        }
    }

    #[test]
    fn a_stop_ends_only_the_sounds_of_its_owner() {
        let mut players = Players::new();

        for (owner, id) in [("pack", 1), ("a", 2), ("a", 3), ("b", 4)] {
            assert_eq!(players.add(sound(owner, id), id), None);
        }

        assert_eq!(players.stop(&stop("b", Some(3))), [0u64; 0]);
        assert_eq!(players.stop(&stop("a", Some(3))), [3]);
        assert_eq!(players.stop(&stop("a", None)), [2]);
        assert_eq!(players.finished(4), [4]);
        assert_eq!(players.take_silent(|_| false), [1]);
    }

    #[test]
    fn the_oldest_sound_makes_room() {
        let mut players = Players::new();
        let most = MOST_PLAYERS as u64;
        let dropped: Vec<u64> = (0..=most)
            .filter_map(|id| players.add(sound("a", id), id))
            .collect();

        assert_eq!(dropped, [0]);
        assert_eq!(players.stop(&stop("a", None)).len(), MOST_PLAYERS);
    }

    #[test]
    fn texts_take_turns_and_a_stop_leaves_the_others_waiting() {
        let mut speech = Speech::new();

        assert_eq!(speech.add(sound("a", 1), "one"), Some((1, "one")));
        assert_eq!(speech.add(sound("b", 2), "two"), None);
        assert_eq!(speech.add(sound("a", 3), "three"), None);
        assert_eq!(speech.add(sound("b", 4), "four"), None);

        let untouched = Stopped {
            is_cut_off: false,
            next: None,
        };

        assert_eq!(speech.stop(&stop("c", None)), untouched);
        assert_eq!(
            speech.stop(&stop("a", None)),
            Stopped {
                is_cut_off: true,
                next: Some((2, "two")),
            }
        );
        assert_eq!(speech.finished(1), None, "it was stopped before");
        assert_eq!(speech.finished(2), Some((4, "four")));
        assert_eq!(speech.finished(4), None);
        assert_eq!(speech.add(sound("a", 5), "five"), Some((5, "five")));
    }
}
