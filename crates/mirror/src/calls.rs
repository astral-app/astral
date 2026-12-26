use crate::ME;
use crate::compose::{Composer, children, id_of, named};
use crate::ink;
use crate::message::{avatar_uri, picture};
use crate::node::{Node, node};
use crate::snapshot::{Calling, InVoice, Person};
use crate::text::label;

const SCREEN: (f64, f64) = (393.0, 852.0);
const SIDE: f64 = 12.0;
const GAP: f64 = 8.0;
const TOP: f64 = 115.0;
const FOOT: f64 = 229.0;
const LOW_FOOT: f64 = 146.0;
const CORNER: f64 = 12.0;
const FACE: f64 = 80.0;
const SMALL_FACE: f64 = 56.0;
const CROWDED: usize = 3;
const MOST_TILES: usize = 8;
const RINGING_OPACITY: f64 = 0.4;
const RING_WIDTH: f64 = 2.0;
const BUTTON: f64 = 48.0;
const BUTTON_GAP: f64 = 16.0;
const PIP: f64 = 96.0;
const PIP_FACE: f64 = 48.0;
const PIP_TOP: f32 = 112.0;
const PIP_SIDE: f32 = 12.0;
const SPEAKING: u32 = 0xff23_a55a;
const HANG_UP: u32 = 0xffd2_2d39;
const PILL: u32 = 0x8f00_0000;
const CONTROL: u32 = 0x1f97_979f;
const CARD: u32 = 0xff1e_1f22;

const TILES: [u32; 6] = [
    0xff36_3d8c,
    0xff43_4851,
    0xff24_6138,
    0xff8a_5c14,
    0xff80_2628,
    0xff7f_2654,
];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tile {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

fn tiles(count: usize, screen: (f64, f64), foot: f64) -> Vec<Tile> {
    let (width, height) = screen;
    let room = (width - 2.0 * SIDE, height - TOP - foot);
    let shown = count.min(MOST_TILES);

    if shown == 1 {
        let side = room.0.min(room.1);

        return vec![Tile {
            left: SIDE,
            top: TOP + room.1 - side,
            width: room.0,
            height: side,
        }];
    }

    let columns = if shown < CROWDED { 1 } else { 2 };
    let rows = shown.div_ceil(columns);
    let row_height = (room.1 - GAP * (rows as f64 - 1.0)) / rows as f64;
    let column_width = (room.0 - GAP * (columns as f64 - 1.0)) / columns as f64;

    (0..shown)
        .map(|place| {
            let (row, column) = (place / columns, place % columns);
            let is_alone = column == 0 && place + 1 == shown;

            Tile {
                left: SIDE + column as f64 * (column_width + GAP),
                top: TOP + row as f64 * (row_height + GAP),
                width: if is_alone { room.0 } else { column_width },
                height: row_height,
            }
        })
        .collect()
}

/// Where someone's tile is on the call page, from -1 (left, bottom) to 1 (right, top).
pub fn tile_place(place: usize, count: usize) -> (f64, f64) {
    let (width, height) = SCREEN;
    let shown = tiles(count.max(1), SCREEN, FOOT);

    shown.get(place).map_or((0.0, 0.0), |tile| {
        (
            (tile.left + tile.width / 2.0) / width * 2.0 - 1.0,
            1.0 - (tile.top + tile.height / 2.0) / height * 2.0,
        )
    })
}

fn icon(name: &str, size: f64, tint: u32) -> Node {
    node("image")
        .set("uri", format!("res://{name}"))
        .set("width", size)
        .set("height", size)
        .set("tint", tint)
}

fn color(person: &Person) -> u32 {
    ink::of(person.accent.as_deref()).unwrap_or(TILES[usize::from(person.shade) % TILES.len()])
}

fn face(person: &Person, size: f64) -> Node {
    let own = picture(avatar_uri(person), size, size, 9999.0)
        .set("placeholder", "res://rn_default_avatar_0");

    let Some(worn) = &person.decoration else {
        return own;
    };

    let frame = size * 1.2;
    let inset = (frame - size) / 2.0;

    node("stack")
        .set("width", frame)
        .set("height", frame)
        .with(
            own.set("absolute", true)
                .set("gravity", "top|start")
                .set("margin", [inset as f32, inset as f32, 0.0, 0.0]),
        )
        .with(
            picture(worn, frame, frame, 0.0)
                .set("absolute", true)
                .set("scale", "fit"),
        )
}

fn pill(id: &str, person: &Person, state: &InVoice) -> Node {
    let sign = |is_shown: bool, name: &str| is_shown.then(|| icon(name, 16.0, ink::WHITE));

    node("view")
        .set("accessibilityId", format!("tile-pill-{id}"))
        .set("accessibilityLabel", person.name.clone())
        .set("align", "center")
        .set("background", PILL)
        .set("clip", true)
        .set("direction", "row")
        .set("gap", 4.0)
        .set("height", 28.0)
        .set("maxWidth", "100%")
        .set("padding", [8.0, 0.0, 8.0, 0.0])
        .set("pressFeedback", "none")
        .set("radius", 8.0)
        .set("role", "button")
        .on(&["press"])
        .maybe(sign(state.muted, "ic_mana_microphone_slash"))
        .maybe(sign(state.deafened, "ic_mana_headphones_slash"))
        .with(
            label(person.name.clone(), 14.0, 600, 18.0, ink::WHITE)
                .set("maxLines", 1)
                .set("shrink", true),
        )
}

struct Seat {
    state: InVoice,
    is_ringing: bool,
}

fn tile(seat: &Seat, person: &Person, place: Tile, is_small: bool, is_speaking: bool) -> Node {
    let id = &seat.state.id;
    let size = if is_small { SMALL_FACE } else { FACE };
    let mut spoken = person.name.clone();

    for (is_shown, words) in [
        (seat.is_ringing, ", ringing"),
        (seat.state.muted, ", muted"),
        (seat.state.deafened, ", deafened"),
        (is_speaking, ", speaking"),
    ] {
        if is_shown {
            spoken.push_str(words);
        }
    }

    let middle = node("view")
        .set("direction", "row")
        .set("width", "fill")
        .set("height", "fill")
        .set("align", "center")
        .set("justify", "center")
        .with(face(person, size));

    let middle = if seat.is_ringing {
        middle.set("opacity", RINGING_OPACITY)
    } else {
        middle
    };

    let foot = node("view")
        .set("absolute", true)
        .set("align", "center")
        .set("direction", "column")
        .set("gravity", "top|start")
        .set("height", "fill")
        .set("justify", "end")
        .set("padding", [8.0, 0.0, 8.0, 8.0])
        .set("width", "fill")
        .with(pill(id, person, &seat.state));
    let ring = is_speaking.then(|| {
        node("stack")
            .set("absolute", true)
            .set("accessibilityId", "tile-speaking")
            .set("borderColor", SPEAKING)
            .set("borderWidth", RING_WIDTH)
            .set("gravity", "top|start")
            .set("height", "fill")
            .set("pointerEvents", "none")
            .set("radius", CORNER)
            .set("width", "fill")
    });

    node("stack")
        .set("key", format!("tile:{id}"))
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("margin", [place.left as f32, place.top as f32, 0.0, 0.0])
        .set("width", place.width)
        .set("height", place.height)
        .set("radius", CORNER)
        .set("clip", true)
        .set("background", color(person))
        .set("accessibilityId", format!("tile-clip-{id}"))
        .set("accessibilityLabel", spoken)
        .with(middle)
        .with(foot)
        .maybe(ring)
}

fn control(id: &str, name: &str, image: &str, background: u32, is_on: bool) -> Node {
    let (background, tint) = if is_on {
        (ink::WHITE, ink::PLAY)
    } else {
        (background, ink::WHITE)
    };

    node("view")
        .set("accessibilityId", id)
        .set("accessibilityLabel", name)
        .set("align", "center")
        .set("background", background)
        .set("direction", "row")
        .set("height", BUTTON)
        .set("justify", "center")
        .set("pressFeedback", "none")
        .set("radius", CORNER)
        .set("role", "button")
        .set("width", BUTTON)
        .on(&["press"])
        .with(icon(image, 24.0, tint))
}

fn controls(call: &Calling) -> Node {
    let mute = if call.is_muted {
        ("Unmute", "ic_mana_microphone_slash")
    } else {
        ("Mute", "ic_mana_microphone")
    };

    let deafen = if call.is_deafened {
        ("Undeafen", "ic_mana_headphones_slash")
    } else {
        ("Deafen", "ic_mana_headphones")
    };

    node("view")
        .set("align", "center")
        .set("direction", "row")
        .set("gap", BUTTON_GAP)
        .set("height", "fill")
        .set("justify", "between")
        .set("padding", [16.0, 0.0, 16.0, 0.0])
        .set("width", "fill")
        .with(control(
            "panel-mute",
            mute.0,
            mute.1,
            CONTROL,
            call.is_muted,
        ))
        .with(control(
            "call.deafen",
            deafen.0,
            deafen.1,
            CONTROL,
            call.is_deafened,
        ))
        .with(control(
            "call.chat",
            "Show Chat",
            "ic_mana_chat",
            CONTROL,
            false,
        ))
        .with(control(
            "panel-leave",
            "Disconnect",
            "ic_mana_phone_hang_up",
            HANG_UP,
            false,
        ))
}

fn floating(person: &Person, is_speaking: bool) -> Node {
    let mut window = node("stack")
        .set("accessibilityId", "voice.pip.expand")
        .set(
            "accessibilityLabel",
            format!("Return to call, {}", person.name),
        )
        .set("role", "button")
        .set("width", PIP)
        .set("height", PIP)
        .set("radius", CORNER)
        .set("clip", true)
        .set("background", color(person))
        .set(
            "borderColor",
            if is_speaking {
                SPEAKING
            } else {
                ink::BUTTON_LINE
            },
        )
        .set("borderWidth", if is_speaking { RING_WIDTH } else { 1.0 })
        .on(&["press"]);
    window = window.with(
        node("view")
            .set("direction", "row")
            .set("width", "fill")
            .set("height", "fill")
            .set("align", "center")
            .set("justify", "center")
            .with(face(person, PIP_FACE)),
    );

    node("stack")
        .set("accessibilityId", "voice.pip.global_container")
        .set("absolute", true)
        .set("gravity", "top|end")
        .set("margin", [0.0, PIP_TOP, PIP_SIDE, 0.0])
        .set("width", PIP)
        .set("height", PIP)
        .with(
            node("stack")
                .set("accessibilityId", "voice.pip.global")
                .set("width", "fill")
                .set("height", "fill")
                .with(window),
        )
}

fn round(id: &str, name: &str, image: &str, background: u32) -> Node {
    control(id, name, image, background, false).set("radius", 9999.0)
}

fn ringing_card(person: &Person) -> Node {
    let words = node("view")
        .set("direction", "column")
        .set("flex", 1.0)
        .set("align", "stretch")
        .with(label(person.name.clone(), 16.0, 600, 20.0, ink::PRIMARY).set("maxLines", 1))
        .with(label("Incoming Call\u{2026}", 14.0, 500, 18.0, ink::SUBTLE).set("maxLines", 1));
    let card = node("view")
        .set("accessibilityId", "call.incoming")
        .set(
            "accessibilityLabel",
            format!("Incoming call from {}", person.name),
        )
        .set("accessibilityKeepsChildren", true)
        .set("direction", "row")
        .set("align", "center")
        .set("gap", 12.0)
        .set("width", "fill")
        .set("padding", [16.0, 12.0, 16.0, 12.0])
        .set("radius", 24.0)
        .set("background", CARD)
        .set("borderColor", ink::BUTTON_LINE)
        .set("borderWidth", 1.0)
        .with(face(person, BUTTON))
        .with(words)
        .with(round(
            "call.decline",
            "Decline",
            "ic_mana_phone_hang_up",
            HANG_UP,
        ))
        .with(round(
            "call.accept",
            "Accept",
            "ic_mana_phone_call",
            SPEAKING,
        ));

    node("view")
        .set("absolute", true)
        .set("gravity", "top|start")
        .set("padding", [12.0, 59.0, 12.0, 0.0])
        .set("width", "fill")
        .set("align", "stretch")
        .with(card)
}

impl Composer<'_> {
    fn seats(&self, call: &Calling) -> Vec<Seat> {
        let mut seats: Vec<Seat> = self
            .snapshot
            .voices
            .get(&call.channel)
            .into_iter()
            .flatten()
            .map(|state| Seat {
                state: state.clone(),
                is_ringing: false,
            })
            .chain(call.ringing.iter().map(|id| Seat {
                state: InVoice {
                    id: id.clone(),
                    ..InVoice::default()
                },
                is_ringing: true,
            }))
            .collect();

        if seats.is_empty() {
            seats.push(Seat {
                state: InVoice {
                    id: ME.to_owned(),
                    muted: call.is_muted,
                    ..InVoice::default()
                },
                is_ringing: false,
            });
        }

        seats
    }

    fn caller(&self, id: &str) -> Person {
        self.view
            .me
            .as_ref()
            .filter(|_| id == ME)
            .map_or_else(|| self.snapshot.person(id), |me| me.person.clone())
    }

    fn screen(&self) -> (f64, f64) {
        let (width, height) = self.view.screen;

        if width > 0.0 && height > 0.0 {
            (width, height)
        } else {
            SCREEN
        }
    }

    /// Draws who is in the voice channel or the call, and its buttons.
    pub fn call_page(&mut self) {
        let Some(call) = self.view.call.clone().filter(|call| call.is_page) else {
            return;
        };

        let tree = self.tree;

        let Some(stage) = named(tree, "voice-stage-scale") else {
            return;
        };

        let seats = self.seats(&call);
        let is_alone = seats.len() == 1;
        let foot = if is_alone { FOOT } else { LOW_FOOT };
        let places = tiles(seats.len(), self.screen(), foot);
        let shown: Vec<Node> = seats
            .iter()
            .zip(&places)
            .map(|(seat, place)| {
                let person = self.caller(&seat.state.id);
                let is_speaking = call.speaking.contains(&seat.state.id);

                tile(seat, &person, *place, places.len() > CROWDED, is_speaking)
            })
            .collect();
        let grid = node("stack")
            .set("width", "fill")
            .set("height", "fill")
            .all(shown);
        self.replace(Some(stage), &[grid]);

        let name = self
            .snapshot
            .channel(&call.channel)
            .map(|channel| channel.name.clone())
            .unwrap_or_default();
        self.update(
            named(tree, "panel-title"),
            &[("accessibilityLabel", name.clone().into())],
        );
        self.update(named(tree, "panel-title-text"), &[("text", name.into())]);

        self.update(
            named(tree, "voice-header-gradient-rise"),
            &[("translateY", 0.0.into())],
        );

        if !is_alone {
            self.replace(named(tree, "voice-panel-floating-cta"), &[]);
        }

        if call.is_joined {
            let row = named(tree, "voice-panel-buttons").and_then(|holder| children(holder).next());
            self.replace(row, &[controls(&call)]);
        } else {
            for id in ["prejoin-mic", "prejoin-join", "prejoin-chat-slot"] {
                self.update(
                    named(tree, id),
                    &[
                        ("pointerEvents", "auto".into()),
                        ("accessibilityHidden", false.into()),
                    ],
                );
            }

            self.update(
                named(tree, "prejoin-mic"),
                &[(
                    "accessibilityLabel",
                    if call.is_muted { "Unmute" } else { "Mute" }.into(),
                )],
            );
        }
    }

    /// Keeps a call within reach on every other screen, and shows who calls.
    pub fn call_overlay(&mut self) {
        let window = self
            .view
            .call
            .as_ref()
            .filter(|call| !call.is_page)
            .map(|call| self.window(call));
        let card = self
            .view
            .incoming
            .as_ref()
            .map(|caller| ringing_card(&self.snapshot.contact(caller)));
        let shown: Vec<Node> = window.into_iter().chain(card).collect();

        if !shown.is_empty() {
            let kept = children(self.tree).filter_map(id_of).collect();
            self.fill(self.tree, kept, &shown);
        }
    }

    fn window(&self, call: &Calling) -> Node {
        let voices = self.snapshot.voices.get(&call.channel);
        let others = || voices.into_iter().flatten().filter(|state| state.id != ME);
        let shown = others()
            .find(|state| call.speaking.contains(&state.id))
            .or_else(|| others().next())
            .map_or(ME, |state| state.id.as_str());

        floating(
            &self.caller(shown),
            call.speaking.iter().any(|speaker| speaker == shown),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_stay_on_the_screen_without_touching() {
        for count in 1..=MOST_TILES {
            let shown = tiles(count, SCREEN, LOW_FOOT);
            assert_eq!(shown.len(), count);

            for (place, tile) in shown.iter().enumerate() {
                assert!(tile.left >= SIDE && tile.top >= TOP);
                assert!(tile.left + tile.width <= SCREEN.0 - SIDE + 0.01);
                assert!(tile.top + tile.height <= SCREEN.1 - LOW_FOOT + 0.01);

                for other in &shown[place + 1..] {
                    assert!(
                        other.top >= tile.top + tile.height || other.left >= tile.left + tile.width
                    );
                }
            }
        }
    }

    #[test]
    fn a_tile_is_heard_from_where_it_is() {
        let (left, top) = tile_place(0, 4);
        let (right, bottom) = tile_place(3, 4);

        assert!(left < 0.0 && right > 0.0 && top > bottom);
        assert!(tile_place(0, 1).0.abs() < 0.01);
    }
}
