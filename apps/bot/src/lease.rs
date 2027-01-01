use std::time::Duration;

use reqwest::Client;
use reqwest::header::AUTHORIZATION;

const ADDRESS: &str = "https://api.astral.llc/v1/bot/lease";
const RENEW: Duration = Duration::from_secs(5 * 60);
const PATIENCE: Duration = Duration::from_secs(5);

async fn renew(client: &Client, token: &str) -> reqwest::Result<()> {
    client
        .post(ADDRESS)
        .header(AUTHORIZATION, format!("Bot {token}"))
        .send()
        .await?
        .error_for_status()?;

    Ok(())
}

/// Gives the place back, so the stand-in is online again at once.
pub async fn release(token: &str) {
    let returned = Client::new()
        .delete(ADDRESS)
        .header(AUTHORIZATION, format!("Bot {token}"))
        .timeout(PATIENCE)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status);

    if let Err(error) = returned {
        eprintln!("Failed to tell astral-api that the bot stops: {error}");
    }
}

/// Tells astral-api that this bot is running, so the stand-in there stays offline.
pub async fn hold(token: String) {
    let client = Client::new();
    let mut ticks = tokio::time::interval(RENEW);

    loop {
        ticks.tick().await;

        if let Err(error) = renew(&client, &token).await {
            eprintln!("Failed to tell astral-api that the bot is running: {error}");
        }
    }
}
