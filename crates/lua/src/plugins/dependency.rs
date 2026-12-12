use semver::{Version, VersionReq};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    pub id: String,
    pub range: Option<VersionReq>,
}

impl Dependency {
    pub fn from_toml(value: &toml::Value) -> Option<Self> {
        if let Some(id) = value.as_str() {
            return Some(Self::any(id));
        }

        let table = value.as_table()?;
        Self::ranged(
            table.get("id")?.as_str()?,
            table.get("version").and_then(toml::Value::as_str),
        )
    }

    pub fn from_json(value: &serde_json::Value) -> Option<Self> {
        if let Some(id) = value.as_str() {
            return Some(Self::any(id));
        }

        Self::ranged(
            value.get("id")?.as_str()?,
            value.get("version").and_then(serde_json::Value::as_str),
        )
    }

    pub fn accepts(&self, version: &str) -> bool {
        self.range.as_ref().is_none_or(|range| {
            Version::parse(version).is_ok_and(|version| range.matches(&version))
        })
    }

    pub fn describe(&self) -> String {
        match &self.range {
            Some(range) => format!("{} {range}", self.id),
            None => self.id.clone(),
        }
    }

    fn any(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            range: None,
        }
    }

    pub(crate) fn ranged(id: &str, range: Option<&str>) -> Option<Self> {
        let range = match range {
            Some(range) => Some(VersionReq::parse(range).ok()?),
            None => None,
        };

        Some(Self {
            id: id.to_owned(),
            range,
        })
    }
}
