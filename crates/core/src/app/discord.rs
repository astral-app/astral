use super::host::{self, Reply, Request};

const METHODS: [&str; 5] = ["DELETE", "GET", "PATCH", "POST", "PUT"];

fn valid(method: &str, path: &str) -> bool {
    METHODS.contains(&method)
        && path.starts_with('/')
        && !path.starts_with("//")
        && !path.contains("..")
}

pub fn send(request: u64, method: &str, path: &str, body: &str) -> bool {
    valid(method, path)
        && matches!(
            host::request(Request::DiscordRequest {
                request,
                method,
                path,
                body,
            }),
            Reply::Done | Reply::Flag(true)
        )
}

pub fn perform_direct(method: &str, path: &str, body: &str) -> Option<serde_json::Value> {
    if !valid(method, path) {
        return None;
    }

    let options = crate::network::session_credentials::request_options(method, path, body)?;
    Some(crate::network::http::perform(&options))
}

pub fn send_direct(request: u64, method: &str, path: &str, body: &str) -> bool {
    if !valid(method, path) {
        return false;
    }

    let Some(options) = crate::network::session_credentials::request_options(method, path, body)
    else {
        return false;
    };

    crate::network::http::start(request, options, super::complete_network_value)
}
