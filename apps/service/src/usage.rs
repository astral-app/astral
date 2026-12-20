use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, Env, Request, Response, Result, RouteContext, Router};

use crate::account::{caller, signed_out};
use crate::api::{error, now_ms};

const DATABASE: &str = "INSTALLS";
const MAX_CHECK_IN_MINUTES: u64 = 15;
const MAX_DAY_MINUTES: u64 = 24 * 60;
const MINUTES_PER_HOUR: u64 = 60;
const DAY_MS: i64 = 86_400_000;
const MINUTE_MS: i64 = 60_000;
const MAX_REQUEST_BYTES: usize = 1024;

const READ_USAGE: &str =
    "SELECT minutes, day, day_minutes, checked_in_at FROM usage WHERE account_id = ?1";

const WRITE_USAGE: &str = "INSERT INTO usage (account_id, minutes, day, day_minutes, checked_in_at) VALUES (?1, ?2, ?3, ?4, ?5) \
     ON CONFLICT (account_id) DO UPDATE SET minutes = excluded.minutes, day = excluded.day, day_minutes = excluded.day_minutes, checked_in_at = excluded.checked_in_at";

pub struct Rank {
    pub name: &'static str,
    pub hours: u64,
    pub color: u32,
}

pub const RANKS: [Rank; 6] = [
    Rank {
        name: "Iron Rank",
        hours: 100,
        color: 0x008A_8D91,
    },
    Rank {
        name: "Bronze Rank",
        hours: 300,
        color: 0x00CD_7F32,
    },
    Rank {
        name: "Silver Rank",
        hours: 750,
        color: 0x00C0_C7D0,
    },
    Rank {
        name: "Gold Rank",
        hours: 1_500,
        color: 0x00F5_C542,
    },
    Rank {
        name: "Diamond Rank",
        hours: 3_000,
        color: 0x006F_E3FF,
    },
    Rank {
        name: "Transcendent Rank",
        hours: 6_000,
        color: 0x00E8_D7FF,
    },
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Usage {
    pub minutes: u64,
    pub day: i64,
    pub day_minutes: u64,
    pub checked_in_at: i64,
}

#[derive(Deserialize)]
struct CheckIn {
    minutes: u64,
}

pub fn credit(previous: Usage, reported: u64, now: i64) -> Usage {
    let day = now.div_euclid(DAY_MS);
    let day_minutes = if previous.day == day {
        previous.day_minutes
    } else {
        0
    };
    let elapsed = if previous.checked_in_at == 0 {
        MAX_CHECK_IN_MINUTES
    } else {
        u64::try_from((now - previous.checked_in_at) / MINUTE_MS).unwrap_or(0)
    };
    let credited = reported
        .min(MAX_CHECK_IN_MINUTES)
        .min(elapsed)
        .min(MAX_DAY_MINUTES.saturating_sub(day_minutes));

    if credited == 0 {
        return previous;
    }

    Usage {
        minutes: previous.minutes + credited,
        day,
        day_minutes: day_minutes + credited,
        checked_in_at: now,
    }
}

pub fn hours_of(minutes: u64) -> u64 {
    minutes / MINUTES_PER_HOUR
}

pub fn rank_of(hours: u64) -> Option<&'static Rank> {
    RANKS.iter().rev().find(|rank| hours >= rank.hours)
}

pub fn next_rank(hours: u64) -> Option<&'static Rank> {
    RANKS.iter().find(|rank| hours < rank.hours)
}

pub fn crossed(before: Usage, after: Usage) -> bool {
    rank_of(hours_of(before.minutes)).map(|rank| rank.hours)
        != rank_of(hours_of(after.minutes)).map(|rank| rank.hours)
}

pub fn summary(usage: Usage) -> Value {
    let hours = hours_of(usage.minutes);
    let rank = rank_of(hours);
    let next = next_rank(hours);

    json!({
        "minutes": usage.minutes,
        "hours": hours,
        "rank": rank.map(|rank| json!({ "name": rank.name, "hours": rank.hours, "color": rank.color })),
        "next": next.map(|rank| json!({ "name": rank.name, "hours": rank.hours, "color": rank.color })),
    })
}

pub fn read_check_in(body: &[u8]) -> Option<u64> {
    serde_json::from_slice::<CheckIn>(body)
        .ok()
        .map(|check_in| check_in.minutes)
}

async fn read_usage(database: &D1Database, account_id: &str) -> Result<Usage> {
    Ok(database
        .prepare(READ_USAGE)
        .bind(&[account_id.into()])?
        .first::<Usage>(None)
        .await?
        .unwrap_or_default())
}

async fn write_usage(database: &D1Database, account_id: &str, usage: Usage) -> Result<()> {
    database
        .prepare(WRITE_USAGE)
        .bind(&[
            account_id.into(),
            (usage.minutes as f64).into(),
            (usage.day as f64).into(),
            (usage.day_minutes as f64).into(),
            (usage.checked_in_at as f64).into(),
        ])?
        .run()
        .await?;

    Ok(())
}

pub async fn hours(env: &Env, account_id: &str) -> u64 {
    let read = async { read_usage(&env.d1(DATABASE)?, account_id).await };

    match read.await {
        Ok(usage) => hours_of(usage.minutes),
        Err(error) => {
            crate::linked_roles::console_error(&format!(
                "Failed to read the usage of {account_id}: {error}"
            ));
            0
        }
    }
}

async fn check_in(mut request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let body = request.bytes().await?;

    if body.len() > MAX_REQUEST_BYTES {
        return error("check_in_too_large", "The check-in is too large.", 413);
    }

    let Some(reported) = read_check_in(&body) else {
        return error("invalid_check_in", "Send { minutes }.", 400);
    };

    let database = context.d1(DATABASE)?;
    let before = read_usage(&database, &account.id).await?;
    let after = credit(before, reported, now_ms());

    if after != before {
        write_usage(&database, &account.id, after).await?;
    }

    if crossed(before, after)
        && let Err(error) = crate::linked_roles::refresh_account(&context.env, &account.id).await
    {
        crate::linked_roles::console_error(&format!(
            "Failed to push the new rank of {}: {error}",
            account.id
        ));
    }

    Response::from_json(&summary(after))
}

async fn current(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(account) = caller(&context.env, &request).await? else {
        return signed_out();
    };

    let usage = read_usage(&context.d1(DATABASE)?, &account.id).await?;

    Response::from_json(&summary(usage))
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .post_async("/v1/usage", check_in)
        .get_async("/v1/usage", current)
}
