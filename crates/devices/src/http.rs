use std::time::Duration;

pub type Response = ureq::http::Response<ureq::Body>;

pub fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn status(response: &Response) -> u16 {
    response.status().as_u16()
}

pub fn text(response: Response) -> Result<String, String> {
    response
        .into_body()
        .into_with_config()
        .limit(u64::MAX)
        .read_to_string()
        .map_err(|error| error.to_string())
}

pub fn header<'a>(response: &'a Response, name: &str) -> Option<&'a str> {
    response.headers().get(name)?.to_str().ok()
}

pub fn final_url(response: &Response) -> String {
    use ureq::ResponseExt;
    response.get_uri().to_string()
}
