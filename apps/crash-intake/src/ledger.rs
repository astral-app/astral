use astral_github_app::{GitHub, has_key};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use worker::{
    Date, DateInit, DurableObject, Env, Request, Response, Result, State, console_error,
    durable_object,
};

use crate::crash::{Crash, Issue};
use crate::filing;
use crate::fixes::Fix;
use crate::issue_text::{issue_signature, marked, signature};
use crate::report::clipped;

pub const BINDING: &str = "LEDGER";
pub const NAME: &str = "crashes";

const LEGACY: &str = "REPORTS";
const TABLES: &str = "CREATE TABLE IF NOT EXISTS crashes (fingerprint TEXT PRIMARY KEY, crash TEXT NOT NULL, pending INTEGER NOT NULL); \
     CREATE INDEX IF NOT EXISTS crashes_pending ON crashes (pending) WHERE pending = 1; \
     CREATE TABLE IF NOT EXISTS issues (number INTEGER PRIMARY KEY, fingerprint TEXT, signature TEXT);";
const ISSUES_READ_TO: &str = "issues-read-to";
const FIXES_READ_AT: &str = "fixes-read-at";
const FILED_AT: &str = "filed-at";
const FILE_AFTER: Duration = Duration::from_secs(20);
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(15 * 60);
const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);
const FILED_AT_ONCE: usize = 8;
const FIXES_AT_ONCE: usize = 6;
const MOST_ISSUE_PAGES: usize = 20;
const CLOSED_LATELY_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const LISTED: usize = 50;

#[derive(Deserialize)]
struct Row {
    fingerprint: String,
    crash: String,
}

#[derive(Deserialize)]
struct Number {
    number: f64,
}

#[derive(Serialize, Deserialize)]
pub struct Synced {
    pub fingerprint: String,
    pub number: u64,
    pub url: String,
    #[serde(default)]
    pub news: Option<u64>,
}

#[derive(Serialize, Deserialize)]
pub struct Fixed {
    pub fingerprint: String,
    pub fix: Option<Fix>,
}

/// Every reported crash, in one place that handles one report after the other.
#[durable_object(alarm)]
pub struct Ledger {
    state: State,
    env: Env,
}

fn iso(at_ms: u64) -> String {
    worker::js_sys::Date::from(Date::new(DateInit::Millis(at_ms)))
        .to_iso_string()
        .into()
}

impl DurableObject for Ledger {
    fn new(state: State, env: Env) -> Self {
        if let Err(error) = state.storage().sql().exec(TABLES, None) {
            console_error!("Failed to prepare the crash tables: {error}");
        }

        Self { state, env }
    }

    async fn fetch(&self, mut request: Request) -> Result<Response> {
        match request.path().as_str() {
            "/report" => self.report(&request.json().await?).await,
            "/pending" => self.pending(),
            "/filing" => self.filing().await,
            "/synced" => self.synced(request.json().await?).await,
            "/fixed" => self.fixed(request.json().await?).await,
            path => self.lookup(path.trim_start_matches("/crash/")).await,
        }
    }

    async fn alarm(&self) -> Result<Response> {
        let next = match self.work().await {
            Ok(true) => FILE_AFTER,
            Ok(false) => LOOK_AGAIN_AFTER,
            Err(error) => {
                console_error!("Failed to file the reported crashes: {error}");

                TRY_AGAIN_AFTER
            }
        };
        self.state.storage().set_alarm(next).await?;

        Response::empty()
    }
}

impl Ledger {
    fn rows<T: DeserializeOwned>(
        &self,
        query: &str,
        values: Vec<worker::SqlStorageValue>,
    ) -> Result<Vec<T>> {
        self.state.storage().sql().exec(query, values)?.to_array()
    }

    fn kept(&self, fingerprint: &str) -> Result<Option<Crash>> {
        let rows: Vec<Row> = self.rows(
            "SELECT fingerprint, crash FROM crashes WHERE fingerprint = ?",
            vec![fingerprint.into()],
        )?;

        Ok(rows
            .first()
            .and_then(|row| serde_json::from_str(&row.crash).ok()))
    }

    fn keep(&self, fingerprint: &str, crash: &Crash) -> Result<()> {
        self.state.storage().sql().exec(
            "INSERT OR REPLACE INTO crashes (fingerprint, crash, pending) VALUES (?, ?, ?)",
            vec![
                fingerprint.into(),
                serde_json::to_string(crash)?.into(),
                i32::from(crash.is_pending()).into(),
            ],
        )?;

        Ok(())
    }

    /// Takes over what the server knew of a crash before it kept them here.
    async fn take_over(&self, fingerprint: &str) -> Result<()> {
        if self.kept(fingerprint)?.is_some() {
            return Ok(());
        }

        let old: Option<Crash> = self
            .env
            .kv(LEGACY)?
            .get(&format!("report:{fingerprint}"))
            .json()
            .await?;

        match old {
            Some(mut old) if self.kept(fingerprint)?.is_none() => {
                old.news = u64::from(old.issue.is_none());
                self.keep(fingerprint, &old)?;

                if old.is_pending() {
                    self.soon().await?;
                }

                Ok(())
            }
            _ => Ok(()),
        }
    }

    async fn report(&self, report: &Value) -> Result<Response> {
        let fingerprint = clipped(report.get("fingerprint"), 32);
        self.take_over(&fingerprint).await?;
        let mut crash = self
            .kept(&fingerprint)?
            .unwrap_or_else(|| Crash::first(report));
        crash.note(report);
        self.keep(&fingerprint, &crash)?;

        if crash.is_pending() {
            self.soon().await?;
        }

        Response::from_json(&crash.answer(&fingerprint))
    }

    async fn soon(&self) -> Result<()> {
        let storage = self.state.storage();
        let due = storage.get_alarm().await?;
        let soon = Date::now().as_millis() as i64 + FILE_AFTER.as_millis() as i64;
        let failing = storage.get::<bool>(FILED_AT).await? == Some(false);

        if due.is_none_or(|due| due > soon && !failing) {
            storage.set_alarm(FILE_AFTER).await?;
        }

        Ok(())
    }

    async fn lookup(&self, fingerprint: &str) -> Result<Response> {
        self.take_over(fingerprint).await?;
        let answer = self.kept(fingerprint)?.map_or_else(
            || json!({ "fingerprint": fingerprint, "issue": null, "fixed": null }),
            |crash| crash.answer(fingerprint),
        );

        Response::from_json(&answer)
    }

    fn waiting(&self, most: usize) -> Result<Vec<(String, Crash)>> {
        let rows: Vec<Row> = self.rows(
            "SELECT fingerprint, crash FROM crashes WHERE pending = 1 LIMIT ?",
            vec![(most as i32).into()],
        )?;

        Ok(rows
            .into_iter()
            .filter_map(|row| Some((row.fingerprint, serde_json::from_str(&row.crash).ok()?)))
            .collect())
    }

    fn pending(&self) -> Result<Response> {
        let reports: Vec<Value> = self
            .waiting(LISTED)?
            .into_iter()
            .map(|(fingerprint, crash)| {
                json!({
                    "fingerprint": fingerprint,
                    "report": crash.report,
                    "count": crash.count,
                    "versions": crash.versions,
                    "issue": crash.issue,
                    "returned": crash.returned,
                    "news": crash.news,
                })
            })
            .collect();

        Response::from_json(&json!({ "reports": reports }))
    }

    async fn filing(&self) -> Result<Response> {
        let works: Option<bool> = self.state.storage().get(FILED_AT).await?;

        Response::from_json(&json!({ "works": works, "key": has_key(&self.env) }))
    }

    fn filed(&self, fingerprint: &str, issue: Issue, news: u64) -> Result<Option<Crash>> {
        let Some(mut crash) = self.kept(fingerprint)? else {
            return Ok(None);
        };
        crash.filed(issue, news);
        self.keep(fingerprint, &crash)?;

        Ok(Some(crash))
    }

    async fn synced(&self, synced: Synced) -> Result<Response> {
        let issue = Issue {
            number: synced.number,
            url: synced.url,
        };
        self.filed(&synced.fingerprint, issue, synced.news.unwrap_or(u64::MAX))?;

        Response::from_json(&json!({ "ok": true }))
    }

    async fn fixed(&self, fixed: Fixed) -> Result<Response> {
        self.take_over(&fixed.fingerprint).await?;

        let Some(mut crash) = self.kept(&fixed.fingerprint)? else {
            return crate::error("unknown crash", 404);
        };

        if crash.record(fixed.fix) {
            self.keep(&fixed.fingerprint, &crash)?;
        }

        Response::from_json(&crash.answer(&fixed.fingerprint))
    }

    /// Files what is new and reads which crashes were fixed. Tells whether some crashes still wait.
    async fn work(&self) -> Result<bool> {
        let storage = self.state.storage();
        let github = match GitHub::sign_in(&self.env).await {
            Ok(github) => github,
            Err(error) => {
                storage.put(FILED_AT, false).await?;
                return Err(error);
            }
        };
        let waiting = self.waiting(FILED_AT_ONCE)?;

        if !waiting.is_empty() {
            self.read_issues(&github).await?;
            let releases = filing::releases(&github).await?;
            let current = releases.first().map_or("", |(version, _)| version.as_str());

            for (fingerprint, crash) in &waiting {
                self.file(&github, fingerprint, crash, current).await?;
            }
        }

        storage.put(FILED_AT, true).await?;
        let still = !self.waiting(1)?.is_empty();

        if !still {
            self.read_fixes(&github).await?;
        }

        Ok(still)
    }

    /// Notes which crash issues exist, also those people or the older workflow opened.
    async fn read_issues(&self, github: &GitHub) -> Result<()> {
        let storage = self.state.storage();
        let since: Option<String> = storage.get(ISSUES_READ_TO).await?;
        let since = since.unwrap_or_else(|| iso(0));
        let mut newest = since.clone();

        for page in 1..=MOST_ISSUE_PAGES {
            let issues = filing::changed_issues(github, &since, page).await?;

            for issue in &issues {
                let body = issue["body"].as_str().unwrap_or_default();
                let number = issue["number"].as_f64().unwrap_or_default();
                self.note_issue(number, marked(body), issue_signature(body))?;

                if let Some(updated) = issue["updated_at"].as_str() {
                    newest = newest.max(updated.to_owned());
                }
            }

            if issues.len() < 100 {
                break;
            }
        }

        storage.put(ISSUES_READ_TO, newest).await
    }

    fn note_issue(
        &self,
        number: f64,
        fingerprint: Option<&str>,
        signature: Option<String>,
    ) -> Result<()> {
        self.state.storage().sql().exec(
            "INSERT OR REPLACE INTO issues (number, fingerprint, signature) VALUES (?, ?, ?)",
            vec![number.into(), fingerprint.into(), signature.into()],
        )?;

        Ok(())
    }

    fn known_issue(&self, fingerprint: &str, signature: Option<&str>) -> Result<Option<u64>> {
        let found: Vec<Number> = self.rows(
            "SELECT number FROM issues WHERE fingerprint = ?1 OR signature = ?2 \
             ORDER BY (fingerprint = ?1) DESC, number LIMIT 1",
            vec![fingerprint.into(), signature.into()],
        )?;

        Ok(found.first().map(|found| found.number as u64))
    }

    async fn file(
        &self,
        github: &GitHub,
        fingerprint: &str,
        crash: &Crash,
        current: &str,
    ) -> Result<()> {
        let text = |name: &str| crash.report[name].as_str().unwrap_or_default();
        let signature = signature(text("kind"), text("detail"));
        let known = match &crash.issue {
            Some(issue) => Some(issue.number),
            None => self.known_issue(fingerprint, signature.as_deref())?,
        };

        if let Some(number) = known {
            let issue = filing::tell(github, number, fingerprint, crash).await?;
            self.filed(fingerprint, issue, crash.news)?;

            return Ok(());
        }

        let issue = filing::open(github, fingerprint, crash).await?;
        let number = issue.number;
        self.note_issue(number as f64, Some(fingerprint), signature)?;
        self.filed(fingerprint, issue, crash.news)?;

        filing::close_outdated(github, number, crash, current).await
    }

    async fn read_fixes(&self, github: &GitHub) -> Result<()> {
        let storage = self.state.storage();
        let now = Date::now().as_millis();
        let read_at: Option<f64> = storage.get(FIXES_READ_AT).await?;
        let pause = LOOK_AGAIN_AFTER.as_millis() as u64 / 2;

        if read_at.is_some_and(|at| now.saturating_sub(at as u64) < pause) {
            return Ok(());
        }

        storage.put(FIXES_READ_AT, now as f64).await?;
        let month_ago = iso(now.saturating_sub(CLOSED_LATELY_MS));
        let day = month_ago.split('T').next().unwrap_or_default();
        let closed = filing::search(
            github,
            &format!("is:closed reason:completed closed:>={day}"),
        )
        .await?;
        let releases = filing::releases(github).await?;
        let mut looked_up = 0;

        for told in closed {
            self.take_over(&told.fingerprint).await?;
            let unknown = self
                .kept(&told.fingerprint)?
                .is_some_and(|crash| crash.fixed.is_none());
            let Some(pull) = told.pull.filter(|_| unknown) else {
                continue;
            };

            if looked_up == FIXES_AT_ONCE {
                break;
            }

            looked_up += 1;
            let fix = filing::fix_from(github, pull, told.plugin.as_deref(), &releases).await?;
            self.record(&told.fingerprint, fix.filter(Fix::is_valid))?;
        }

        for told in filing::search(github, "is:open").await? {
            self.record(&told.fingerprint, None)?;
        }

        Ok(())
    }

    fn record(&self, fingerprint: &str, fix: Option<Fix>) -> Result<()> {
        let Some(mut crash) = self.kept(fingerprint)? else {
            return Ok(());
        };

        if crash.record(fix) {
            self.keep(fingerprint, &crash)?;
        }

        Ok(())
    }
}
