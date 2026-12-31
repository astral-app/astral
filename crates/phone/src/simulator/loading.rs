use std::collections::BTreeSet;

use astral_mirror::InView;
use astral_world::{Page, ids, is_private, is_thread};
use serde_json::{Value, json};

use super::connection::{Fate, LOST_ON_THE_WAY};

use super::{
    CHAT, DIRECT, FORUM, NOTIFICATIONS_PAGE, POST, PROFILE, SEARCH, SEARCH_RESULTS, Simulator,
};

/// How many messages Discord asks for at once.
const PAGE: usize = 50;

/// Older messages are asked for when this few are left above the ones in view.
const NEAR_TOP: usize = 10;

const MENTIONS: usize = 25;
const PRELOADED_AT_ONCE: usize = 100;
const DETAILS: [&str; 3] = ["members", "dm.details", "thread.details"];

type Arrived = Box<dyn FnOnce(&mut Simulator, Option<Value>) + Send>;

/// Something the app asked Discord for that is still on its way.
struct Coming {
    due_ms: f64,
    asked: Asked,
    arrived: Arrived,
}

struct Asked {
    method: &'static str,
    route: String,
    body: Value,
}

impl Asked {
    fn get(route: String) -> Asked {
        Asked {
            method: "GET",
            route,
            body: Value::Null,
        }
    }

    fn post(route: String, body: Value) -> Asked {
        Asked {
            method: "POST",
            route,
            body,
        }
    }
}

#[derive(Default)]
pub(super) struct Loading {
    coming: Vec<Coming>,
    chats: BTreeSet<String>,
}

fn messages_in(answer: &Value) -> Vec<Value> {
    answer
        .as_array()
        .into_iter()
        .flatten()
        .filter(|message| message["id"].is_string())
        .cloned()
        .collect()
}

fn found_in(tab: &Value) -> impl Iterator<Item = Value> {
    tab["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|context| context.get(0).cloned())
}

impl Simulator {
    /// Asks Discord for something the app shows. The answer takes as long as the connection does.
    fn ask(
        &mut self,
        asked: Asked,
        arrived: impl FnOnce(&mut Simulator, Option<Value>) + Send + 'static,
    ) {
        let delay = self.connection.network.delay_ms();
        self.ask_after(delay, asked, Box::new(arrived));
    }

    fn ask_after(&mut self, delay: f64, asked: Asked, arrived: Arrived) {
        if delay > 0.0 || self.connection.is_offline() {
            self.loading.coming.push(Coming {
                due_ms: self.now_ms + delay,
                asked,
                arrived,
            });
        } else {
            self.carry(asked, arrived);
        }
    }

    fn carry(&mut self, asked: Asked, arrived: Arrived) {
        let again = Asked {
            method: asked.method,
            route: asked.route.clone(),
            body: asked.body.clone(),
        };

        self.request_then(
            asked.method,
            &asked.route,
            &asked.body,
            move |simulator, answer| {
                let told = answer
                    .as_ref()
                    .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok());
                let status = answer.map(|answer| answer.status);
                let wait = told
                    .as_ref()
                    .and_then(|told| told["retry_after"].as_f64())
                    .filter(|_| status == Some(429));

                if let Some(wait) = wait {
                    simulator.ask_after((wait * 1000.0).max(1.0), again, arrived);
                } else {
                    arrived(
                        simulator,
                        told.filter(|_| status.is_some_and(|status| (200..300).contains(&status))),
                    );
                }

                simulator.stale = true;
            },
        );
    }

    /// Brings what the app asked for and is due by now.
    pub(super) fn bring_loaded(&mut self) {
        if self.connection.is_offline() {
            return;
        }

        let now_ms = self.now_ms;
        let (due, later) = std::mem::take(&mut self.loading.coming)
            .into_iter()
            .partition::<Vec<_>, _>(|coming| coming.due_ms <= now_ms);
        self.loading.coming = later;

        for Coming { asked, arrived, .. } in due {
            if self.connection.fate() == Fate::Answered {
                self.carry(asked, arrived);
            } else {
                self.tell_loss(asked.method, &asked.route, LOST_ON_THE_WAY);
                let delay = self.connection.network.delay_ms();
                self.ask_after(delay, asked, arrived);
            }
        }
    }

    /// Forgets what is on its way, for an account that is no longer signed in.
    pub(super) fn stop_loading(&mut self) {
        self.loading = Loading::default();
    }

    /// Asks for what a page shows that the app does not know from connecting.
    pub(super) fn load_page(&mut self, route: &str) {
        match route {
            CHAT | DIRECT | POST => self.load_chat(),
            FORUM => self.load_posts(),
            PROFILE => self.load_profile(),
            SEARCH | SEARCH_RESULTS => self.load_found(),
            NOTIFICATIONS_PAGE => self.load_mentions(),
            _ if DETAILS.contains(&route) => {
                self.load_pins();
                self.load_found();
                self.load_threads();
            }
            _ => {}
        }
    }

    fn load_chat(&mut self) {
        let page = Page::newest(&self.channel, PAGE);
        self.ask_for(page);
    }

    fn ask_for(&mut self, page: Page) {
        if page.channel.is_empty() || !self.loading.chats.insert(page.channel.clone()) {
            return;
        }

        self.ask(Asked::get(page.route()), move |simulator, answer| {
            simulator.loading.chats.remove(&page.channel);

            let Some(answer) = answer else {
                simulator.client.give_up_loading(&page.channel);
                return;
            };

            let rows = simulator.client.receive_page(&page, &messages_in(&answer));
            simulator.store.write(&rows);
        });
    }

    /// Loads the open chat when something else than opening it brought it up.
    pub(super) fn keep_loaded(&mut self) {
        let is_reading = matches!(self.route(), Some(CHAT | DIRECT | POST));

        if is_reading && self.client.oldest_loaded(&self.channel).is_none() {
            self.load_chat();
        }
    }

    /// Asks for older messages when the oldest ones the app has come into view.
    pub(super) fn load_older(&mut self) {
        let InView::Between(top, _) = &self.reading.in_view else {
            return;
        };

        let Some(oldest) = self
            .client
            .oldest_loaded(&self.channel)
            .filter(|oldest| *oldest > 0)
        else {
            return;
        };

        let top = ids::number(top);
        let above = self
            .client
            .messages
            .get(&self.channel)
            .map_or(0, |messages| {
                messages.range(oldest..top.max(oldest)).count()
            });

        if above < NEAR_TOP {
            self.ask_for(Page {
                channel: self.channel.clone(),
                before: Some(oldest.to_string()),
                limit: PAGE,
            });
        }
    }

    /// Asks for the newest message of every private chat, for the list of them.
    pub(super) fn preload_directs(&mut self) {
        let directs: Vec<String> = self
            .client
            .channels
            .iter()
            .filter(|(_, channel)| is_private(channel))
            .map(|(id, _)| id.clone())
            .collect();

        for some in directs.chunks(PRELOADED_AT_ONCE) {
            self.ask(
                Asked::post(
                    "/channels/preload-messages".to_owned(),
                    json!({ "channel_ids": some }),
                ),
                |simulator, answer| simulator.learn(&messages_in(&answer.unwrap_or_default())),
            );
        }
    }

    fn learn(&mut self, messages: &[Value]) {
        let rows = self.client.learn(messages);
        self.store.write(&rows);
    }

    fn threads_here(&self) -> Vec<String> {
        self.client
            .channels
            .iter()
            .filter(|(_, channel)| {
                is_thread(channel) && channel["parent_id"] == self.channel.as_str()
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn load_posts(&mut self) {
        let posts = self.threads_here();

        if posts.is_empty() {
            return;
        }

        self.ask(
            Asked::post(
                format!("/channels/{}/post-data", self.channel),
                json!({ "thread_ids": posts }),
            ),
            |simulator, answer| {
                let answer = answer.unwrap_or_default();
                let first: Vec<Value> = answer["threads"]
                    .as_object()
                    .into_iter()
                    .flat_map(|posts| posts.values())
                    .map(|post| post["first_message"].clone())
                    .filter(Value::is_object)
                    .collect();
                simulator.learn(&first);
            },
        );
        self.load_threads();
    }

    fn load_threads(&mut self) {
        if self.threads_here().is_empty() {
            return;
        }

        self.ask(
            Asked::get(format!(
                "/channels/{}/threads/search?sort_by=last_message_time&sort_order=desc&limit=25",
                self.channel
            )),
            |simulator, answer| {
                let answer = answer.unwrap_or_default();

                for name in ["first_messages", "most_recent_messages"] {
                    simulator.learn(&messages_in(&answer[name]));
                }
            },
        );
    }

    fn load_profile(&mut self) {
        let Some(person) = self.person.clone().or_else(|| self.pressed_author()) else {
            return;
        };

        let server = self.client.guild_of(&self.channel);
        let of_server = server.map_or(String::new(), |guild| format!("&guild_id={guild}"));
        let route = format!(
            "/users/{person}/profile?with_mutual_guilds=true&with_mutual_friends=true{of_server}"
        );

        self.ask(Asked::get(route), move |simulator, answer| {
            if let Some(profile) = answer {
                simulator.client.receive_profile(&person, &profile);
            }
        });
    }

    fn load_pins(&mut self) {
        let route = format!("/channels/{}/messages/pins?limit={PAGE}", self.channel);

        self.ask(Asked::get(route), |simulator, answer| {
            let answer = answer.unwrap_or_default();
            let pinned: Vec<Value> = answer["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|item| item["message"].clone())
                .filter(Value::is_object)
                .collect();
            simulator.learn(&pinned);
        });
    }

    fn load_mentions(&mut self) {
        let route = format!("/users/@me/mentions?limit={MENTIONS}&roles=true&everyone=true");

        self.ask(Asked::get(route), |simulator, answer| {
            simulator.learn(&messages_in(&answer.unwrap_or_default()));
        });
    }

    /// Searches the open chat for what is typed, once for every tab of the page.
    pub(super) fn load_found(&mut self) {
        let is_typed = !self.search.query.trim().is_empty();
        let filters = self.search_filters();

        let of_tab = |has: &[&str]| {
            let mut tab = filters.clone();

            if !has.is_empty() {
                tab["has"] = json!(has);
            }

            tab
        };

        let mut tabs = json!({
            "media": of_tab(&["image", "video"]),
            "links": of_tab(&["link"]),
            "files": of_tab(&["file"]),
        });

        if is_typed {
            tabs["messages"] = of_tab(&[]);
        } else {
            tabs["pins"] = json!({ "pinned": true });
        }

        let server = self.client.guild_of(&self.channel);

        let (place, mut body) = match server {
            Some(guild) => (
                format!("guilds/{guild}"),
                json!({ "channel_ids": [self.channel] }),
            ),
            None => (format!("channels/{}", self.channel), json!({})),
        };

        body["tabs"] = tabs;

        self.ask(
            Asked::post(format!("/{place}/messages/search/tabs"), body),
            |simulator, answer| {
                let answer = answer.unwrap_or_default();
                let found: Vec<Value> = answer["tabs"]
                    .as_object()
                    .into_iter()
                    .flat_map(|tabs| tabs.values())
                    .flat_map(found_in)
                    .collect();
                simulator.learn(&found);
            },
        );
    }

    fn search_filters(&self) -> Value {
        let mut filters = json!({});
        let mut words = Vec::new();
        let mut has = Vec::new();
        let mut authors = Vec::new();

        for word in self.search.query.split_whitespace() {
            let typed = word.to_lowercase();

            if let Some(thing) = typed.strip_prefix("has:") {
                has.push(thing.to_owned());
            } else if let Some(name) = typed.strip_prefix("from:") {
                authors.extend(self.people_named(name));
            } else {
                words.push(word);
            }
        }

        if !words.is_empty() {
            filters["content"] = json!(words.join(" "));
        }

        if !has.is_empty() {
            filters["has"] = json!(has);
        }

        if !authors.is_empty() {
            filters["author_id"] = json!(authors);
        }

        filters
    }

    fn people_named(&self, name: &str) -> Vec<String> {
        self.client
            .users
            .values()
            .filter(|user| {
                ["username", "global_name"].iter().any(|field| {
                    user[*field]
                        .as_str()
                        .is_some_and(|known| known.to_lowercase().starts_with(name))
                })
            })
            .filter_map(|user| user["id"].as_str().map(str::to_owned))
            .collect()
    }
}
