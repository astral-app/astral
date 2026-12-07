pub mod badges;
pub mod installs;
mod invite;
pub mod invite_embed;
pub mod invite_emojis;
mod linked_roles;
pub mod roles;
pub mod sponsorship;
pub mod support;
mod support_scan;
mod workflow_dispatch;

use worker::{
    Context, Env, Request, Response, Result, Router, ScheduleContext, ScheduledEvent, event,
};

#[event(scheduled)]
async fn scheduled(event: ScheduledEvent, env: Env, _context: ScheduleContext) {
    if event.cron() == workflow_dispatch::HOURLY {
        workflow_dispatch::cut_beta(&env).await;
        return;
    }
    support_scan::scan(&env).await;
    linked_roles::refresh(&env).await;
}

#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> Result<Response> {
    installs::routes(badges::routes(invite::routes(linked_roles::routes(Router::new()))))
        .run(request, env)
        .await
}
