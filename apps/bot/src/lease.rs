use std::time::Duration;

use reqwest::Client;
use reqwest::header::AUTHORIZATION;

const ADDRESS: &str = "https://api.astral.llc/v1/bot/lease";
const RENEW: Duration = Duration::from_secs(5 * 60);

async fn renew(client: &Client, token: &str) -> reqwest::Result<()> {
    client
        .post(ADDRESS)
        .header(AUTHORIZATION, format!("Bot {token}"))
        .send()
        .await?
        .error_for_status()?;

    Ok(())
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
