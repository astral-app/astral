use serde_json::{Value, json};

use crate::permissions::MENTION_EVERYONE;
use crate::state::{World, is_private, mentioned, text};

const USER: &str = "<@";
const ROLE: &str = "<@&";

fn allows(allowed: &Value, kind: &str, id: &str) -> bool {
    let lists = |name: &str, wanted: &str| {
        allowed[name]
            .as_array()
            .is_some_and(|list| list.iter().any(|entry| entry == wanted))
    };

    !allowed.is_object() || lists("parse", kind) || lists(kind, id)
}

fn names_everyone(content: &str) -> bool {
    content.contains("@everyone") || content.contains("@here")
}

pub(crate) fn has_person(message: &Value, user: &str) -> bool {
    message["mentions"]
        .as_array()
        .is_some_and(|people| people.iter().any(|person| person["id"] == user))
}

impl World {
    pub(crate) fn roles_named(&self, channel: &str, content: &str) -> Vec<String> {
        let Some(guild) = self.guild_of(channel) else {
            return Vec::new();
        };

        let mut named = mentioned(content, ROLE);
        named.retain(|role| *role != guild && self.guilds[&guild].roles.contains_key(role));

        named
    }

    fn may_ping_all(&self, channel: &str, author: &str) -> bool {
        self.channels.get(channel).is_some_and(is_private)
            || self.permissions(author, channel) & MENTION_EVERYONE != 0
    }

    fn is_mentionable(&self, channel: &str, role: &str) -> bool {
        self.guild_of(channel)
            .and_then(|guild| self.guilds.get(&guild))
            .and_then(|guild| guild.roles.get(role))
            .is_some_and(|role| role["mentionable"] == true)
    }

    /// Writes whom a message reaches into it, as far as its author may reach them.
    pub(crate) fn address(&self, message: &mut Value, allowed: &Value) {
        let content = text(message, "content").to_owned();
        let channel = text(message, "channel_id").to_owned();
        let pings_all = self.may_ping_all(&channel, text(&message["author"], "id"));
        let people: Vec<&Value> = mentioned(&content, USER)
            .iter()
            .filter(|id| allows(allowed, "users", id))
            .filter_map(|id| self.users.get(id))
            .collect();
        let roles: Vec<String> = self
            .roles_named(&channel, &content)
            .into_iter()
            .filter(|role| pings_all || self.is_mentionable(&channel, role))
            .filter(|role| allows(allowed, "roles", role))
            .collect();

        message["mentions"] = json!(people);
        message["mention_roles"] = json!(roles);
        message["mention_everyone"] =
            json!(pings_all && names_everyone(&content) && allows(allowed, "everyone", ""));
    }

    pub(crate) fn address_after_edit(&self, message: &mut Value, before: &Value, allowed: &Value) {
        self.address(message, allowed);
        let answered = &before["referenced_message"]["author"];

        if answered.is_object()
            && has_person(before, text(answered, "id"))
            && !has_person(message, text(answered, "id"))
            && let Some(mentions) = message["mentions"].as_array_mut()
        {
            mentions.push(answered.clone());
        }
    }

    pub(crate) fn names(&self, message: &Value, user: &str) -> bool {
        has_person(message, user) || self.names_role_of(message, user)
    }

    fn names_role_of(&self, message: &Value, user: &str) -> bool {
        let Some(guild) = self.guild_of(text(message, "channel_id")) else {
            return false;
        };

        let worn = self.worn_roles(&guild, user);

        message["mention_roles"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|role| worn.iter().any(|own| role == own.as_str()))
    }

    pub(crate) fn mentions_me(&self, message: &Value) -> bool {
        message["mention_everyone"] == true || self.names(message, &self.me)
    }

    pub(crate) fn pings_me(&self, message: &Value) -> bool {
        let channel = text(message, "channel_id");

        let suppressed = |what: &str| {
            self.guild_of(channel)
                .and_then(|guild| self.guild_settings.get(&guild))
                .is_some_and(|settings| settings[what] == true)
        };

        self.channels.get(channel).is_some_and(is_private)
            || has_person(message, &self.me)
            || (message["mention_everyone"] == true && !suppressed("suppress_everyone"))
            || (self.names_role_of(message, &self.me) && !suppressed("suppress_roles"))
    }
}
