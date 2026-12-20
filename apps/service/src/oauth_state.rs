use worker::{Env, Result};

use crate::api::now_ms;

const DATABASE: &str = "INSTALLS";
const TTL_MS: i64 = 600_000;

const PUT: &str = "INSERT INTO oauth_states (key, value, expires_at) VALUES (?1, ?2, ?3) \
     ON CONFLICT (key) DO UPDATE SET value = excluded.value, expires_at = excluded.expires_at";

const READ: &str = "SELECT value FROM oauth_states WHERE key = ?1 AND expires_at > ?2";
const DELETE: &str = "DELETE FROM oauth_states WHERE key = ?1";
const FORGET_EXPIRED: &str = "DELETE FROM oauth_states WHERE expires_at <= ?1";

pub async fn put(env: &Env, key: &str, value: &str) -> Result<()> {
    env.d1(DATABASE)?
        .prepare(PUT)
        .bind(&[
            key.into(),
            value.into(),
            ((now_ms() + TTL_MS) as f64).into(),
        ])?
        .run()
        .await?;

    Ok(())
}

pub async fn read(env: &Env, key: &str) -> Result<Option<String>> {
    env.d1(DATABASE)?
        .prepare(READ)
        .bind(&[key.into(), (now_ms() as f64).into()])?
        .first::<String>(Some("value"))
        .await
}

pub async fn take(env: &Env, key: &str) -> Result<Option<String>> {
    let value = read(env, key).await?;

    if value.is_some() {
        env.d1(DATABASE)?
            .prepare(DELETE)
            .bind(&[key.into()])?
            .run()
            .await?;
    }

    Ok(value)
}

pub async fn forget_expired(env: &Env) {
    let forgotten = async {
        env.d1(DATABASE)?
            .prepare(FORGET_EXPIRED)
            .bind(&[(now_ms() as f64).into()])?
            .run()
            .await
    };

    if let Err(failure) = forgotten.await {
        crate::linked_roles::console_error(&format!(
            "Failed to forget expired sign-in states: {failure}"
        ));
    }
}
