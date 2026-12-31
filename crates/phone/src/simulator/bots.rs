use astral_core::support::interactions::{CONTROL, FORM};
use astral_mirror::{BotForm, Button, Choice, ControlRow, FIELD, FormField, Message, SUBMIT};
use serde_json::{Value, json};

use super::Simulator;
use crate::choices::{CHOICE, SHORT_CHOICE};

const BUTTON: u64 = 2;
const FEW_OPTIONS: usize = 4;
const LONG: u64 = 2;
const TEXT_FIELD: u64 = 4;
const LABEL: u64 = 18;
const LONGEST: i32 = 4000;

/// A bot's menu someone opened.
#[derive(Clone)]
pub struct AskedMenu {
    message: String,
    control: String,
    kind: u64,
    least: usize,
    most: usize,
    choice: Choice,
}

impl AskedMenu {
    fn takes_several(&self) -> bool {
        self.most != 1
    }

    fn pick(&mut self, option: &str) {
        let picked = &mut self.choice.picked;

        if picked.iter().any(|known| known == option) {
            picked.retain(|known| known != option);
        } else if picked.len() < self.most {
            picked.push(option.to_owned());
        }

        self.choice.submits = Some(picked.len() >= self.least);
    }
}

/// The field in a row, or the one a label names.
fn fields_in(part: &Value) -> Vec<FormField> {
    if part["type"] == LABEL {
        let mut named = field_of(&part["component"]);
        part["label"]
            .as_str()
            .unwrap_or_default()
            .clone_into(&mut named.label);

        return vec![named];
    }

    part["components"]
        .as_array()
        .into_iter()
        .flatten()
        .map(field_of)
        .collect()
}

fn field_of(field: &Value) -> FormField {
    let text = |name: &str| field[name].as_str().unwrap_or_default().to_owned();

    FormField {
        id: text("custom_id"),
        label: text("label"),
        placeholder: text("placeholder"),
        value: text("value"),
        long: field["style"] == LONG,
        required: field["required"] != false,
        limit: field["max_length"]
            .as_i64()
            .and_then(|limit| i32::try_from(limit).ok())
            .unwrap_or(LONGEST),
    }
}

impl Simulator {
    pub(super) fn menu_choice(&self) -> Option<Choice> {
        self.bot_menu.as_ref().map(|menu| menu.choice.clone())
    }

    fn shown_controls(&self, message: &str) -> Vec<ControlRow> {
        self.message_anywhere(message)
            .map(|message: Message| message.controls())
            .unwrap_or_default()
    }

    pub(super) fn press_control(&mut self, message: &str, control: &str) {
        let rows = self.shown_controls(message);
        let menu = rows
            .iter()
            .filter_map(|row| row.menu.as_ref())
            .find(|menu| menu.id == control && !menu.disabled);

        if let Some(menu) = menu {
            let page = if menu.options.len() > FEW_OPTIONS {
                CHOICE
            } else {
                SHORT_CHOICE
            };

            self.bot_menu = Some(AskedMenu {
                message: message.to_owned(),
                control: control.to_owned(),
                kind: menu.kind,
                least: menu.least,
                most: menu.most,
                choice: Choice {
                    title: menu.placeholder.clone(),
                    options: menu.options.clone(),
                    picked: menu.picked.clone(),
                    submits: (menu.most != 1).then_some(menu.picked.len() >= menu.least),
                    ..Choice::default()
                },
            });
            self.open(page);
            return;
        }

        let button = rows
            .iter()
            .flat_map(|row| &row.buttons)
            .find(|button| button.id == control && !button.disabled);

        match button {
            Some(Button { url: Some(url), .. }) => {
                self.effects.push(json!({ "kind": "open", "url": url }));
            }
            Some(_) => self.interact(
                CONTROL,
                message,
                &json!({ "component_type": BUTTON, "custom_id": control }),
            ),
            None => {}
        }
    }

    fn interact(&mut self, kind: u64, message: &str, data: &Value) {
        let bot = self
            .client
            .message(&self.channel, message)
            .map(|message| match &message["application_id"] {
                Value::Null => message["author"]["id"].clone(),
                application => application.clone(),
            })
            .unwrap_or_default();
        self.ask_bot(kind, &bot, message, data);
    }

    fn ask_bot(&mut self, kind: u64, bot: &Value, message: &str, data: &Value) {
        let body = json!({
            "type": kind,
            "nonce": self.server.fresh_id(),
            "application_id": bot,
            "guild_id": self.client.guild_of(&self.channel),
            "channel_id": self.channel,
            "message_id": message,
            "data": data,
        });
        self.discord_request("POST", "/interactions", &body);
        self.stale = true;
    }

    /// Hears what was picked in a bot's menu or form, and answers whether one was open.
    pub(super) fn answer_bot(&mut self, picked: &str) -> bool {
        if let Some(menu) = self.bot_menu.clone() {
            self.answer_menu(menu, picked);

            return true;
        }

        if self.bot_form.is_none() {
            return false;
        }

        if picked == SUBMIT {
            self.submit_bot_form();
        }

        true
    }

    fn answer_menu(&mut self, mut menu: AskedMenu, picked: &str) {
        let values = if !menu.takes_several() {
            vec![picked.to_owned()]
        } else if picked != SUBMIT {
            menu.pick(picked);
            self.bot_menu = Some(menu);
            self.stale = true;
            return;
        } else if menu.choice.submits == Some(true) {
            menu.choice.picked
        } else {
            return;
        };

        self.bot_menu = None;
        self.back();
        self.interact(
            CONTROL,
            &menu.message,
            &json!({ "component_type": menu.kind, "custom_id": menu.control, "values": values }),
        );
    }

    fn submit_bot_form(&mut self) {
        let Some(form) = self.bot_form.take_if(|form| form.is_complete()) else {
            return;
        };

        self.back();
        let rows: Vec<Value> = form
            .fields
            .iter()
            .map(|field| {
                json!({ "type": 1, "components": [
                    { "type": 4, "custom_id": field.id, "value": field.value },
                ] })
            })
            .collect();
        self.ask_bot(
            FORM,
            &json!(form.bot),
            "",
            &json!({ "custom_id": form.id, "components": rows }),
        );
    }

    pub(super) fn open_bot_form(&mut self, asked: &Value) {
        let fields = asked["components"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|part| part["type"] != LABEL || part["component"]["type"] == TEXT_FIELD)
            .flat_map(fields_in)
            .collect();
        self.bot_menu = None;
        self.bot_form = Some(BotForm {
            id: asked["custom_id"].as_str().unwrap_or_default().to_owned(),
            bot: asked["application"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            title: asked["title"].as_str().unwrap_or_default().to_owned(),
            fields,
        });
        self.open(CHOICE);
    }

    pub(super) fn fill_bot_form(&mut self, field: &str, text: &str) {
        let field = field.strip_prefix(FIELD).and_then(|id| {
            self.bot_form
                .as_mut()?
                .fields
                .iter_mut()
                .find(|field| field.id == id)
        });

        if let Some(field) = field {
            text.clone_into(&mut field.value);
            self.stale = true;
        }
    }

    /// Forgets a message only the phone's owner sees, which Discord never hears about.
    pub(super) fn dismiss_whisper(&mut self, message: &str) {
        let gone = json!({
            "op": 0, "t": "MESSAGE_DELETE",
            "d": { "id": message, "channel_id": self.channel, "guild_id": self.client.guild_of(&self.channel) },
        });
        self.receive(&gone);
    }

    /// Closes a bot's menu or form with the sheet that showed it.
    pub(super) fn forget_bots(&mut self) {
        self.bot_menu = None;
        self.bot_form = None;
    }
}
