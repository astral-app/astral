use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Page {
    pub title: String,
    pub sections: Vec<Section>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toolbar: Option<Toolbar>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<Card>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<Card>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<Tile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hero: Option<Hero>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub empty: Option<Empty>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Picture {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    pub source: String,
    pub title: String,
    pub color: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Section {
    pub title: String,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Row {
    pub key: String,
    pub title: String,
    pub icon: String,
    pub kind: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    pub on: bool,
    #[serde(skip_serializing_if = "is_zero")]
    pub steps: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub position: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<RowButton>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RowButton {
    pub key: String,
    pub title: String,
    pub destructive: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub picture: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Toolbar {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chips: Vec<Chip>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<ToolButton>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<Search>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Chip {
    pub key: String,
    pub title: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ToolButton {
    pub key: String,
    pub icon: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Search {
    pub key: String,
    pub placeholder: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    pub key: String,
    pub title: String,
    pub authors: String,
    pub description: String,
    pub version: String,
    pub icon: String,
    pub error: String,
    pub avatars: Vec<String>,
    pub has_settings: bool,
    pub action: String,
    pub action_primary: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action_picture: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub action_key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub preview: String,
    pub menu: bool,
    pub on: bool,
    pub failed: bool,
    pub locked: bool,
    pub group: String,
    pub tag: String,
    pub tag_variant: String,
    pub badge: String,
    pub opens: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tile {
    pub key: String,
    pub title: String,
    pub icon: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Hero {
    pub title: String,
    pub caption: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tone: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Empty {
    pub icon: String,
    pub title: String,
    pub body: String,
    pub button_key: String,
    pub button_title: String,
    pub brand: bool,
}

const fn is_zero(value: &i64) -> bool {
    *value == 0
}

impl Row {
    pub fn new(key: &str, title: &str, icon: &str, kind: i64) -> Self {
        Self {
            key: key.to_owned(),
            title: title.to_owned(),
            icon: icon.to_owned(),
            kind,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    #[must_use]
    pub const fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    #[must_use]
    pub fn stepper(mut self, steps: impl Into<i64>, position: impl Into<i64>) -> Self {
        self.steps = steps.into();
        self.position = position.into();
        self
    }

    #[must_use]
    pub fn button(
        mut self,
        key: impl Into<String>,
        title: impl Into<String>,
        destructive: bool,
    ) -> Self {
        self.button = Some(RowButton {
            key: key.into(),
            title: title.into(),
            destructive,
            picture: String::new(),
        });
        self
    }

    #[must_use]
    pub fn picture_button(
        mut self,
        key: impl Into<String>,
        title: impl Into<String>,
        picture: impl Into<String>,
    ) -> Self {
        self.button = Some(RowButton {
            key: key.into(),
            title: title.into(),
            destructive: false,
            picture: picture.into(),
        });
        self
    }
}

impl Section {
    pub fn new(title: &str, rows: Vec<Row>) -> Self {
        Self {
            title: title.to_owned(),
            rows,
        }
    }
}

impl Page {
    pub fn new(title: &str, sections: Vec<Section>) -> Self {
        Self {
            title: title.to_owned(),
            sections: sections
                .into_iter()
                .filter(|section| !section.rows.is_empty())
                .collect(),
            ..Self::default()
        }
    }

    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|section| &section.rows)
    }
}
