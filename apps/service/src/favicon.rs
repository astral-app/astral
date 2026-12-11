use worker::{Request, Response, Result, RouteContext, Router, Url};

pub const FAVICON_URL: &str = "https://astral.llc/favicon.svg";
const PERMANENT_REDIRECT: u16 = 301;

fn favicon(_request: Request, _context: RouteContext<()>) -> Result<Response> {
    Response::redirect_with_status(Url::parse(FAVICON_URL)?, PERMANENT_REDIRECT)
}

pub fn routes(router: Router<'_, ()>) -> Router<'_, ()> {
    router
        .get("/favicon.ico", favicon)
        .get("/favicon.svg", favicon)
}
