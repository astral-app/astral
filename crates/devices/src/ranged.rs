use std::io::{Error, Read, Seek, SeekFrom};
use std::time::Duration;

const READ_AHEAD: u64 = 4 << 20;
const PARTIAL_CONTENT: u16 = 206;
const ATTEMPTS: u64 = 3;
const TIMEOUT_SECONDS: u64 = 120;
const TRUSTED_HOSTS: [&str; 2] = ["play.googleapis.com", ".gvt1.com"];

pub struct RangedFile {
    agent: ureq::Agent,
    url: String,
    length: u64,
    position: u64,
    buffer: Vec<u8>,
    buffer_start: u64,
    fetched: u64,
}

fn host(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let authority = rest.split(['/', '?']).next()?;
    Some(authority.split(':').next().unwrap_or(authority))
}

pub fn is_trusted(url: &str) -> bool {
    host(url).is_some_and(|host| {
        TRUSTED_HOSTS.iter().any(|trusted| {
            host == trusted.trim_start_matches('.')
                || (trusted.starts_with('.') && host.ends_with(trusted))
        })
    })
}

pub fn total_length(content_range: &str) -> Option<u64> {
    content_range.rsplit('/').next()?.trim().parse().ok()
}

fn ranged_get(
    agent: &ureq::Agent,
    url: &str,
    first: u64,
    last: u64,
) -> Result<crate::http::Response, String> {
    let mut failure = String::new();

    for attempt in 1..=ATTEMPTS {
        match agent
            .get(url)
            .header("Range", &format!("bytes={first}-{last}"))
            .call()
        {
            Ok(response) if crate::http::status(&response) == PARTIAL_CONTENT => {
                return Ok(response);
            }
            Ok(response) if crate::http::status(&response) < 500 => {
                let url = crate::http::final_url(&response);
                return Err(format!(
                    "{} answered HTTP {} instead of a byte range",
                    host(&url).unwrap_or("the server"),
                    crate::http::status(&response)
                ));
            }
            Ok(response) => failure = format!("HTTP {}", crate::http::status(&response)),
            Err(error) => failure = error.to_string(),
        }

        if attempt < ATTEMPTS {
            std::thread::sleep(Duration::from_secs(attempt * 2));
        }
    }

    Err(failure)
}

impl RangedFile {
    pub fn open(url: &str) -> Result<Self, String> {
        let agent = crate::http::agent(Duration::from_secs(TIMEOUT_SECONDS));
        let response = ranged_get(&agent, url, 0, 0)?;
        let resolved = crate::http::final_url(&response);

        if !is_trusted(&resolved) {
            return Err(format!(
                "the APK is served from {}, not Google Play",
                host(&resolved).unwrap_or("an unknown host")
            ));
        }

        let length = crate::http::header(&response, "Content-Range")
            .and_then(total_length)
            .ok_or("the server sent no Content-Range length")?;

        Ok(Self {
            agent,
            url: resolved,
            length,
            position: 0,
            buffer: Vec::new(),
            buffer_start: 0,
            fetched: 0,
        })
    }

    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn fetched(&self) -> u64 {
        self.fetched
    }

    fn buffered(&self, at: u64) -> bool {
        at >= self.buffer_start && at < self.buffer_start + self.buffer.len() as u64
    }

    fn fill(&mut self, at: u64) -> Result<(), Error> {
        let last = (at + READ_AHEAD).min(self.length) - 1;
        let response = ranged_get(&self.agent, &self.url, at, last).map_err(Error::other)?;
        let mut bytes = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(last - at + 1)
            .read_to_end(&mut bytes)?;
        self.fetched += bytes.len() as u64;
        self.buffer = bytes;
        self.buffer_start = at;
        Ok(())
    }
}

impl Drop for RangedFile {
    fn drop(&mut self) {
        if self.fetched > 0 {
            eprintln!(
                "read {} KiB of {} KiB from {}",
                self.fetched >> 10,
                self.length >> 10,
                host(&self.url).unwrap_or("the server")
            );
        }
    }
}

impl Read for RangedFile {
    fn read(&mut self, output: &mut [u8]) -> Result<usize, Error> {
        if self.position >= self.length || output.is_empty() {
            return Ok(0);
        }

        if !self.buffered(self.position) {
            self.fill(self.position)?;
        }

        let offset = usize::try_from(self.position - self.buffer_start).map_err(Error::other)?;
        let available = &self.buffer[offset..];
        let count = available.len().min(output.len());

        if count == 0 {
            return Err(Error::other("the server sent fewer bytes than asked for"));
        }

        output[..count].copy_from_slice(&available[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for RangedFile {
    fn seek(&mut self, target: SeekFrom) -> Result<u64, Error> {
        let next = match target {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(delta) => self.length.checked_add_signed(delta),
            SeekFrom::Current(delta) => self.position.checked_add_signed(delta),
        }
        .ok_or_else(|| Error::other("seek before the start of the APK"))?;
        self.position = next;
        Ok(next)
    }
}
