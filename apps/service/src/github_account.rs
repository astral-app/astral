use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A linked GitHub account. The number never changes, the name can. Links made before the number was kept have none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubAccount {
    #[serde(rename = "github_login")]
    pub login: String,
    #[serde(rename = "github_id", default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u64>,
}

impl GitHubAccount {
    pub fn from_user(user: &Value) -> Option<Self> {
        Some(Self {
            login: user["login"].as_str()?.to_owned(),
            id: Some(user["id"].as_u64()?),
        })
    }

    pub fn is_same(&self, other: &Self) -> bool {
        match (self.id, other.id) {
            (Some(mine), Some(theirs)) => mine == theirs,
            _ => self.login == other.login,
        }
    }
}
