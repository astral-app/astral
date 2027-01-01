use crate::account::{caller, signed_out};
use crate::linked_roles::{DISCORD_API, bearer, console_error, send_json};
use crate::mirror::{
    Channel, Guild, Member, Message, Mirror, Person, Thread, ThreadList, User, channel_list,
    everyone_reads, has_left, mentioned_roles, message, mirrored_post, newest_posts, person,
    profile, public_forums, server,
};
use crate::support_scan::GUILD;
use crate::{api, api::now_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use worker::{
    Delay, Env, Method, Request, Response, Result, RouteContext, Router, console_log, kv::KvStore,
};

pub const CRON: &str = "7-59/15 * * * *";

const MIRROR_KEY: &str = "mirror:server";
const PEOPLE_KEY: &str = "mirror:people:profiles";
const PROFILE_KEY: &str = "mirror:profile";
const PROFILE_SECONDS: u64 = 3600;
const MESSAGES_PER_CHANNEL: u32 = 40;
const MESSAGES_PER_POST: u32 = 50;
const ARCHIVED_POSTS: u32 = 10;
const POSTS_PER_RUN: usize = 10;
const CHANNELS_PER_RUN: usize = 12;
const PEOPLE_PER_RUN: usize = 18;
const LOOKUP_PAUSE: Duration = Duration::from_millis(400);
const PERSON_AGE_MS: i64 = 86_400_000;
const CACHE_SECONDS: u32 = 120;

#[derive(Serialize, Deserialize, Clone)]
struct KnownPerson {
    read_at: i64,
    person: Person,
}

type KnownPeople = BTreeMap<String, KnownPerson>;

async fn discord<T: serde::de::DeserializeOwned>(token: &str, path: &str) -> Result<T> {
    send_json(
        &format!("{DISCORD_API}{path}"),
        Method::Get,
        bearer(token, "Bot")?,
        None,
    )
    .await
}

fn people_in(history: &BTreeMap<String, Vec<Message>>) -> BTreeMap<String, User> {
    let named = |message: &Message| {
        let mut users = message.mentions.clone();
        users.push(message.author.clone());
        users
    };

    history
        .values()
        .flatten()
        .flat_map(|message| {
            let mut users = named(message);
            users.extend(
                message
                    .referenced_message
                    .as_deref()
                    .into_iter()
                    .flat_map(named),
            );
            users
        })
        .map(|user| (user.id.clone(), user))
        .collect()
}

async fn meet(token: &str, guild: &Guild, users: &BTreeMap<String, User>, known: &mut KnownPeople) {
    known.retain(|id, _| users.contains_key(id));

    let now = now_ms();
    let mut lookups = 0;

    for (id, user) in users {
        let current = known.get(id);
        let fresh = current.is_some_and(|person| now - person.read_at < PERSON_AGE_MS);

        if fresh {
            continue;
        }

        if lookups >= PEOPLE_PER_RUN {
            known.entry(id.clone()).or_insert_with(|| KnownPerson {
                read_at: 0,
                person: person(guild, user, None),
            });
            continue;
        }

        if lookups > 0 {
            Delay::from(LOOKUP_PAUSE).await;
        }

        lookups += 1;

        let member = discord::<Member>(token, &format!("/guilds/{GUILD}/members/{id}")).await;

        if let Err(error) = &member {
            console_error(&format!("Failed to read the mirrored member {id}: {error}"));
        }

        let answered = match &member {
            Ok(_) => true,
            Err(error) => has_left(&error.to_string()),
        };

        if !answered && current.is_some() {
            continue;
        }

        known.insert(
            id.clone(),
            KnownPerson {
                read_at: if answered { now } else { 0 },
                person: person(
                    guild,
                    member
                        .as_ref()
                        .ok()
                        .and_then(|member| member.user.as_ref())
                        .unwrap_or(user),
                    member.as_ref().ok(),
                ),
            },
        );
    }
}

async fn history(
    token: &str,
    guild: &Guild,
    channels: &[Channel],
) -> BTreeMap<String, Vec<Message>> {
    let mut found = BTreeMap::new();
    let readable = channels
        .iter()
        .filter(|channel| everyone_reads(guild, channel));

    for channel in readable.take(CHANNELS_PER_RUN) {
        if channel.last_message_id.is_none() {
            found.insert(channel.id.clone(), Vec::new());
            continue;
        }

        let path = format!(
            "/channels/{}/messages?limit={MESSAGES_PER_CHANNEL}",
            channel.id
        );

        match discord::<Vec<Message>>(token, &path).await {
            Ok(mut messages) => {
                messages.reverse();
                found.insert(channel.id.clone(), messages);
            }
            Err(error) => console_error(&format!(
                "Failed to read the mirrored channel {}: {error}",
                channel.id
            )),
        }
    }

    found
}

async fn posts(
    token: &str,
    guild: &Guild,
    channels: &[Channel],
    history: &mut BTreeMap<String, Vec<Message>>,
) -> Vec<Thread> {
    let forums = public_forums(guild, channels);
    let active = format!("/guilds/{GUILD}/threads/active");
    let archived = forums.iter().map(|forum| {
        format!(
            "/channels/{}/threads/archived/public?limit={ARCHIVED_POSTS}",
            forum.id
        )
    });
    let mut threads = Vec::new();

    for path in std::iter::once(active).chain(archived) {
        match discord::<ThreadList>(token, &path).await {
            Ok(list) => threads.extend(list.threads),
            Err(error) => console_error(&format!("Failed to read the posts at {path}: {error}")),
        }
    }

    console_log!(
        "Read {} forums and {} posts for the mirror",
        forums.len(),
        threads.len()
    );

    let mut shown = Vec::new();

    for post in newest_posts(threads, &forums, POSTS_PER_RUN) {
        let path = format!("/channels/{}/messages?limit={MESSAGES_PER_POST}", post.id);

        match discord::<Vec<Message>>(token, &path).await {
            Ok(mut messages) => {
                messages.reverse();
                history.insert(post.id.clone(), messages);
                shown.push(post);
            }
            Err(error) => console_error(&format!(
                "Failed to read the mirrored post {}: {error}",
                post.id
            )),
        }
    }

    shown
}

async fn known_people(store: &KvStore) -> Result<KnownPeople> {
    Ok(store.get(PEOPLE_KEY).json().await?.unwrap_or_default())
}

async fn sync_server(env: &Env) -> Result<()> {
    let token = env.secret("DISCORD_BOT_TOKEN")?.to_string();
    let store = env.kv("LINKS")?;
    let guild: Guild = discord(&token, &format!("/guilds/{GUILD}?with_counts=true")).await?;
    let channels: Vec<Channel> = discord(&token, &format!("/guilds/{GUILD}/channels")).await?;
    let mut history = history(&token, &guild, &channels).await;
    let posts = posts(&token, &guild, &channels, &mut history).await;
    let mut known = known_people(&store).await?;

    meet(&token, &guild, &people_in(&history), &mut known).await;

    let messages = history
        .iter()
        .map(|(channel, held)| {
            let shown = held.iter().filter_map(message).collect();

            (channel.clone(), shown)
        })
        .collect();
    let mirror = Mirror {
        synced_at: now_ms(),
        server: server(&guild),
        channels: channel_list(&guild, &channels),
        people: known
            .iter()
            .map(|(id, known)| (id.clone(), known.person.clone()))
            .collect(),
        roles: mentioned_roles(&guild, history.values().flatten()),
        messages,
        complete: history
            .iter()
            .filter(|(_, held)| held.len() < MESSAGES_PER_CHANNEL as usize)
            .map(|(channel, _)| channel.clone())
            .collect(),
        threads: posts.iter().map(mirrored_post).collect(),
    };

    store
        .put(MIRROR_KEY, serde_json::to_string(&mirror)?)?
        .execute()
        .await?;
    store
        .put(PEOPLE_KEY, serde_json::to_string(&known)?)?
        .execute()
        .await?;

    Ok(())
}

pub async fn sync(env: &Env) {
    if let Err(error) = sync_server(env).await {
        console_error(&format!("Failed to mirror the server {GUILD}: {error}"));
    }
}

async fn show(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(mirror) = context.kv("LINKS")?.get(MIRROR_KEY).text().await? else {
        return api::cors(
            &request,
            api::error("not_synced", "The server has not been read yet.", 503)?,
        );
    };
    let mut response = Response::ok(mirror)?;
    let headers = response.headers_mut();

    headers.set("content-type", "application/json; charset=utf-8")?;
    headers.set("cache-control", &format!("public, max-age={CACHE_SECONDS}"))?;

    api::cors(&request, response)
}

async fn read_profile(env: &Env, id: &str) -> Result<String> {
    let store = env.kv("LINKS")?;
    let key = format!("{PROFILE_KEY}:{id}");

    if let Some(known) = store.get(&key).text().await? {
        return Ok(known);
    }

    let token = env.secret("DISCORD_BOT_TOKEN")?.to_string();
    let guild: Guild = discord(&token, &format!("/guilds/{GUILD}")).await?;
    let mut member = discord::<Member>(&token, &format!("/guilds/{GUILD}/members/{id}"))
        .await
        .ok();
    let user = match member.as_mut().and_then(|member| member.user.take()) {
        Some(user) => user,
        None => discord::<User>(&token, &format!("/users/{id}")).await?,
    };
    let shown = serde_json::to_string(&profile(&guild, &user, member.as_ref()))?;

    store
        .put(&key, shown.as_str())?
        .expiration_ttl(PROFILE_SECONDS)
        .execute()
        .await?;

    Ok(shown)
}

async fn show_profile(request: Request, context: RouteContext<()>) -> Result<Response> {
    if request.method() == Method::Options {
        return api::preflight(&request);
    }

    let Some(account) = caller(&context.env, &request).await? else {
        return api::cors(&request, signed_out()?);
    };

    match read_profile(&context.env, &account.id).await {
        Ok(profile) => {
            let mut response = Response::ok(profile)?;
            let headers = response.headers_mut();

            headers.set("content-type", "application/json; charset=utf-8")?;
            headers.set("cache-control", "private, no-store")?;

            api::cors(&request, response)
        }
        Err(error) => {
            console_error(&format!(
                "Failed to read the profile of {}: {error}",
                account.id
            ));
            api::cors(
                &request,
                api::error("unavailable", "Discord did not answer.", 502)?,
            )
        }
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/v1/studio/server", show)
        .on_async("/v1/studio/profile", show_profile)
}
