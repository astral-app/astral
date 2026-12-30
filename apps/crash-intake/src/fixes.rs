use serde::{Deserialize, Serialize};
use serde_json::Value;

const MAX_NAME: usize = 128;

/// The first version without a crash: of astral, or of the named addon.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fix {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub addon: Option<String>,
    pub version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Verdict {
    pub fixed: Option<Fix>,
    pub refuted: Option<Fix>,
}

pub fn release(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse::<u64>().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];

    parts.next().is_none().then_some(numbers)
}

impl Fix {
    pub fn is_valid(&self) -> bool {
        let named = self.addon.as_deref().is_none_or(|addon| {
            !addon.is_empty()
                && addon.len() <= MAX_NAME
                && addon
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        });

        named && release(&self.version).is_some()
    }

    fn running(&self, environment: &Value) -> Option<String> {
        let Some(addon) = &self.addon else {
            return environment.get("astral")?.as_str().map(str::to_owned);
        };

        environment
            .get("plugin_versions")?
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(|entry| entry.split_once('@'))
            .find(|(id, _)| id == addon)
            .map(|(_, version)| version.to_owned())
    }

    /// Whether a report comes from a version that should not have the crash any more.
    pub fn is_refuted_by(&self, environment: &Value) -> bool {
        self.running(environment)
            .and_then(|version| release(&version))
            .is_some_and(|running| Some(running) >= release(&self.version))
    }
}

/// Settles what is known after a maintainer names a fix. One a newer report disproved is not taken again.
pub fn recorded(known: Verdict, fix: Option<Fix>) -> Verdict {
    if fix.is_some() && fix == known.refuted {
        return known;
    }

    Verdict {
        fixed: fix,
        refuted: known.refuted,
    }
}

#[cfg(test)]
mod tests {
    use super::{Fix, Verdict, recorded};
    use serde_json::json;

    fn astral(version: &str) -> Fix {
        Fix {
            addon: None,
            version: version.to_owned(),
        }
    }

    fn plugin(version: &str) -> Fix {
        Fix {
            addon: Some("astral.valid-user".to_owned()),
            version: version.to_owned(),
        }
    }

    #[test]
    fn only_a_report_from_the_fixed_version_or_later_refutes_a_fix() {
        let environment = json!({
            "astral": "0.36.0",
            "plugin_versions": ["astral.badges@1.0.3", "astral.valid-user@0.0.10"],
        });

        assert!(!astral("0.37.0").is_refuted_by(&environment));
        assert!(astral("0.36.0").is_refuted_by(&environment));
        assert!(astral("0.9.0").is_refuted_by(&environment));
        assert!(!plugin("0.0.11").is_refuted_by(&environment));
        assert!(plugin("0.0.9").is_refuted_by(&environment));
        assert!(!plugin("0.0.9").is_refuted_by(&json!({ "astral": "9.0.0" })));
        assert!(!astral("0.1.0").is_refuted_by(&json!({ "astral": "0.0.1~alpha.3" })));
    }

    #[test]
    fn a_refuted_fix_is_not_recorded_again_but_a_later_one_is() {
        let known = || Verdict {
            fixed: None,
            refuted: Some(astral("0.36.0")),
        };

        assert_eq!(recorded(known(), Some(astral("0.36.0"))), known());
        assert_eq!(
            recorded(known(), Some(astral("0.37.0"))).fixed,
            Some(astral("0.37.0"))
        );
        assert_eq!(recorded(known(), None).fixed, None);
    }

    #[test]
    fn fixes_name_a_plain_version() {
        assert!(astral("0.36.0").is_valid() && plugin("0.0.8").is_valid());
        assert!(!astral("next").is_valid() && !astral("1.2").is_valid());
        assert!(
            !Fix {
                addon: Some("../x y".to_owned()),
                version: "1.0.0".to_owned()
            }
            .is_valid()
        );
    }
}
