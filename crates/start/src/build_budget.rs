use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

const UNIT_DATA_START: &str = "const UNIT_DATA = ";
const BUDGET_FILE: &str = ".config/build-budget.toml";
const SLOWEST_SHOWN: usize = 10;

#[derive(Deserialize)]
pub struct Budget {
    pub seconds: f64,
    #[serde(default)]
    pub crates: BTreeMap<String, f64>,
}

impl Budget {
    fn limit_for(&self, name: &str) -> f64 {
        self.crates.get(name).copied().unwrap_or(self.seconds)
    }
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Unit {
    pub name: String,
    #[serde(default)]
    pub target: String,
    pub duration: f64,
}

pub fn units(report: &str) -> Result<Vec<Unit>, String> {
    let start = report
        .find(UNIT_DATA_START)
        .ok_or("the timings report has no unit data")?
        + UNIT_DATA_START.len();
    let rest = &report[start..];
    let end = rest
        .find("];")
        .ok_or("the timings report's unit data never ends")?
        + 1;

    serde_json::from_str(&rest[..end]).map_err(|error| format!("timings unit data: {error}"))
}

pub fn over_budget<'a>(units: &'a [Unit], budget: &Budget) -> Vec<(&'a Unit, f64)> {
    units
        .iter()
        .map(|unit| (unit, budget.limit_for(&unit.name)))
        .filter(|(unit, limit)| unit.duration > *limit)
        .collect()
}

fn latest_report(target: &Path) -> Option<std::path::PathBuf> {
    std::fs::read_dir(target.join("cargo-timings"))
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "html")
        })
        .max_by_key(|path| path.metadata().and_then(|meta| meta.modified()).ok())
}

pub fn check(root: &Path, target: &Path) -> Result<(), String> {
    let Some(report) = latest_report(target) else {
        return Ok(());
    };

    let text = std::fs::read_to_string(&report)
        .map_err(|error| format!("Failed to read {}: {error}", report.display()))?;
    let budget_text = std::fs::read_to_string(root.join(BUDGET_FILE))
        .map_err(|error| format!("Failed to read {BUDGET_FILE}: {error}"))?;
    let budget: Budget =
        toml::from_str(&budget_text).map_err(|error| format!("{BUDGET_FILE}: {error}"))?;
    let mut units = units(&text)?;
    units.sort_by(|left, right| right.duration.total_cmp(&left.duration));

    println!("build: slowest units");

    for unit in units.iter().take(SLOWEST_SHOWN) {
        println!("  {:>7.1}s  {} {}", unit.duration, unit.name, unit.target);
    }

    let over = over_budget(&units, &budget);

    if over.is_empty() {
        return Ok(());
    }

    let lines: Vec<String> = over
        .iter()
        .map(|(unit, limit)| {
            format!(
                "{} {} took {:.0}s, over its {:.0}s budget in {BUDGET_FILE}",
                unit.name, unit.target, unit.duration, limit
            )
        })
        .collect();

    Err(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::{Budget, Unit, over_budget, units};

    const REPORT: &str = r#"<script>
const UNIT_DATA = [
  {"i": 1, "name": "astral-core", "version": "0.1.0", "target": " lib", "start": 0.0, "duration": 700.5},
  {"i": 2, "name": "serde", "version": "1.0.0", "target": "", "start": 0.0, "duration": 4.0}
];
const CONCURRENCY_DATA = [];
</script>"#;

    #[test]
    fn units_come_from_the_report() {
        let parsed = units(REPORT).expect("parses");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "astral-core");
        assert_eq!(parsed[1].duration, 4.0);
    }

    #[test]
    fn only_units_past_their_limit_fail() {
        let parsed = units(REPORT).expect("parses");

        let budget = Budget {
            seconds: 600.0,
            crates: [("serde".to_owned(), 2.0)].into(),
        };

        let over: Vec<&Unit> = over_budget(&parsed, &budget)
            .into_iter()
            .map(|(unit, _)| unit)
            .collect();
        assert_eq!(over.len(), 2);

        let generous = Budget {
            seconds: 600.0,
            crates: [("astral-core".to_owned(), 900.0)].into(),
        };

        assert!(over_budget(&parsed, &generous).is_empty());
    }
}
