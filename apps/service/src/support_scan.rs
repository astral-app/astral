use crate::api::now_ms;
use crate::linked_roles::{DISCORD_API, bearer, console_error, send_json};

use crate::support::{
    ForumReply, HELPED_EMOJI, credited, helpers, may_be_marked, solved_tag, turn, with_thread,
};

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use worker::{Env, Method, Result, kv::KvStore};

pub(crate) const GUILD: &str = "1575508337838006282";
const SUPPORT_FORUM: &str = "1575508341092913212";
const THREADS_PER_RUN: usize = 6;
const REREAD_PER_RUN: usize = 3;
const RUN_INTERVAL_MS: u64 = 900_000;
const MESSAGES_PER_PAGE: usize = 100;
const PAGES_PER_THREAD: usize = 5;
const ARCHIVED_PAGE: u32 = 50;

#[derive(Deserialize)]
struct Tag {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Forum {
    #[serde(default)]
    available_tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Thread {
    id: String,
    parent_id: Option<String>,
    owner_id: Option<String>,
    last_message_id: Option<String>,
    #[serde(default)]
    applied_tags: Vec<String>,
}

#[derive(Deserialize)]
struct ThreadList {
    #[serde(default)]
    threads: Vec<Thread>,
}

#[derive(Deserialize)]
struct Author {
    id: String,
    #[serde(default)]
    bot: bool,
}

#[derive(Deserialize)]
struct Emoji {
    name: Option<String>,
}

#[derive(Deserialize)]
struct Reaction {
    emoji: Emoji,
}

#[derive(Deserialize)]
struct Message {
    id: String,
    author: Author,
    #[serde(default)]
    reactions: Vec<Reaction>,
}

#[derive(Deserialize)]
struct User {
    id: String,
}

#[derive(Serialize, Deserialize, Default)]
struct ScannedThread {
    last_message_id: String,
    solved: bool,
    helpers: BTreeSet<String>,
}

fn thread_key(thread_id: &str) -> String {
    format!("support-thread:{thread_id}")
}

pub fn user_key(discord_id: &str) -> String {
    format!("support-user:{discord_id}")
}

async fn discord<T: serde::de::DeserializeOwned>(token: &str, path: &str) -> Result<T> {
    send_json(
        &format!("{DISCORD_API}{path}"),
        Method::Get,
        bearer(token, "Bot")?,
        None,
    )
    .await
}

async fn forum_threads(token: &str) -> Result<Vec<Thread>> {
    let active: ThreadList = discord(token, &format!("/guilds/{GUILD}/threads/active")).await?;
    let archived: ThreadList = discord(
        token,
        &format!("/channels/{SUPPORT_FORUM}/threads/archived/public?limit={ARCHIVED_PAGE}"),
    )
    .await?;

    Ok(active
        .threads
        .into_iter()
        .chain(archived.threads)
        .filter(|thread| thread.parent_id.as_deref() == Some(SUPPORT_FORUM))
        .collect())
}

async fn marked_by_owner(
    token: &str,
    thread_id: &str,
    message: &Message,
    owner_id: &str,
) -> Result<bool> {
    if !message
        .reactions
        .iter()
        .any(|reaction| reaction.emoji.name.as_deref() == Some(HELPED_EMOJI))
    {
        return Ok(false);
    }

    let users: Vec<User> = discord(
        token,
        &format!(
            "/channels/{thread_id}/messages/{}/reactions/{}?limit=100",
            message.id,
            urlencoding(HELPED_EMOJI)
        ),
    )
    .await?;

    Ok(users.iter().any(|user| user.id == owner_id))
}

fn urlencoding(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

struct ReadMessages {
    messages: Vec<Message>,
    whole_thread: bool,
}

async fn read_messages(token: &str, thread_id: &str) -> Result<ReadMessages> {
    let mut messages: Vec<Message> = Vec::new();

    for _ in 0..PAGES_PER_THREAD {
        let before = messages
            .last()
            .map(|message| format!("&before={}", message.id))
            .unwrap_or_default();
        let page: Vec<Message> = discord(
            token,
            &format!("/channels/{thread_id}/messages?limit={MESSAGES_PER_PAGE}{before}"),
        )
        .await?;
        let last_page = page.len() < MESSAGES_PER_PAGE;
        messages.extend(page);

        if last_page {
            return Ok(ReadMessages {
                messages,
                whole_thread: true,
            });
        }
    }

    Ok(ReadMessages {
        messages,
        whole_thread: false,
    })
}

async fn replies(
    token: &str,
    thread_id: &str,
    owner_id: &str,
    messages: &[Message],
) -> Result<Vec<ForumReply>> {
    let mut found = Vec::with_capacity(messages.len());

    for message in messages {
        let candidate = !message.author.bot && message.author.id != owner_id;
        let marked = candidate && marked_by_owner(token, thread_id, message, owner_id).await?;
        found.push(ForumReply {
            author_id: message.author.id.clone(),
            author_bot: message.author.bot,
            marked_by_owner: marked,
        });
    }

    Ok(found)
}

async fn credit(
    store: &KvStore,
    thread_id: &str,
    before: &BTreeSet<String>,
    after: &BTreeSet<String>,
) -> Result<()> {
    for user in before.symmetric_difference(after) {
        let key = user_key(user);
        let threads = store
            .get(&key)
            .json::<Vec<String>>()
            .await?
            .unwrap_or_default();
        let updated = with_thread(threads, thread_id, after.contains(user));
        store
            .put(&key, serde_json::to_string(&updated)?)?
            .execute()
            .await?;
    }

    Ok(())
}

struct WatchedThread {
    id: String,
    owner_id: String,
    last_message_id: String,
    solved: bool,
    previous: ScannedThread,
}

impl WatchedThread {
    fn changed(&self) -> bool {
        self.previous.last_message_id != self.last_message_id || self.previous.solved != self.solved
    }
}

async fn watched_thread(
    store: &KvStore,
    thread: Thread,
    solved_id: Option<&str>,
) -> Result<Option<WatchedThread>> {
    let (Some(owner_id), Some(last_message_id)) = (thread.owner_id, thread.last_message_id) else {
        return Ok(None);
    };

    let solved = solved_id.is_some_and(|id| thread.applied_tags.iter().any(|tag| tag == id));
    let previous = store
        .get(&thread_key(&thread.id))
        .json::<ScannedThread>()
        .await?
        .unwrap_or_default();

    Ok(Some(WatchedThread {
        id: thread.id,
        owner_id,
        last_message_id,
        solved,
        previous,
    }))
}

async fn scan_thread(token: &str, store: &KvStore, thread: &WatchedThread) -> Result<()> {
    let read = read_messages(token, &thread.id).await?;
    let replies = replies(token, &thread.id, &thread.owner_id, &read.messages).await?;
    let before = &thread.previous.helpers;
    let found = helpers(&thread.owner_id, thread.solved, &replies);
    let helpers = credited(before, found, read.whole_thread);

    if !thread.changed() && helpers == *before {
        return Ok(());
    }

    credit(store, &thread.id, before, &helpers).await?;

    let scanned = ScannedThread {
        last_message_id: thread.last_message_id.clone(),
        solved: thread.solved,
        helpers,
    };

    store
        .put(&thread_key(&thread.id), serde_json::to_string(&scanned)?)?
        .execute()
        .await?;

    Ok(())
}

async fn scan_or_log(token: &str, store: &KvStore, thread: &WatchedThread) -> bool {
    let scanned = scan_thread(token, store, thread).await;

    if let Err(error) = &scanned {
        console_error(&format!(
            "Failed to scan support thread {}: {error}",
            thread.id
        ));
    }

    scanned.is_ok()
}

async fn watched_threads(
    token: &str,
    store: &KvStore,
    solved_id: Option<&str>,
) -> Result<Vec<WatchedThread>> {
    let mut watched = Vec::new();

    for thread in forum_threads(token).await? {
        let id = thread.id.clone();

        match watched_thread(store, thread, solved_id).await {
            Ok(thread) => watched.extend(thread),
            Err(error) => {
                console_error(&format!("Failed to look up support thread {id}: {error}"));
            }
        }
    }

    Ok(watched)
}

async fn scan_batch(env: &Env) -> Result<()> {
    let token = env.secret("DISCORD_BOT_TOKEN")?.to_string();
    let store = env.kv("LINKS")?;
    let forum: Forum = discord(&token, &format!("/channels/{SUPPORT_FORUM}")).await?;
    let solved_id = solved_tag(
        forum
            .available_tags
            .iter()
            .map(|tag| (tag.id.as_str(), tag.name.as_str())),
    );
    let now = u64::try_from(now_ms()).unwrap_or_default();
    let run = usize::try_from(now / RUN_INTERVAL_MS).unwrap_or_default();
    let (changed, mut waiting): (Vec<_>, Vec<_>) =
        watched_threads(&token, &store, solved_id.as_deref())
            .await?
            .into_iter()
            .partition(WatchedThread::changed);
    waiting.retain(|thread| may_be_marked(thread.solved, &thread.last_message_id, now));
    waiting.sort_unstable_by(|one, other| one.id.cmp(&other.id));

    let mut scanned = 0;

    for thread in &changed {
        if scanned >= THREADS_PER_RUN {
            break;
        }

        scanned += usize::from(scan_or_log(&token, &store, thread).await);
    }

    for thread in turn(&waiting, run, REREAD_PER_RUN) {
        scan_or_log(&token, &store, thread).await;
    }

    Ok(())
}

pub async fn helped_threads(store: &KvStore, discord_id: &str) -> usize {
    store
        .get(&user_key(discord_id))
        .json::<Vec<String>>()
        .await
        .ok()
        .flatten()
        .map_or(0, |threads| threads.len())
}

pub async fn scan(env: &Env) {
    if let Err(error) = scan_batch(env).await {
        console_error(&format!(
            "Failed to scan the support forum {SUPPORT_FORUM}: {error}"
        ));
    }
}
