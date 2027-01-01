use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::fixes::{Fix, Verdict, recorded};
use crate::report::clipped;
use crate::versions;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub url: String,
}

/// One crash, however many phones reported it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Crash {
    pub report: Value,
    pub count: u64,
    pub versions: Vec<String>,
    pub issue: Option<Issue>,
    #[serde(default)]
    pub fixed: Option<Fix>,
    #[serde(default)]
    pub refuted: Option<Fix>,
    #[serde(default)]
    pub returned: bool,
    /// How often something happened that its issue should tell.
    #[serde(default)]
    pub news: u64,
    /// How much of that news its issue already tells.
    #[serde(default)]
    pub told: u64,
}

impl Crash {
    pub fn first(report: &Value) -> Self {
        Self {
            report: report.clone(),
            count: 0,
            versions: Vec::new(),
            issue: None,
            fixed: None,
            refuted: None,
            returned: false,
            news: 0,
            told: 0,
        }
    }

    pub fn is_pending(&self) -> bool {
        self.news > self.told
    }

    /// Drops a recorded fix once a version that should have it reports the crash again.
    fn note_return(&mut self, environment: &Value) -> bool {
        let returned = self
            .fixed
            .as_ref()
            .is_some_and(|fix| fix.is_refuted_by(environment));

        if returned {
            self.refuted = self.fixed.take();
            self.returned = true;
        }

        returned
    }

    /// Counts a report, and tells whether the issue should hear of it.
    pub fn note(&mut self, report: &Value) -> bool {
        let environment = &report["environment"];
        let version = clipped(environment.get("astral"), 64);
        self.count += 1;
        let new_version = versions::note(&mut self.versions, &version);
        let returned = self.note_return(environment);
        let unfiled = self.issue.is_none() && !self.is_pending();
        let is_news = unfiled || new_version || returned;

        if is_news {
            self.report = report.clone();
            self.news += 1;
        }

        is_news
    }

    /// Notes that the issue tells everything up to `news`. What arrived meanwhile stays pending.
    pub fn filed(&mut self, issue: Issue, news: u64) {
        self.issue = Some(issue);
        self.told = self.told.max(news.min(self.news));

        if !self.is_pending() {
            self.returned = false;
        }
    }

    /// Records the version that fixes the crash, and tells whether that changed anything.
    pub fn record(&mut self, fix: Option<Fix>) -> bool {
        let known = Verdict {
            fixed: self.fixed.clone(),
            refuted: self.refuted.clone(),
        };
        let verdict = recorded(known.clone(), fix);
        let changed = verdict != known;
        self.fixed = verdict.fixed;
        self.refuted = verdict.refuted;

        changed
    }

    pub fn answer(&self, fingerprint: &str) -> Value {
        json!({ "fingerprint": fingerprint, "issue": self.issue, "fixed": self.fixed })
    }
}
