use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use regex::Regex;
use serde_json::{Value, json};

use crate::repo;

const USAGE: &str = "usage: astral issues <triage <number> | stale | bugs <reports> | forms [--check]> (triage, stale and bugs read GITHUB_REPOSITORY and GH_TOKEN)";
const NEEDS_PLUGIN: &str = "needs-plugin";
const INVALID: &str = "invalid";
const TEMPLATE_MARKER: &str = "<!-- astral-triage:template -->";
const PLUGIN_MARKER: &str = "<!-- astral-triage:plugin -->";
const STALE_MARKER: &str = "<!-- astral-triage:stale -->";
const AUTHORS_MARKER: &str = "<!-- astral-triage:authors -->";
const STALE_DAYS: i64 = 7;
const BUG_FINDER: &str = "bug-finder";
const MOST_BUGS: usize = 10;
const NO_PLUGIN: [&str; 4] = ["", "None", "Not a plugin", "_No response_"];
const PLUGIN_AREA: &str = "A plugin";
const AREA_LABEL: &str = "Where is the problem?";
const PLUGIN_LABEL: &str = "Plugin";
const BUG_FORM: &str = "bug-report.yml";
const PLUGIN_OPTIONS_START: &str = "        - Not a plugin\n";
const MEMBER_ASSOCIATIONS: [&str; 3] = ["OWNER", "MEMBER", "COLLABORATOR"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub file: String,
    pub required: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub authors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub close_as_invalid: bool,
    pub reopen: bool,
    pub ask_for_plugin: bool,
    pub plugin: Option<String>,
    pub assignees: Vec<String>,
}

pub struct Issue<'a> {
    pub title: &'a str,
    pub body: &'a str,
    pub labels: &'a [String],
    pub closed: bool,
}

pub fn form_of(file: &str, source: &str) -> Form {
    let mut required = Vec::new();

    for item in source.split("\n  - type: ").skip(1) {
        let kind = item.lines().next().unwrap_or_default().trim();
        let label = item
            .lines()
            .find_map(|line| line.trim().strip_prefix("label: "))
            .map(|label| label.trim_matches(['\'', '"']).to_owned());
        let is_required = item
            .split("validations:")
            .nth(1)
            .is_some_and(|validations| validations.contains("required: true"));

        if let Some(label) = label
            && is_required
            && matches!(kind, "input" | "textarea" | "dropdown")
        {
            required.push(label);
        }
    }

    Form {
        file: file.to_owned(),
        required,
    }
}

pub fn sections(body: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let normalized = body.replace("\r\n", "\n");

    for section in normalized
        .split("\n### ")
        .map(|section| section.trim_start_matches("### "))
    {
        let Some((heading, value)) = section.split_once('\n') else {
            continue;
        };

        found.insert(heading.trim().to_owned(), value.trim().to_owned());
    }

    found
}

fn answered(value: Option<&String>) -> bool {
    value.is_some_and(|value| !value.is_empty() && value != "_No response_")
}

pub fn matching_form<'a>(forms: &'a [Form], body: &str) -> Option<&'a Form> {
    let found = sections(body);

    forms.iter().find(|form| {
        !form.required.is_empty() && form.required.iter().all(|label| answered(found.get(label)))
    })
}

fn plugin_by_name<'a>(plugins: &'a [Plugin], name: &str) -> Option<&'a Plugin> {
    plugins
        .iter()
        .find(|plugin| plugin.name.eq_ignore_ascii_case(name.trim()))
}

fn plugin_in_text<'a>(plugins: &'a [Plugin], text: &str) -> Option<&'a Plugin> {
    let pattern = Regex::new(r"\bastral\.([a-z0-9-]+)").expect("pattern");

    let by_id = pattern.captures_iter(text).find_map(|captures| {
        let id = format!("astral.{}", &captures[1]);
        plugins.iter().find(|plugin| plugin.id == id)
    });

    by_id.or_else(|| {
        let lowered = text.to_lowercase();
        plugins
            .iter()
            .filter(|plugin| contains_words(&lowered, &plugin.name.to_lowercase()))
            .max_by_key(|plugin| plugin.name.len())
    })
}

fn contains_words(text: &str, words: &str) -> bool {
    text.match_indices(words).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + words.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

pub fn plan(
    issue: &Issue,
    forms: &[Form],
    plugins: &[Plugin],
    maintainers: &BTreeMap<String, String>,
) -> Plan {
    let Some(form) = matching_form(forms, issue.body) else {
        return Plan {
            close_as_invalid: !issue.closed,
            ..Plan::default()
        };
    };

    let found = sections(issue.body);
    let named = found
        .get(PLUGIN_LABEL)
        .filter(|name| !NO_PLUGIN.contains(&name.as_str()))
        .and_then(|name| plugin_by_name(plugins, name));
    let plugin = named.or_else(|| plugin_in_text(plugins, issue.title));
    let about_a_plugin = found
        .get(AREA_LABEL)
        .is_some_and(|area| area == PLUGIN_AREA);
    let assignees: BTreeSet<String> = plugin
        .into_iter()
        .flat_map(|plugin| &plugin.authors)
        .filter_map(|author| maintainers.get(author).cloned())
        .collect();

    Plan {
        close_as_invalid: false,
        reopen: issue.closed && issue.labels.iter().any(|label| label == INVALID),
        ask_for_plugin: form.file == BUG_FORM && about_a_plugin && plugin.is_none(),
        plugin: plugin.map(|plugin| plugin.name.clone()),
        assignees: assignees.into_iter().collect(),
    }
}

fn read_forms() -> Result<Vec<Form>, String> {
    let folder = repo::path(&[".github", "ISSUE_TEMPLATE"]);
    let mut forms = Vec::new();

    for entry in std::fs::read_dir(&folder)
        .map_err(|error| format!("Failed to read {}: {error}", folder.display()))?
        .filter_map(Result::ok)
    {
        let name = entry.file_name().to_string_lossy().into_owned();

        if !name.ends_with(".yml") || name == "config.yml" {
            continue;
        }

        let source = std::fs::read_to_string(entry.path())
            .map_err(|error| format!("Failed to read {name}: {error}"))?;
        forms.push(form_of(&name, &source));
    }

    forms.sort_by(|left, right| left.file.cmp(&right.file));

    Ok(forms)
}

fn read_plugin(manifest: &Path) -> Option<Plugin> {
    let table: toml::Table = std::fs::read_to_string(manifest).ok()?.parse().ok()?;
    let text = |key: &str| table.get(key)?.as_str().map(str::to_owned);
    let authors = table
        .get("authors")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|author| author.get("id")?.as_str().map(str::to_owned))
        .collect();

    Some(Plugin {
        id: text("id")?,
        name: text("name")?,
        authors,
    })
}

pub fn read_plugins() -> Result<Vec<Plugin>, String> {
    let folder = repo::path(&["packages", "addons", "plugins"]);
    let mut plugins: Vec<Plugin> = std::fs::read_dir(&folder)
        .map_err(|error| format!("Failed to read {}: {error}", folder.display()))?
        .filter_map(Result::ok)
        .filter_map(|entry| read_plugin(&entry.path().join("manifest.toml")))
        .collect();
    plugins.sort_by_key(|plugin| plugin.name.to_lowercase());

    Ok(plugins)
}

fn read_maintainers() -> Result<BTreeMap<String, String>, String> {
    let path = repo::path(&[".github", "maintainers.toml"]);
    let table: toml::Table = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?
        .parse()
        .map_err(|error| format!("Failed to parse {}: {error}", path.display()))?;

    Ok(table
        .get("github")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flatten()
        .filter_map(|(id, login)| Some((id.clone(), login.as_str()?.to_owned())))
        .collect())
}

pub fn with_plugin_options(form: &str, plugins: &[Plugin]) -> Option<String> {
    let start = form.find(PLUGIN_OPTIONS_START)? + PLUGIN_OPTIONS_START.len();
    let end = start
        + form[start..]
            .find("\n  - type: ")
            .map(|position| position + 1)?;
    let options: String = plugins
        .iter()
        .map(|plugin| format!("        - {}\n", plugin.name))
        .collect();

    Some(format!("{}{options}{}", &form[..start], &form[end..]))
}

fn forms(check: bool) -> Result<(), String> {
    let path = repo::path(&[".github", "ISSUE_TEMPLATE", BUG_FORM]);
    let current = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let updated = with_plugin_options(&current, &read_plugins()?)
        .ok_or("the bug form has no Plugin dropdown starting with 'Not a plugin'")?;

    if updated == current {
        return Ok(());
    }

    if check {
        return Err(format!(
            "{BUG_FORM} lists plugins that differ from packages/addons/plugins; run astral issues forms"
        ));
    }

    std::fs::write(&path, updated)
        .map_err(|error| format!("Failed to write {}: {error}", path.display()))
}

pub struct GitHub {
    api: String,
    repository: String,
    token: String,
}

impl GitHub {
    pub fn from_environment() -> Result<GitHub, String> {
        let variable = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));

        Ok(GitHub {
            api: std::env::var("GITHUB_API_URL")
                .unwrap_or_else(|_| "https://api.github.com".to_owned()),
            repository: variable("GITHUB_REPOSITORY")?,
            token: variable("GH_TOKEN")?,
        })
    }

    pub fn send(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let request = ureq::http::Request::builder()
            .method(method)
            .uri(format!("{}/repos/{}/{path}", self.api, self.repository))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "astral-issues")
            .header("Content-Type", "application/json")
            .body(body.map(|body| body.to_string()).unwrap_or_default())
            .map_err(|error| error.to_string())?;
        let text = ureq::run(request)
            .map_err(|error| format!("Failed to {method} {path}: {error}"))?
            .into_body()
            .read_to_string()
            .map_err(|error| format!("Failed to read {path}: {error}"))?;

        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        self.send("GET", path, None)
    }

    fn comment_once(&self, number: u64, marker: &str, text: &str) -> Result<(), String> {
        let comments = self.get(&format!("issues/{number}/comments?per_page=100"))?;
        let posted = comments.as_array().into_iter().flatten().any(|comment| {
            comment["body"]
                .as_str()
                .is_some_and(|body| body.contains(marker))
        });

        if posted {
            return Ok(());
        }

        self.send(
            "POST",
            &format!("issues/{number}/comments"),
            Some(json!({ "body": format!("{marker}\n{text}") })),
        )
        .map(drop)
    }

    fn assignable(&self, login: &str) -> bool {
        self.send("GET", &format!("assignees/{login}"), None)
            .is_ok()
    }

    fn label(&self, number: u64, label: &str) -> Result<(), String> {
        self.send(
            "POST",
            &format!("issues/{number}/labels"),
            Some(json!({ "labels": [label] })),
        )
        .map(drop)
    }

    fn unlabel(&self, number: u64, label: &str) -> Result<(), String> {
        self.send("DELETE", &format!("issues/{number}/labels/{label}"), None)
            .map(drop)
    }

    /// Keeps at most one open issue with this label: writes the text into it, opens it, or closes it without one.
    pub fn keep_one_issue(
        &self,
        label: &str,
        title: &str,
        text: Option<&str>,
    ) -> Result<(), String> {
        let open = self.get(&format!("issues?state=open&labels={label}&per_page=1"))?;

        match (open[0]["number"].as_u64(), text) {
            (Some(number), None) => self.set_state(number, "closed", "completed"),
            (Some(number), Some(text)) => self
                .send(
                    "PATCH",
                    &format!("issues/{number}"),
                    Some(json!({ "body": text })),
                )
                .map(drop),
            (None, Some(text)) => self
                .send(
                    "POST",
                    "issues",
                    Some(json!({ "title": title, "body": text, "labels": [label] })),
                )
                .map(drop),
            (None, None) => Ok(()),
        }
    }

    pub fn set_state(&self, number: u64, state: &str, reason: &str) -> Result<(), String> {
        self.send(
            "PATCH",
            &format!("issues/{number}"),
            Some(json!({ "state": state, "state_reason": reason })),
        )
        .map(drop)
    }
}

fn label_names(issue: &Value) -> Vec<String> {
    issue["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|label| label["name"].as_str().map(str::to_owned))
        .collect()
}

fn skipped(issue: &Value) -> bool {
    issue.get("pull_request").is_some()
        || issue["user"]["type"].as_str() == Some("Bot")
        || issue["author_association"]
            .as_str()
            .is_some_and(|association| MEMBER_ASSOCIATIONS.contains(&association))
}

fn invalid_text(repository: &str) -> String {
    format!(
        "This issue doesn't follow one of the issue forms, so it's being closed. Please open a new issue from [the forms](https://github.com/{repository}/issues/new/choose) and fill in every required field; editing this issue so it matches a form reopens it."
    )
}

fn plugin_text(plugins: &[Plugin]) -> String {
    let names: Vec<&str> = plugins.iter().map(|plugin| plugin.name.as_str()).collect();

    format!(
        "This report says the problem is in a plugin but doesn't say which one. Please edit the issue and pick the plugin under **Plugin**, or name it in the title (for example `Translate`), so its authors are assigned. Issues still missing a plugin after {STALE_DAYS} days are closed.\n\n<details><summary>Plugins</summary>\n\n{}\n</details>",
        names.join(", ")
    )
}

pub fn authors_text(plugin: &str, logins: &[String]) -> String {
    let mentions: Vec<String> = logins.iter().map(|login| format!("@{login}")).collect();

    format!(
        "This is about {plugin}, which {} wrote.",
        mentions.join(" and ")
    )
}

fn triage(number: u64) -> Result<(), String> {
    let github = GitHub::from_environment()?;
    let issue = github.get(&format!("issues/{number}"))?;

    if skipped(&issue) {
        println!("issue {number}: skipped (pull request, bot or member)");
        return Ok(());
    }

    let plugins = read_plugins()?;
    let labels = label_names(&issue);
    let decided = plan(
        &Issue {
            title: issue["title"].as_str().unwrap_or_default(),
            body: issue["body"].as_str().unwrap_or_default(),
            labels: &labels,
            closed: issue["state"].as_str() == Some("closed"),
        },
        &read_forms()?,
        &plugins,
        &read_maintainers()?,
    );

    if decided.close_as_invalid {
        github.comment_once(number, TEMPLATE_MARKER, &invalid_text(&github.repository))?;
        github.label(number, INVALID)?;
        github.set_state(number, "closed", "not_planned")?;
        println!("issue {number}: closed, no form matched");
        return Ok(());
    }

    if decided.reopen {
        github.unlabel(number, INVALID)?;
        github.set_state(number, "open", "reopened")?;
        println!("issue {number}: reopened, it now matches a form");
    }

    if decided.ask_for_plugin {
        github.comment_once(number, PLUGIN_MARKER, &plugin_text(&plugins))?;
        github.label(number, NEEDS_PLUGIN)?;
        println!("issue {number}: asked which plugin");
    } else if labels.iter().any(|label| label == NEEDS_PLUGIN) {
        github.unlabel(number, NEEDS_PLUGIN)?;
    }

    if decided.assignees.is_empty() {
        return Ok(());
    }

    let plugin = decided.plugin.unwrap_or_default();
    let (assignable, outside): (Vec<String>, Vec<String>) = decided
        .assignees
        .into_iter()
        .partition(|login| github.assignable(login));

    if !assignable.is_empty() {
        github.send(
            "POST",
            &format!("issues/{number}/assignees"),
            Some(json!({ "assignees": assignable })),
        )?;
    }

    if !outside.is_empty() {
        github.comment_once(number, AUTHORS_MARKER, &authors_text(&plugin, &outside))?;
    }

    println!(
        "issue {number}: {plugin} -> assigned [{}], mentioned [{}]",
        assignable.join(", "),
        outside.join(", ")
    );

    Ok(())
}

pub fn stale_after(updated_at: &str, now: i64) -> bool {
    parse_timestamp(updated_at).is_some_and(|updated| now - updated > STALE_DAYS * 86_400)
}

pub fn parse_timestamp(text: &str) -> Option<i64> {
    let digits: Vec<i64> = text
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .take(6)
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [year, month, day, hour, minute, second] = digits[..] else {
        return None;
    };
    let shifted = if month <= 2 { year - 1 } else { year };
    let era = shifted.div_euclid(400);
    let year_of_era = shifted - era * 400;
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;

    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

fn stale() -> Result<(), String> {
    let github = GitHub::from_environment()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_secs() as i64;
    let waiting = github.get(&format!(
        "issues?state=open&labels={NEEDS_PLUGIN}&per_page=100"
    ))?;

    for issue in waiting.as_array().into_iter().flatten() {
        let Some(number) = issue["number"].as_u64() else {
            continue;
        };

        if !stale_after(issue["updated_at"].as_str().unwrap_or_default(), now) {
            continue;
        }

        github.comment_once(
            number,
            STALE_MARKER,
            "Closing this as no plugin was named. Edit the issue with the plugin and it can be reopened.",
        )?;
        github.set_state(number, "closed", "not_planned")?;
        println!("issue {number}: closed, still no plugin");
    }

    Ok(())
}

/// A way the nightly bug finder made a released addon fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bug {
    pub marker: String,
    pub title: String,
    pub text: String,
}

/// Reads what the bug finder printed: one `REPORT` line with JSON for each addon.
pub fn bugs_in(reports: &str) -> Vec<Bug> {
    reports
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.strip_prefix("REPORT ")?).ok())
        .flat_map(|report| {
            let id = text_of(&report["id"]);
            let crashes = report["crashes"].as_array().cloned().unwrap_or_default();

            crashes
                .into_iter()
                .map(move |crash| bug_of(&id, &crash))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn text_of(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn bug_of(id: &str, crash: &Value) -> Bug {
    let message = text_of(&crash["failure"]["message"]);
    let first = message.lines().next().unwrap_or_default().trim().to_owned();
    let steps: String = crash["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .enumerate()
        .map(|(at, step)| format!("{}. {step}\n", at + 1))
        .collect();
    let test = crash["test"].as_str().map_or_else(String::new, |test| {
        format!("A test that repeats it, for the addon's `tests` folder:\n\n```lua\n{test}```\n\n")
    });

    Bug {
        marker: format!("<!-- astral-bug-finder:{} -->", first.replace("--", "- -")),
        title: format!("{id} fails: {first}"),
        text: format!(
            "The nightly bug finder made `{id}` fail on the simulated phone.\n\n```\n{message}\n```\n\nSteps:\n\n{steps}\n{test}It is reported once. Close it as not planned to never hear of it again."
        ),
    }
}

/// The bugs nobody was told about: neither open nor closed as not planned.
pub fn new_bugs(found: Vec<Bug>, known: &[Value]) -> Vec<Bug> {
    let mut seen = BTreeSet::new();

    found
        .into_iter()
        .filter(|bug| {
            let is_known = known.iter().any(|issue| {
                issue["body"]
                    .as_str()
                    .is_some_and(|body| body.contains(&bug.marker))
            });

            !is_known && seen.insert(bug.marker.clone())
        })
        .collect()
}

fn bugs(reports: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(reports)
        .map_err(|error| format!("Failed to read {}: {error}", reports.display()))?;
    let found = bugs_in(&text);

    if found.is_empty() {
        println!("no addon failed");
        return Ok(());
    }

    let github = GitHub::from_environment()?;
    let mut known = Vec::new();

    for page in 1.. {
        let issues = github.get(&format!(
            "issues?state=all&labels={BUG_FINDER}&per_page=100&page={page}"
        ))?;
        let issues = issues.as_array().cloned().unwrap_or_default();
        let is_last = issues.len() < 100;
        known.extend(
            issues
                .into_iter()
                .filter(|issue| issue["state"] == "open" || issue["state_reason"] == "not_planned"),
        );

        if is_last {
            break;
        }
    }

    let fresh = new_bugs(found, &known);
    let left_out = fresh.len().saturating_sub(MOST_BUGS);

    for bug in fresh.iter().take(MOST_BUGS) {
        github.send(
            "POST",
            "issues",
            Some(json!({
                "title": bug.title,
                "body": format!("{}\n{}", bug.marker, bug.text),
                "labels": [BUG_FINDER],
            })),
        )?;
        println!("reported: {}", bug.title);
    }

    if left_out > 0 {
        println!("{left_out} more were not reported tonight");
    }

    Ok(())
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["triage", number] => triage(number.parse().map_err(|_| USAGE.to_owned())?),
        ["stale"] => stale(),
        ["bugs", reports] => bugs(Path::new(reports)),
        ["forms"] => forms(false),
        ["forms", "--check"] => forms(true),
        _ => Err(USAGE.to_owned()),
    }
}
