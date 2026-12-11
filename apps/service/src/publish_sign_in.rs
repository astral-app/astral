use serde::{Deserialize, Serialize};
use worker::{Request, Response, Result, RouteContext, Router, Url};

use crate::api::origin_allowed;
use crate::linked_roles::{
    console_error, github_token, origin, page, put_state, query, random_state, redirect_with_state,
    take_state,
};

const STATE_PREFIX: &str = "publish";
const START_ROUTE: &str = "/github/publish";
const CALLBACK_ROUTE: &str = "/github/callback/publish";
const TOKEN_FRAGMENT: &str = "github-token";

#[derive(Serialize, Deserialize)]
struct PendingPublish {
    back_to: String,
}

pub fn return_allowed(back_to: &str) -> bool {
    Url::parse(back_to).is_ok_and(|url| {
        url.fragment().is_none() && origin_allowed(&url.origin().ascii_serialization())
    })
}

pub fn with_token(back_to: &str, token: &str) -> String {
    format!("{back_to}#{TOKEN_FRAGMENT}={token}")
}

fn refused(body: &str) -> Result<Response> {
    page("Publishing sign-in failed", body, 400)
}

async fn start(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(back_to) = query(&request, "return")?.filter(|url| return_allowed(url)) else {
        return refused("Open publishing from the astral studio.");
    };

    let state = random_state();
    put_state(
        &context.env,
        &format!("{STATE_PREFIX}:{state}"),
        serde_json::to_string(&PendingPublish { back_to })?,
    )
    .await?;
    let mut location = Url::parse("https://github.com/login/oauth/authorize")?;
    location.query_pairs_mut().extend_pairs([
        (
            "client_id",
            context.secret("GITHUB_CLIENT_ID")?.to_string().as_str(),
        ),
        (
            "redirect_uri",
            &format!("{}{CALLBACK_ROUTE}", origin(&request)?),
        ),
        ("state", &state),
    ]);

    redirect_with_state(location, &state)
}

async fn callback(request: Request, context: RouteContext<()>) -> Result<Response> {
    let Some(code) = query(&request, "code")? else {
        return refused("GitHub did not approve the sign-in.");
    };

    let Some(pending) = take_state::<PendingPublish>(&request, &context.env, STATE_PREFIX).await?
    else {
        return refused("This sign-in expired. Publish again from the studio.");
    };

    let redirect_uri = format!("{}{CALLBACK_ROUTE}", origin(&request)?);

    match github_token(&context.env, &code, &redirect_uri).await {
        Ok(token) => Response::redirect(Url::parse(&with_token(&pending.back_to, &token))?),
        Err(error) => {
            console_error(&format!(
                "Failed to sign in to GitHub for publishing: {error}"
            ));
            refused("GitHub refused the sign-in. Publish again from the studio.")
        }
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async(START_ROUTE, start)
        .get_async(CALLBACK_ROUTE, callback)
}
