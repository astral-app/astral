use std::collections::BTreeSet;

pub const HELPED_EMOJI: &str = "✅";
pub const SOLVED_TAG: &str = "solved";
pub const MARKABLE_MS: u64 = 14 * 86_400_000;
const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;
const SNOWFLAKE_TIME_SHIFT: u32 = 22;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ForumReply {
    pub author_id: String,
    pub author_bot: bool,
    pub marked_by_owner: bool,
}

pub fn solved_tag<'a>(tags: impl IntoIterator<Item = (&'a str, &'a str)>) -> Option<String> {
    tags.into_iter()
        .find(|(_, name)| name.trim().eq_ignore_ascii_case(SOLVED_TAG))
        .map(|(id, _)| id.to_owned())
}

pub fn helpers(owner_id: &str, solved: bool, replies: &[ForumReply]) -> BTreeSet<String> {
    replies
        .iter()
        .filter(|reply| !reply.author_bot && reply.author_id != owner_id)
        .filter(|reply| solved || reply.marked_by_owner)
        .map(|reply| reply.author_id.clone())
        .collect()
}

/// Who holds the credit of a thread. What was not read says nothing about the replies in it, so nobody loses theirs.
pub fn credited(
    previous: &BTreeSet<String>,
    found: BTreeSet<String>,
    read_whole_thread: bool,
) -> BTreeSet<String> {
    if read_whole_thread {
        return found;
    }

    found.union(previous).cloned().collect()
}

/// Whether the owner may still mark an answer, which changes nothing a list of threads shows.
pub fn may_be_marked(solved: bool, last_message_id: &str, now_ms: u64) -> bool {
    let sent_at = last_message_id
        .parse::<u64>()
        .map_or(0, |id| (id >> SNOWFLAKE_TIME_SHIFT) + DISCORD_EPOCH_MS);

    !solved && now_ms.saturating_sub(sent_at) < MARKABLE_MS
}

/// The items whose turn it is in a run, so that every one of them comes up again after the others.
pub fn turn<T>(items: &[T], run: usize, count: usize) -> impl Iterator<Item = &T> {
    let start = run
        .wrapping_mul(count)
        .checked_rem(items.len())
        .unwrap_or(0);

    items
        .iter()
        .cycle()
        .skip(start)
        .take(count.min(items.len()))
}

pub fn answers(helped_threads: usize, solved_issues: u64) -> u64 {
    u64::try_from(helped_threads)
        .unwrap_or(u64::MAX)
        .saturating_add(solved_issues)
}

pub fn issue_search(login: &str, repository: &str) -> String {
    format!(
        "repo:{repository} is:issue is:closed reason:completed commenter:{login} -author:{login}"
    )
}

pub fn with_thread(mut threads: Vec<String>, thread_id: &str, helped: bool) -> Vec<String> {
    threads.retain(|known| known != thread_id);

    if helped {
        threads.push(thread_id.to_owned());
    }

    threads
}
