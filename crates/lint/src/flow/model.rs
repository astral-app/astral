use serde::Serialize;

use super::text::TextPart;

#[derive(Debug, Clone, Default, Serialize)]
pub struct Flow {
    pub lanes: Vec<Lane>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Lane {
    pub pointer: String,
    pub kind: &'static str,
    pub title: String,
    pub category: String,
    pub fields: Vec<FieldView>,
    pub saved_as: Option<String>,
    pub branches: Vec<Branch>,
    pub code: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Branch {
    pub label: String,
    pub block: String,
    pub end: usize,
    pub inputs: Vec<Input>,
    pub condition: Option<FieldView>,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Input {
    pub name: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Step {
    pub pointer: String,
    pub index: usize,
    pub kind: &'static str,
    pub title: String,
    pub category: String,
    pub summary: String,
    pub fields: Vec<FieldView>,
    pub branches: Vec<Branch>,
    pub values: Vec<ScopeValue>,
    pub code: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScopeValue {
    pub label: String,
    pub code: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Choice {
    pub label: String,
    pub code: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Missing {
    pub label: String,
    pub note: String,
    pub mode: &'static str,
    pub pointer: String,
    pub lua: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct FieldView {
    pub pointer: String,
    pub label: String,
    pub control: &'static str,
    pub text: String,
    pub parts: Vec<TextPart>,
    pub code: String,
    pub note: String,
    pub choices: Vec<Choice>,
    pub fields: Vec<FieldView>,
    pub missing: Vec<Missing>,
    pub removable: bool,
}
