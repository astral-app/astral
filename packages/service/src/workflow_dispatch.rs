use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Result};

use crate::linked_roles::USER_AGENT;

pub const HOURLY: &str = "0 * * * *";
const BETA_DISPATCH: &str =
    "https://api.github.com/repos/astral-app/astral/actions/workflows/beta.yml/dispatches";
const TOKEN: &str = "GITHUB_DISPATCH_TOKEN";

pub async fn cut_beta(env: &Env) {
    if let Err(error) = dispatch(env).await {
        worker::console_error!("Failed to dispatch the beta workflow beta.yml: {error}");
    }
}

async fn dispatch(env: &Env) -> Result<()> {
    let token = env.secret(TOKEN)?.to_string();
    let headers = Headers::new();
    headers.set("Authorization", &format!("Bearer {token}"))?;
    headers.set("Accept", "application/vnd.github+json")?;
    headers.set("User-Agent", USER_AGENT)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(r#"{"ref":"main"}"#.into()));
    let mut response = Fetch::Request(Request::new_with_init(BETA_DISPATCH, &init)?)
        .send()
        .await?;
    if response.status_code() == 204 {
        return Ok(());
    }
    Err(worker::Error::RustError(format!(
        "GitHub answered {}: {}",
        response.status_code(),
        response.text().await.unwrap_or_default()
    )))
}
