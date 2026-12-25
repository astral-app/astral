use astral_mirror::{AVATAR, Person, Picture, Seen, Viewing, avatar_uri, viewable};
use serde_json::json;

use super::Simulator;
use crate::routes::VIEWER;

const FACE: u32 = 512;

impl Simulator {
    pub(super) fn viewing(&self) -> Option<Viewing> {
        self.viewing
            .clone()
            .filter(|_| self.route() == Some(VIEWER))
    }

    /// Opens a picture or video of a message, with the others of that message beside it.
    pub(super) fn view_media(&mut self, source: &str) {
        let shown = source
            .strip_prefix(astral_mirror::OPEN_MEDIA)
            .and_then(|place| place.split_once(':'))
            .and_then(|(message, _)| self.message_anywhere(message));

        let Some(message) = shown else {
            return;
        };

        let media = viewable(&message, &self.revealed);

        let Some(place) = media.iter().position(|seen| seen.source == source) else {
            return;
        };

        self.pressed = Some(message.id.clone());
        self.show_viewer(Viewing {
            message: Some(message.id),
            author: message.author,
            media,
            place,
            ..Viewing::default()
        });
    }

    pub(super) fn view_avatar(&mut self) {
        let person = self
            .person
            .clone()
            .or_else(|| self.pressed_author())
            .unwrap_or_else(|| self.client.me.clone());
        let shown: Person = self.client.person(&person);

        let picture = Picture {
            url: avatar_uri(&shown).to_owned(),
            width: FACE,
            height: FACE,
            ..Picture::default()
        };

        self.show_viewer(Viewing {
            author: person,
            media: vec![Seen {
                source: AVATAR.to_owned(),
                picture,
                ..Seen::default()
            }],
            ..Viewing::default()
        });
    }

    fn show_viewer(&mut self, viewing: Viewing) {
        self.tell_viewer_playing(&viewing);
        self.viewing = Some(viewing);
        self.open(VIEWER);
    }

    fn tell_viewer_playing(&mut self, viewing: &Viewing) {
        let is_heard = viewing
            .media
            .iter()
            .any(|seen| seen.is_video && !seen.is_clip);

        if is_heard && self.playing().is_some_and(|playing| playing.is_on) {
            self.listening = None;
            self.effects.push(json!({ "kind": "voice", "url": null }));
        }
    }

    fn change_viewer(&mut self, change: impl FnOnce(&mut Viewing)) {
        if let Some(viewing) = &mut self.viewing {
            change(viewing);
            self.stale = true;
        }
    }

    pub(super) fn turn_viewer(&mut self, place: usize) {
        self.change_viewer(|viewing| {
            if viewing.place != place && place < viewing.media.len() {
                viewing.place = place;
                viewing.is_paused = false;
            }
        });
    }

    /// Answers a tap on the picture: a playing video pauses, and the bars around anything else come and go.
    pub(super) fn touch_viewer(&mut self) {
        self.change_viewer(|viewing| {
            let is_video = viewing
                .media
                .get(viewing.place)
                .is_some_and(|seen| seen.is_video && !seen.is_clip);

            if is_video {
                viewing.is_paused = !viewing.is_paused;
            } else {
                viewing.is_bare = !viewing.is_bare;
            }
        });
    }

    pub(super) fn mute_viewer(&mut self) {
        self.change_viewer(|viewing| viewing.is_muted = !viewing.is_muted);
    }
}
