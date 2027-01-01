pub mod account;
pub mod account_data;
pub mod addon_pictures;
pub mod api;
pub mod badges;
mod edge_cache;
pub mod eta;
mod favicon;
pub mod gateway;
pub mod github_account;
pub mod github_identity;
pub mod installs;
pub mod invite;
pub mod invite_embed;
pub mod invite_emojis;
pub mod linked_roles;
pub mod mirror;
mod mirror_scan;
pub mod moderation;
mod oauth_state;
pub mod phone_installs;
pub mod pictures;
pub mod publish_sign_in;
pub mod recipes;
pub mod relay;
pub mod reviews;
pub mod role_connection;
pub mod roles;
pub mod rooms;
pub mod runners;
pub mod signal;
pub mod sponsorship;
pub mod studio;
pub mod studio_files;
pub mod studio_shares;
pub mod support;
mod support_scan;
pub mod sync;
pub mod sync_copies;
pub mod usage;
pub mod website;
pub mod workflows;

use worker::{
    Context, Env, Request, Response, Result, Router, ScheduleContext, ScheduledEvent, event,
};

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _context: ScheduleContext) {
    if event.cron() == mirror_scan::CRON {
        mirror_scan::sync(&env).await;
        return;
    }

    workflows::start_due(&env, event.schedule() as i64).await;
    gateway::keep_online(&env).await;
    support_scan::scan(&env).await;
    installs::forget_old_sightings(&env).await;
    linked_roles::refresh(&env).await;
    account::forget_idle_sessions(&env).await;
    oauth_state::forget_expired(&env).await;
    phone_installs::forget_old(&env).await;
    studio_shares::forget_expired(&env).await;
    studio_files::clean(&env).await;
}

#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> Result<Response> {
    let router = publish_sign_in::routes(linked_roles::routes(Router::new()));
    let router = invite::routes(badges::routes(installs::routes(reviews::routes(
        moderation::routes(router),
    ))));
    let router = usage::routes(account_data::routes(account::routes(sync::routes(
        sync_copies::routes(studio::routes(router)),
    ))));
    let router = workflows::routes(gateway::routes(router));
    let router = runners::routes(rooms::routes(phone_installs::routes(router)));
    let router = studio_shares::routes(studio_files::routes(router));
    let router = pictures::routes(signal::routes(relay::routes(mirror_scan::routes(router))));

    favicon::routes(website::routes(addon_pictures::routes(recipes::routes(
        router,
    ))))
    .run(request, env)
    .await
}
