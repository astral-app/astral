use astral_core::app::{
    self,
    touch_area::{self, Area, Finger, Phase},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::journal::{Cause, Control};
use crate::routes::Touch;
use crate::routes::{self, Pressed};
use crate::session::identified;
use crate::simulator::{Network, Simulator, label_of, locate, name_of};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TouchedFinger {
    pub id: u32,
    pub phase: TouchPhase,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TouchedArea {
    pub identifier: String,
    pub width: f64,
    pub height: f64,
}

const BACK: &str = "Back";
const FARTHEST: usize = 12;
const SNOWFLAKE_DIGITS: usize = 15;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Input {
    Tap {
        nodes: Vec<i32>,
    },
    Link {
        node: i32,
        link: String,
        text: String,
    },
    Hold {
        nodes: Vec<i32>,
    },
    Row {
        nodes: Vec<i32>,
        twice: bool,
    },
    Type {
        node: i32,
        text: String,
    },
    Submit {
        node: i32,
    },
    Slide {
        node: i32,
        value: f64,
    },
    Touch {
        area: TouchedArea,
        fingers: Vec<TouchedFinger>,
    },
    Dismiss {
        node: i32,
    },
    Back,
    Reply {
        message: String,
    },
    Scrolled {
        away: bool,
        past_new: bool,
        #[serde(default)]
        top: Option<String>,
        #[serde(default)]
        bottom: Option<String>,
    },
    Page {
        node: i32,
        page: usize,
    },
    Open {
        route: String,
    },
    Capture {
        cut: usize,
    },
    Network {
        mode: Network,
    },
    Busy {
        on: bool,
    },
    Account {
        second: bool,
    },
    Motion {
        reduced: bool,
    },
    Theme {
        theme: String,
        #[serde(default)]
        choice: Option<String>,
    },
    System {
        event: String,
    },
}

fn touch(area: TouchedArea, fingers: &[TouchedFinger]) -> bool {
    let fingers: Vec<Finger> = fingers
        .iter()
        .map(|finger| Finger {
            id: u64::from(finger.id),
            phase: match finger.phase {
                TouchPhase::Down => Phase::Down,
                TouchPhase::Move => Phase::Move,
                TouchPhase::Up => Phase::Up,
            },
            x: finger.x,
            y: finger.y,
        })
        .collect();

    touch_area::touched(0, &fingers, |_| {
        Some(Area {
            identifier: area.identifier,
            x: 0.0,
            y: 0.0,
            width: area.width,
            height: area.height,
        })
    })
}

fn lasting(identifier: &str) -> bool {
    let longest = identifier
        .split(|character: char| !character.is_ascii_digit())
        .map(str::len)
        .max();

    !identifier.is_empty() && longest.unwrap_or_default() < SNOWFLAKE_DIGITS
}

fn control(tree: &Value, pressed: &Pressed<'_>) -> Option<Control> {
    let node = i32::try_from(pressed.node["id"].as_i64()?).ok()?;

    std::iter::once(&pressed.node)
        .chain(pressed.above)
        .map(|around| routes::id_of(around))
        .filter(|identifier| lasting(identifier))
        .find_map(|identifier| {
            (0..=FARTHEST)
                .find(|after| identified(tree, identifier, false, *after) == Some(node))
                .map(|after| Control {
                    identifier: identifier.to_owned(),
                    after,
                })
        })
}

impl Simulator {
    fn touched(&mut self, nodes: &[i32], touch: Touch) -> Option<Cause> {
        let tree = self.phone().tree()?;

        let event = match touch {
            Touch::Tap => "press",
            Touch::Hold => "longPress",
        };

        let found = nodes.iter().find_map(|id| {
            let mut above = Vec::new();
            let node = locate(&tree, i64::from(*id), &mut above)?;
            above.reverse();

            let pressed = Pressed {
                node,
                above: &above,
            };

            (routes::looks_pressable(node, event) || routes::act(&pressed, touch).is_some())
                .then(|| (name_of(&pressed), control(&tree, &pressed)))
        });
        let (label, control) = found?;

        Some(match touch {
            Touch::Tap => Cause::Tap { label, control },
            Touch::Hold => Cause::Hold { label, control },
        })
    }

    fn way_back(&mut self) -> Option<Control> {
        let tree = self.phone().tree()?;

        identified(&tree, BACK, false, 0).map(|_| Control {
            identifier: BACK.to_owned(),
            after: 0,
        })
    }

    fn named(&mut self, node: i32) -> String {
        self.phone()
            .tree()
            .and_then(|tree| {
                locate(&tree, i64::from(node), &mut Vec::new())
                    .map(|node| label_of(node).to_owned())
            })
            .unwrap_or_default()
    }

    fn cause_of(&mut self, input: &Input) -> Option<Cause> {
        Some(match input {
            Input::Tap { nodes } => return self.touched(nodes, Touch::Tap),
            Input::Hold { nodes } => return self.touched(nodes, Touch::Hold),
            Input::Row { .. } | Input::Scrolled { .. } | Input::Page { .. } => return None,
            Input::Link { text, .. } => Cause::Tap {
                label: text.trim().to_owned(),
                control: None,
            },
            Input::Type { node, text } => {
                let label = self.named(*node);

                Cause::Type {
                    label,
                    text: text.clone(),
                }
            }
            Input::Submit { .. } => Cause::Submit,
            Input::Slide { node, value } => Cause::Slide {
                label: self.named(*node),
                value: *value,
            },
            Input::Touch { .. } => Cause::Phone,
            Input::Dismiss { .. } => Cause::Dismiss,
            Input::Back => Cause::Back {
                control: self.way_back(),
            },
            Input::Reply { .. } => Cause::Reply,
            Input::Open { route } => Cause::Open {
                route: route.clone(),
            },
            Input::Capture { cut } => Cause::Open {
                route: format!("capture {cut}"),
            },
            Input::Network { mode } => Cause::Condition {
                name: format!("network {}", mode.name()),
            },
            Input::Busy { on } => Cause::Condition {
                name: if *on { "busy phone" } else { "calm phone" }.to_owned(),
            },
            Input::Account { second } => Cause::Condition {
                name: if *second {
                    "the second account"
                } else {
                    "the first account"
                }
                .to_owned(),
            },
            Input::Motion { reduced } => Cause::Condition {
                name: if *reduced {
                    "less motion"
                } else {
                    "full motion"
                }
                .to_owned(),
            },
            Input::System { event } => Cause::Condition {
                name: event.clone(),
            },
            Input::Theme { theme, choice } => Cause::Condition {
                name: format!("theme {}", choice.as_ref().unwrap_or(theme)),
            },
        })
    }

    pub fn happen(&mut self, input: Input) -> bool {
        if self.journal().is_on() {
            let cause = self.cause_of(&input);
            self.note(cause);
        }

        self.note_step(&input);

        match input {
            Input::Tap { nodes } => return self.touch(&nodes, Touch::Tap),
            Input::Hold { nodes } => return self.touch(&nodes, Touch::Hold),
            Input::Row { nodes, twice } => return self.press_row(&nodes, twice),
            Input::Link { node, link, text } => return self.tap_link(node, &link, &text),
            Input::Slide { node, value } => return self.slide(node, value),
            Input::Touch { area, fingers } => return touch(area, &fingers),
            Input::Back => return self.back(),
            Input::Open { route } => return self.visit(&route),
            Input::Type { node, text } => self.type_into(node, &text),
            Input::Submit { node } => self.submit(node),
            Input::Dismiss { node } => self.dismiss(node),
            Input::Reply { message } => self.reply_to(&message),
            Input::Scrolled {
                away,
                past_new,
                top,
                bottom,
            } => self.scrolled(away, past_new, top.zip(bottom)),
            Input::Page { node, page } => self.turned_page(node, page),
            Input::Capture { cut } => self.open_captured(cut),
            Input::Theme { theme, choice } => self.set_theme(&theme, choice),
            Input::Network { mode } => self.set_network(mode),
            Input::Busy { on } => self.busy.set(on),
            Input::Account { second } => return self.switch_account(second),
            Input::Motion { reduced } => app::set_reduced_motion(reduced),
            Input::System { event } => self.announce(&event),
        }

        true
    }
}
