//! What a question on screen says, as the engine asks it and each phone draws it.

use serde_json::{Value, json};

/// One line under a question, with an icon before it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Detail {
    pub icon: String,
    pub text: String,
}

impl Detail {
    pub fn new(icon: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            icon: icon.into(),
            text: text.into(),
        }
    }
}

/// A question with a yes and a no.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question {
    pub title: String,
    pub subtitle: String,
    pub message: String,
    pub icon: String,
    pub image: String,
    pub details: Vec<Detail>,
    pub confirm: String,
    pub cancel: String,
    pub destructive: bool,
}

/// Which wheels a date question shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateMode {
    #[default]
    Date,
    Time,
    DateTime,
}

/// A question answered with a moment, in milliseconds since 1970.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DateQuestion {
    pub title: String,
    pub mode: DateMode,
    pub initial: Option<i64>,
    pub minimum: Option<i64>,
    pub maximum: Option<i64>,
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

impl Question {
    pub fn to_value(&self) -> Value {
        let details: Vec<Value> = self
            .details
            .iter()
            .map(|detail| json!({ "icon": detail.icon, "text": detail.text }))
            .collect();

        json!({
            "title": self.title,
            "subtitle": self.subtitle,
            "message": self.message,
            "icon": self.icon,
            "image": self.image,
            "details": details,
            "confirm": self.confirm,
            "cancel": self.cancel,
            "destructive": self.destructive,
        })
    }

    pub fn from_value(value: &Value) -> Self {
        let details = value["details"].as_array().into_iter().flatten();

        Self {
            title: text(value, "title"),
            subtitle: text(value, "subtitle"),
            message: text(value, "message"),
            icon: text(value, "icon"),
            image: text(value, "image"),
            details: details
                .map(|detail| Detail::new(text(detail, "icon"), text(detail, "text")))
                .collect(),
            confirm: text(value, "confirm"),
            cancel: text(value, "cancel"),
            destructive: value["destructive"].as_bool() == Some(true),
        }
    }
}

impl DateMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::Time => "time",
            Self::DateTime => "datetime",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        [Self::Date, Self::Time, Self::DateTime]
            .into_iter()
            .find(|mode| mode.name() == name)
    }
}

impl DateQuestion {
    pub fn to_value(&self) -> Value {
        json!({
            "title": self.title,
            "mode": self.mode.name(),
            "initial": self.initial,
            "minimum": self.minimum,
            "maximum": self.maximum,
        })
    }

    pub fn from_value(value: &Value) -> Self {
        Self {
            title: text(value, "title"),
            mode: DateMode::named(value["mode"].as_str().unwrap_or_default()).unwrap_or_default(),
            initial: value["initial"].as_i64(),
            minimum: value["minimum"].as_i64(),
            maximum: value["maximum"].as_i64(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_survives_the_way_to_the_phone() {
        let question = Question {
            title: "Install?".into(),
            subtitle: "by astral".into(),
            message: "It adds a button.".into(),
            icon: "res://a".into(),
            image: "https://example.com/a.png".into(),
            details: vec![Detail::new("res://b", "Signed")],
            confirm: "Install".into(),
            cancel: "Cancel".into(),
            destructive: true,
        };

        assert_eq!(Question::from_value(&question.to_value()), question);
    }

    #[test]
    fn a_date_question_survives_the_way_to_the_phone() {
        let question = DateQuestion {
            title: "When?".into(),
            mode: DateMode::DateTime,
            initial: Some(1),
            minimum: None,
            maximum: Some(-2),
        };

        assert_eq!(DateQuestion::from_value(&question.to_value()), question);
    }
}
