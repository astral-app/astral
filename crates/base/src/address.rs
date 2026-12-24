const SEPARATOR: &str = "://";
const ROOT: &str = "/";
const HTTPS: &str = "https";
const SECURE_PORT: u16 = 443;
const PLAIN_PORT: u16 = 80;
const MAX_HOST: usize = 253;

/// A web address read strictly: anything two readers could understand differently is refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Address<'a> {
    pub scheme: String,
    pub host: String,
    pub port: Option<u16>,
    tail: &'a str,
}

fn is_scheme(scheme: &str) -> bool {
    scheme.starts_with(|first: char| first.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte))
}

fn default_port(scheme: &str) -> Option<u16> {
    match scheme {
        HTTPS | "wss" => Some(SECURE_PORT),
        "http" | "ws" => Some(PLAIN_PORT),
        _ => None,
    }
}

fn split_port(authority: &str) -> Option<(&str, Option<u16>)> {
    let name_end = authority.rfind(']').map_or(0, |bracket| bracket + 1);

    let Some(colon) = authority[name_end..].find(':') else {
        return Some((authority, None));
    };

    let (name, port) = authority.split_at(name_end + colon);
    let digits = &port[1..];

    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }

    Some((name, Some(digits.parse().ok()?)))
}

fn read_host(name: &str) -> Option<String> {
    if let Some(inner) = name
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        let address: std::net::Ipv6Addr = inner.parse().ok()?;

        return Some(format!("[{address}]"));
    }

    let name = name.strip_suffix('.').unwrap_or(name);

    let readable = name.len() <= MAX_HOST
        && name.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        });

    readable.then(|| name.to_ascii_lowercase())
}

impl<'a> Address<'a> {
    pub fn read(url: &'a str) -> Option<Self> {
        if url
            .bytes()
            .any(|byte| byte.is_ascii_control() || b" \\".contains(&byte))
        {
            return None;
        }

        let (scheme, rest) = url.split_once(SEPARATOR)?;

        if !is_scheme(scheme) {
            return None;
        }

        let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
        let (name, port) = split_port(authority)?;
        let host = read_host(name)?;
        let scheme = scheme.to_ascii_lowercase();
        let port = port.or_else(|| default_port(&scheme));

        Some(Self {
            scheme,
            host,
            port,
            tail,
        })
    }

    pub fn read_https(url: &'a str) -> Option<Self> {
        Self::read(url).filter(|address| address.scheme == HTTPS)
    }

    pub fn path(&self) -> &'a str {
        let path = self.tail.split(['?', '#']).next().unwrap_or_default();

        if path.is_empty() { ROOT } else { path }
    }

    pub fn same_origin(&self, other: &Address) -> bool {
        self.scheme == other.scheme && self.host == other.host && self.port == other.port
    }

    pub fn text(&self) -> String {
        let port = self
            .port
            .filter(|_| self.port != default_port(&self.scheme))
            .map(|port| format!(":{port}"))
            .unwrap_or_default();
        let root = if self.tail.starts_with('/') { "" } else { ROOT };

        format!("{}://{}{port}{root}{}", self.scheme, self.host, self.tail)
    }
}

/// The host a request to this address reaches, or nothing when the address can't be trusted.
pub fn host_of(url: &str) -> String {
    Address::read(url)
        .map(|address| address.host)
        .unwrap_or_default()
}

pub fn path_of(url: &str) -> String {
    Address::read(url)
        .map_or(ROOT, |address| address.path())
        .to_owned()
}

pub fn is_https(url: &str) -> bool {
    Address::read_https(url).is_some()
}

pub fn same_origin(left: &str, right: &str) -> bool {
    match (Address::read(left), Address::read(right)) {
        (Some(left), Some(right)) => left.same_origin(&right),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_host_without_case_port_or_final_dot() {
        for url in [
            "https://discord.com",
            "https://Discord.COM/api",
            "HTTPS://discord.com:443?x=/a",
            "https://discord.com./api#top",
        ] {
            assert_eq!(host_of(url), "discord.com", "{url}");
        }
    }

    #[test]
    fn refuses_addresses_two_readers_could_disagree_about() {
        for url in [
            "https://name@example.com/",
            "https://discord.com:443@example.com/",
            "https://discord.com\\@example.com/",
            "https://example.com\\.discord.com/",
            "https://discord.com/a\\b",
            "https://disc\tord.com/",
            "https://discord.com/\n",
            " https://discord.com/",
            "https://discord.com /",
            "https://%64iscord.com/",
            "https://discord.com%2f.example.com/",
            "https://discord\u{3002}com/",
            "https://discord..com/",
            "https://discord.com../",
            "https://.discord.com/",
            "https://discord.com:/",
            "https://discord.com:+443/",
            "https://discord.com:99999/",
            "https:///discord.com/",
            "https:/discord.com/",
            "//discord.com/",
            "https://[::1/",
            "/a?next=https://discord.com/",
            "",
        ] {
            assert_eq!(Address::read(url), None, "{url:?}");
            assert_eq!(host_of(url), "", "{url:?}");
        }
    }

    #[test]
    fn a_path_ends_before_the_query_and_never_comes_from_it() {
        assert_eq!(path_of("https://discord.com"), "/");
        assert_eq!(path_of("https://discord.com?next=/api/v9"), "/");
        assert_eq!(path_of("https://discord.com/a/b?c#d"), "/a/b");
        assert_eq!(path_of("https://discord.com/a#b?c"), "/a");
    }

    #[test]
    fn writes_the_address_it_understood() {
        for (url, text) in [
            ("https://Discord.com.:443?a=B", "https://discord.com/?a=B"),
            (
                "https://example.com:8443/A#b",
                "https://example.com:8443/A#b",
            ),
            ("wss://[0:0::1]:443/", "wss://[::1]/"),
            ("myapp://auth/done", "myapp://auth/done"),
        ] {
            assert_eq!(Address::read(url).unwrap().text(), text, "{url}");
        }
    }

    #[test]
    fn an_origin_is_the_scheme_host_and_port() {
        assert!(same_origin("https://a.com/x", "https://A.com:443/y"));
        assert!(!same_origin("https://a.com/", "http://a.com/"));
        assert!(!same_origin("https://a.com/", "https://a.com:8443/"));
        assert!(!same_origin("https://a.com/", "https://b.com/"));
        assert!(!same_origin("https://a@b.com/", "https://a@b.com/"));
    }

    #[test]
    fn only_https_addresses_count_as_https() {
        assert!(is_https("HTTPS://example.com/"));
        assert!(!is_https("http://example.com/"));
        assert!(!is_https("https://name@example.com/"));
    }
}
