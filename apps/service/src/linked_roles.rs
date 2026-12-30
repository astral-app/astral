use crate::github_account::GitHubAccount;
use crate::roles::{Contribution, Standing};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use worker::{
    Env, Fetch, Headers, Method, Request, RequestInit, Response, Result, RouteContext, Router, Url,
    kv::KvStore,
};

pub(crate) const DISCORD_API: &str = "https://discord.com/api/v10";
const GITHUB_API: &str = "https://api.github.com";
pub(crate) const REPOSITORY: &str = "astral-app/astral";
pub(crate) const USER_AGENT: &str = "astral-api";
const STATE_COOKIE: &str = "astral_oauth_state";
const STATE_TTL_SECONDS: u64 = 600;
const TOKEN_REFRESH_MARGIN_MS: f64 = 3_600_000.0;
const REFRESH_BATCH: u64 = 3;
const MAX_PULL_REQUEST_PAGES: usize = 4;
const PUSH_ATTEMPTS: usize = 2;
const BOOLEAN_EQUAL: u8 = 7;
const INTEGER_AT_LEAST: u8 = 2;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct DiscordTokens {
    pub(crate) access_token: String,
    refresh_token: String,
    expires_at: f64,
}

#[derive(Serialize, Deserialize)]
struct PendingLink {
    discord_id: String,
    discord: DiscordTokens,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Link {
    discord_id: String,
    #[serde(flatten)]
    github: GitHubAccount,
    github_token: String,
    discord: DiscordTokens,
}

#[derive(Deserialize)]
struct DiscordTokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: f64,
}

#[derive(Deserialize)]
struct GitHubTokenResponse {
    access_token: Option<String>,
}

#[derive(Deserialize)]
struct DiscordUser {
    id: Option<String>,
}

pub(crate) fn random_state() -> String {
    let mut bytes = [0u8; 24];
    getrandom::getrandom(&mut bytes).expect("the runtime provides randomness");

    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn now_ms() -> f64 {
    worker::Date::now().as_millis() as f64
}

pub(crate) fn origin(request: &Request) -> Result<String> {
    let url = request.url()?;

    Ok(url.origin().ascii_serialization())
}

pub(crate) fn query(request: &Request, name: &str) -> Result<Option<String>> {
    Ok(request
        .url()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned()))
}

pub(crate) fn cookie_state(request: &Request) -> Result<Option<String>> {
    let cookies = request.headers().get("cookie")?.unwrap_or_default();

    Ok(cookies
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == STATE_COOKIE)
        .map(|(_, value)| value.to_owned()))
}

pub(crate) fn redirect_with_state(location: Url, state: &str) -> Result<Response> {
    let headers = Headers::new();
    headers.set("location", location.as_str())?;
    headers.set(
        "set-cookie",
        &format!(
            "{STATE_COOKIE}={state}; Max-Age={STATE_TTL_SECONDS}; Path=/; HttpOnly; Secure; SameSite=Lax"
        ),
    )?;

    Ok(Response::empty()?.with_status(302).with_headers(headers))
}

pub(crate) fn page(title: &str, body: &str, status: u16) -> Result<Response> {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><link rel=\"icon\" type=\"image/svg+xml\" href=\"https://astral.llc/favicon.svg\"><title>{title}</title><style>body{{font-family:system-ui;background:#111214;color:#f2f3f5;display:grid;place-items:center;min-height:90vh;margin:0}}main{{max-width:28rem;padding:2rem;text-align:center}}</style></head><body><main><h1>{title}</h1><p>{body}</p></main></body></html>"
    );

    Ok(Response::from_html(html)?.with_status(status))
}

fn failure(body: &str) -> Result<Response> {
    page("Linking failed", body, 400)
}

pub(crate) async fn send_json<T: DeserializeOwned>(
    url: &str,
    method: Method,
    headers: Headers,
    body: Option<String>,
) -> Result<T> {
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers);

    if let Some(body) = body {
        init.with_body(Some(body.into()));
    }

    let mut response = Fetch::Request(Request::new_with_init(url, &init)?)
        .send()
        .await?;

    if !(200..300).contains(&response.status_code()) {
        let detail = response.text().await.unwrap_or_default();
        return Err(format!("{url} answered {}: {detail}", response.status_code()).into());
    }

    response.json().await
}

fn form(pairs: &[(&str, &str)]) -> String {
    let mut serializer = Url::parse("https://form.invalid").expect("static url");
    serializer.query_pairs_mut().extend_pairs(pairs);

    serializer.query().unwrap_or_default().to_owned()
}

fn form_headers() -> Result<Headers> {
    let headers = Headers::new();
    headers.set("content-type", "application/x-www-form-urlencoded")?;
    headers.set("accept", "application/json")?;
    headers.set("user-agent", USER_AGENT)?;

    Ok(headers)
}

pub(crate) fn bearer(token: &str, scheme: &str) -> Result<Headers> {
    let headers = Headers::new();
    headers.set("authorization", &format!("{scheme} {token}"))?;
    headers.set("content-type", "application/json")?;
    headers.set("accept", "application/json")?;
    headers.set("user-agent", USER_AGENT)?;

    Ok(headers)
}

fn tokens_from(response: DiscordTokenResponse) -> DiscordTokens {
    DiscordTokens {
        access_token: response.access_token,
        refresh_token: response.refresh_token,
        expires_at: now_ms() + response.expires_in * 1000.0,
    }
}

pub(crate) async fn discord_token(env: &Env, grant: &[(&str, &str)]) -> Result<DiscordTokens> {
    let client_id = env.secret("DISCORD_CLIENT_ID")?.to_string();
    let client_secret = env.secret("DISCORD_CLIENT_SECRET")?.to_string();
    let mut pairs = vec![
        ("client_id", client_id.as_str()),
        ("client_secret", client_secret.as_str()),
    ];
    pairs.extend_from_slice(grant);
    let response: DiscordTokenResponse = send_json(
        &format!("{DISCORD_API}/oauth2/token"),
        Method::Post,
        form_headers()?,
        Some(form(&pairs)),
    )
    .await?;

    Ok(tokens_from(response))
}

async fn fresh_discord_tokens(env: &Env, tokens: DiscordTokens) -> Result<DiscordTokens> {
    if tokens.expires_at - now_ms() > TOKEN_REFRESH_MARGIN_MS {
        return Ok(tokens);
    }

    discord_token(
        env,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &tokens.refresh_token),
        ],
    )
    .await
}

pub(crate) async fn github_token(env: &Env, code: &str, redirect_uri: &str) -> Result<String> {
    let client_id = env.secret("GITHUB_CLIENT_ID")?.to_string();
    let client_secret = env.secret("GITHUB_CLIENT_SECRET")?.to_string();
    let response: GitHubTokenResponse = send_json(
        "https://github.com/login/oauth/access_token",
        Method::Post,
        form_headers()?,
        Some(form(&[
            ("client_id", &client_id),
            ("client_secret", &client_secret),
            ("code", code),
            ("redirect_uri", redirect_uri),
        ])),
    )
    .await?;

    response
        .access_token
        .ok_or_else(|| "GitHub returned no access token".into())
}

async fn github_account(github_token: &str) -> Result<GitHubAccount> {
    let user: Value = send_json(
        &format!("{GITHUB_API}/user"),
        Method::Get,
        bearer(github_token, "Bearer")?,
        None,
    )
    .await?;

    GitHubAccount::from_user(&user).ok_or_else(|| "GitHub did not say who you are".into())
}

fn pull_request_paths(page: &Value) -> impl Iterator<Item = &str> {
    page.pointer("/data/search/nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|node| node.pointer("/files/nodes").and_then(Value::as_array))
        .flatten()
        .filter_map(|file| file.get("path").and_then(Value::as_str))
}

async fn contribution(github_token: &str, login: &str) -> Result<Contribution> {
    let search = format!("repo:{REPOSITORY} is:pr is:merged author:{login}");
    let mut found = Contribution::default();
    let mut after = Value::Null;

    for _ in 0..MAX_PULL_REQUEST_PAGES {
        let body = json!({
            "query": "query($search:String!,$after:String){search(query:$search,type:ISSUE,first:25,after:$after){pageInfo{hasNextPage endCursor}nodes{...on PullRequest{files(first:100){nodes{path}}}}}}",
            "variables": { "search": search, "after": after },
        });
        let page: Value = send_json(
            &format!("{GITHUB_API}/graphql"),
            Method::Post,
            bearer(github_token, "Bearer")?,
            Some(body.to_string()),
        )
        .await?;
        found = pull_request_paths(&page).fold(found, Contribution::with_path);
        let info = page.pointer("/data/search/pageInfo");
        let more = info
            .and_then(|info| info.get("hasNextPage"))
            .and_then(Value::as_bool)
            .unwrap_or(false);

        if found.is_complete() || !more {
            break;
        }

        after = info
            .and_then(|info| info.get("endCursor"))
            .cloned()
            .unwrap_or(Value::Null);
    }

    Ok(found)
}

async fn sponsoring(github_token: &str) -> Result<Option<bool>> {
    let body = crate::sponsorship::query(&crate::sponsorship::sponsored_accounts());
    let answer: Value = send_json(
        &format!("{GITHUB_API}/graphql"),
        Method::Post,
        bearer(github_token, "Bearer")?,
        Some(body.to_string()),
    )
    .await?;

    Ok(crate::sponsorship::read_answer(&answer))
}

#[derive(Deserialize)]
struct SearchCount {
    total_count: u64,
}

async fn solved_issues(github_token: &str, login: &str) -> Result<u64> {
    let mut url = Url::parse(&format!("{GITHUB_API}/search/issues"))?;
    url.query_pairs_mut()
        .append_pair("q", &crate::support::issue_search(login, REPOSITORY))
        .append_pair("per_page", "1");
    let found: SearchCount = send_json(
        url.as_str(),
        Method::Get,
        bearer(github_token, "Bearer")?,
        None,
    )
    .await?;

    Ok(found.total_count)
}

async fn sponsored_before(store: &KvStore, discord_id: &str, github: &GitHubAccount) -> bool {
    let link = store
        .get(&format!("link:{discord_id}"))
        .json::<Link>()
        .await
        .ok()
        .flatten();

    link.is_some_and(|link| link.github.is_same(github))
        && crate::badges::earned(store, discord_id).await.sponsor
}

async fn standing(
    github_token: &str,
    login: &str,
    helped_threads: usize,
    sponsored_before: bool,
    hours: u64,
) -> Result<Standing> {
    let contribution = contribution(github_token, login).await?;
    let issues = solved_issues(github_token, login)
        .await
        .unwrap_or_else(|error| {
            console_error(&format!(
                "Failed to count the solved issues of {login}: {error}"
            ));
            0
        });
    let sponsoring = sponsoring(github_token).await.unwrap_or_else(|error| {
        console_error(&format!(
            "Failed to read the sponsorship of {login}: {error}"
        ));
        None
    });

    Ok(Standing {
        contribution,
        sponsor: crate::sponsorship::is_sponsor(sponsoring, sponsored_before),
        answers: crate::support::answers(helped_threads, issues),
        hours,
    })
}

fn role_connection_request(tokens: &DiscordTokens, client_id: &str) -> Result<(String, Headers)> {
    Ok((
        format!("{DISCORD_API}/users/@me/applications/{client_id}/role-connection"),
        bearer(&tokens.access_token, "Bearer")?,
    ))
}

async fn push_role_connection(
    env: &Env,
    tokens: &DiscordTokens,
    login: &str,
    found: Standing,
) -> Result<()> {
    let client_id = env.secret("DISCORD_CLIENT_ID")?.to_string();
    let metadata = crate::role_connection::metadata(found);
    let body = json!({
        "platform_name": "GitHub",
        "platform_username": login,
        "metadata": metadata,
    });

    for _ in 0..PUSH_ATTEMPTS {
        let (url, headers) = role_connection_request(tokens, &client_id)?;
        let _: Value = send_json(&url, Method::Put, headers, Some(body.to_string())).await?;
        let (url, headers) = role_connection_request(tokens, &client_id)?;
        let stored: Value = send_json(&url, Method::Get, headers, None).await?;

        if crate::role_connection::matches(&stored, &metadata) {
            worker::console_log!("Discord holds {metadata} for {login}");
            return Ok(());
        }

        console_error(&format!(
            "Discord holds {} for {login} instead of {metadata}",
            stored["metadata"]
        ));
    }

    Err(format!("Discord did not keep the linked roles of {login}").into())
}

pub(crate) async fn take_state<T: DeserializeOwned>(
    request: &Request,
    env: &Env,
    prefix: &str,
) -> Result<Option<T>> {
    let (Some(state), Some(cookie)) = (query(request, "state")?, cookie_state(request)?) else {
        return Ok(None);
    };

    if state != cookie {
        return Ok(None);
    }

    let stored = crate::oauth_state::take(env, &format!("{prefix}:{state}")).await?;

    Ok(stored.and_then(|text| serde_json::from_str(&text).ok()))
}

pub(crate) async fn put_state(env: &Env, key: &str, value: String) -> Result<()> {
    crate::oauth_state::put(env, key, &value).await
}

async fn start(request: Request, context: RouteContext<()>) -> Result<Response> {
    let state = random_state();
    put_state(&context.env, &format!("discord:{state}"), "1".into()).await?;
    let mut location = Url::parse("https://discord.com/oauth2/authorize")?;
    location.query_pairs_mut().extend_pairs([
        (
            "client_id",
            context.secret("DISCORD_CLIENT_ID")?.to_string().as_str(),
        ),
        (
            "redirect_uri",
            &format!("{}/discord/callback", origin(&request)?),
        ),
        ("response_type", "code"),
        ("scope", "role_connections.write identify"),
        ("prompt", "consent"),
        ("state", &state),
    ]);

    redirect_with_state(location, &state)
}

async fn discord_callback(request: Request, context: RouteContext<()>) -> Result<Response> {
    if let Some(response) = crate::account::web_callback(&request, &context).await? {
        return Ok(response);
    }

    let Some(code) = query(&request, "code")? else {
        return failure("Discord did not approve the link.");
    };

    if take_state::<Value>(&request, &context.env, "discord")
        .await?
        .is_none()
    {
        return failure("This link expired. Start again from Discord.");
    }

    let redirect_uri = format!("{}/discord/callback", origin(&request)?);

    let discord = match discord_token(
        &context.env,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
        ],
    )
    .await
    {
        Ok(tokens) => tokens,
        Err(error) => {
            console_error(&format!("Failed to exchange the Discord code: {error}"));
            return failure("Discord did not accept the sign-in. Start again from Discord.");
        }
    };

    let user: DiscordUser = send_json(
        &format!("{DISCORD_API}/users/@me"),
        Method::Get,
        bearer(&discord.access_token, "Bearer")?,
        None,
    )
    .await?;

    let Some(discord_id) = user.id else {
        return failure("Discord did not say who you are.");
    };

    let state = random_state();

    let pending = PendingLink {
        discord_id,
        discord,
    };

    put_state(
        &context.env,
        &format!("github:{state}"),
        serde_json::to_string(&pending)?,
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
            &format!("{}/github/callback", origin(&request)?),
        ),
        ("allow_signup", "false"),
        ("state", &state),
    ]);

    redirect_with_state(location, &state)
}

fn granted(found: Standing) -> String {
    let Contribution {
        addon_developer,
        contributor,
    } = found.contribution;
    let contribution = match (contributor, addon_developer) {
        (true, true) => "You qualify for the Contributor and Addon Developer roles.",
        (true, false) => "You qualify for the Contributor role.",
        (false, true) => "You qualify for the Addon Developer role.",
        (false, false) => {
            "No merged pull request of yours was found yet. Your roles update by themselves once one merges."
        }
    };

    let sponsor = if found.sponsor {
        " You also qualify for the Sponsor role. Thank you! If Discord does not add it by itself, open Linked Roles in the server and finish it there."
    } else {
        ""
    };

    let answers = match found.answers {
        0 => String::new(),
        1 => " You helped solve 1 support question.".to_owned(),
        count => format!(" You helped solve {count} support questions."),
    };

    let rank = match crate::usage::rank_of(found.hours) {
        Some(rank) => format!(
            " With {} hours in astral you hold the {} rank.",
            found.hours, rank.name
        ),
        None => String::new(),
    };

    format!("{contribution}{sponsor}{answers}{rank}")
}

async fn github_callback(request: Request, context: RouteContext<()>) -> Result<Response> {
    let store = context.kv("LINKS")?;

    let Some(code) = query(&request, "code")? else {
        return failure("GitHub did not approve the link.");
    };

    let Some(pending) = take_state::<PendingLink>(&request, &context.env, "github").await? else {
        return failure("This link expired. Start again from Discord.");
    };

    let redirect_uri = format!("{}/github/callback", origin(&request)?);
    let linked = link_github(&context.env, &store, pending, &code, &redirect_uri).await;

    match linked {
        Ok((login, found)) => page(&format!("Linked as {login}"), &granted(found), 200),
        Err(error) => {
            console_error(&format!("Failed to link GitHub: {error}"));
            failure("GitHub or Discord refused the link. Start again from Discord.")
        }
    }
}

async fn link_github(
    env: &Env,
    store: &KvStore,
    pending: PendingLink,
    code: &str,
    redirect_uri: &str,
) -> Result<(String, Standing)> {
    let github_token = github_token(env, code, redirect_uri).await?;
    let github = github_account(&github_token).await?;
    let helped = crate::support_scan::helped_threads(store, &pending.discord_id).await;
    let sponsored = sponsored_before(store, &pending.discord_id, &github).await;
    let hours = crate::usage::hours(env, &pending.discord_id).await;
    let found = standing(&github_token, &github.login, helped, sponsored, hours).await?;

    push_role_connection(env, &pending.discord, &github.login, found).await?;
    crate::badges::remember(store, &pending.discord_id, found).await?;

    let link = Link {
        discord_id: pending.discord_id,
        github,
        github_token,
        discord: pending.discord,
    };

    save_link(store, &format!("link:{}", link.discord_id), &link).await?;

    Ok((link.github.login, found))
}

async fn register_metadata(env: &Env) -> Result<()> {
    let client_id = env.secret("DISCORD_CLIENT_ID")?.to_string();
    let bot_token = env.secret("DISCORD_BOT_TOKEN")?.to_string();
    let body = json!([
        {
            "key": "addon_developer",
            "name": "Addon developer",
            "description": "Has merged addons into astral",
            "type": BOOLEAN_EQUAL,
        },
        {
            "key": "contributor",
            "name": "Contributor",
            "description": "Has merged changes to astral itself",
            "type": BOOLEAN_EQUAL,
        },
        {
            "key": "sponsor",
            "name": "Sponsor",
            "description": "Sponsors or has sponsored astral or its maintainers on GitHub Sponsors",
            "type": BOOLEAN_EQUAL,
        },
        {
            "key": "answers",
            "name": "Support answers",
            "description": "Support threads and GitHub issues they helped solve",
            "type": INTEGER_AT_LEAST,
        },
        {
            "key": "hours",
            "name": "Hours in astral",
            "description": "Hours spent actively using Discord with astral",
            "type": INTEGER_AT_LEAST,
        },
    ]);
    let url = format!("{DISCORD_API}/applications/{client_id}/role-connections/metadata");
    let registered: Value = send_json(&url, Method::Get, bearer(&bot_token, "Bot")?, None).await?;

    if crate::role_connection::registered(&registered, &body) {
        return Ok(());
    }

    let _: Value = send_json(
        &url,
        Method::Put,
        bearer(&bot_token, "Bot")?,
        Some(body.to_string()),
    )
    .await?;
    worker::console_log!("Registered changed linked role metadata");

    Ok(())
}

async fn save_link(store: &KvStore, key: &str, link: &Link) -> Result<()> {
    store
        .put(key, serde_json::to_string(link)?)?
        .execute()
        .await?;

    Ok(())
}

async fn with_fresh_tokens(env: &Env, store: &KvStore, key: &str, link: Link) -> Result<Link> {
    let discord = fresh_discord_tokens(env, link.discord.clone()).await?;

    if discord == link.discord {
        return Ok(link);
    }

    let renewed = Link { discord, ..link };
    save_link(store, key, &renewed).await?;

    Ok(renewed)
}

async fn refresh_link(env: &Env, store: &KvStore, key: &str) -> Result<()> {
    let Some(link) = store.get(key).json::<Link>().await? else {
        return Ok(());
    };

    let link = with_fresh_tokens(env, store, key, link).await?;
    let github = github_account(&link.github_token).await?;
    let helped = crate::support_scan::helped_threads(store, &link.discord_id).await;
    let sponsored = crate::badges::earned(store, &link.discord_id).await.sponsor;
    let hours = crate::usage::hours(env, &link.discord_id).await;
    let found = standing(&link.github_token, &github.login, helped, sponsored, hours).await?;
    push_role_connection(env, &link.discord, &github.login, found).await?;
    crate::badges::remember(store, &link.discord_id, found).await?;

    if github == link.github {
        return Ok(());
    }

    save_link(store, key, &Link { github, ..link }).await
}

pub(crate) async fn refresh_account(env: &Env, discord_id: &str) -> Result<()> {
    refresh_link(env, &env.kv("LINKS")?, &format!("link:{discord_id}")).await
}

async fn refresh_batch(env: &Env) -> Result<()> {
    let store = env.kv("LINKS")?;
    let cursor = store.get("refresh-cursor").text().await?;
    let mut listing = store.list().prefix("link:".into()).limit(REFRESH_BATCH);

    if let Some(cursor) = cursor.clone() {
        listing = listing.cursor(cursor);
    }

    let listed = listing.execute().await?;

    let next = listed.cursor.clone().filter(|_| !listed.list_complete);

    match (next, cursor) {
        (Some(next), _) => store.put("refresh-cursor", next)?.execute().await?,
        (None, Some(_)) => store.delete("refresh-cursor").await?,
        (None, None) => {}
    }

    for key in &listed.keys {
        if let Err(error) = refresh_link(env, &store, &key.name).await {
            console_error(&format!(
                "Failed to refresh linked roles {}: {error}",
                key.name
            ));
        }
    }

    Ok(())
}

pub(crate) fn console_error(message: &str) {
    worker::console_error!("{message}");
}

pub async fn refresh(env: &Env) {
    if let Err(error) = register_metadata(env).await {
        console_error(&format!("Failed to register linked role metadata: {error}"));
    }

    if let Err(error) = refresh_batch(env).await {
        console_error(&format!("Failed to refresh linked roles: {error}"));
    }
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get_async("/linked-roles", start)
        .get_async("/discord/callback", discord_callback)
        .get_async("/github/callback", github_callback)
}
