use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{Map, Value};

const BODIES: &str = include_str!("../discord/bodies.json");
const REFERENCE: &str = "#/components/schemas/";
const ANY: &str = "{}";

type Schemas = Map<String, Value>;

#[derive(Debug, Deserialize)]
pub struct Description {
    routes: BTreeMap<String, Value>,
    schemas: Schemas,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misfit {
    pub place: String,
    pub reason: String,
}

fn is_like(template: &str, method: &str, parts: &[&str]) -> bool {
    let Some((described, path)) = template.split_once(' ') else {
        return false;
    };

    let mut wanted = path.split('/').filter(|part| !part.is_empty());

    described == method
        && parts.iter().all(|part| {
            wanted
                .next()
                .is_some_and(|known| known == ANY || known == *part)
        })
        && wanted.next().is_none()
}

fn path_parts(path: &str) -> Vec<&str> {
    path.split('?')
        .next()
        .unwrap_or_default()
        .split('/')
        .filter(|part| !part.is_empty())
        .collect()
}

fn join(place: &str, name: &str) -> String {
    if place.is_empty() {
        name.to_owned()
    } else {
        format!("{place}.{name}")
    }
}

fn kinds(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(kind) => vec![kind],
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn is_kind(value: &Value, kind: &str) -> bool {
    match kind {
        "null" => value.is_null(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
        "number" => value.is_number(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    }
}

pub(crate) fn is_snowflake(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

pub(crate) fn is_moment(text: &str) -> bool {
    let bytes = text.as_bytes();

    bytes.len() >= 20 && bytes[4] == b'-' && bytes[7] == b'-' && bytes[10] == b'T'
}

struct Reader<'a> {
    schemas: &'a Schemas,
    misfits: Vec<Misfit>,
}

impl<'a> Reader<'a> {
    fn say(&mut self, place: &str, reason: String) {
        self.misfits.push(Misfit {
            place: place.to_owned(),
            reason,
        });
    }

    fn misfits_of(&self, schema: &'a Value, value: &Value, place: &str) -> Vec<Misfit> {
        let mut reader = Reader {
            schemas: self.schemas,
            misfits: Vec::new(),
        };

        reader.read(schema, value, place);

        reader.misfits
    }

    fn resolved(&self, schema: &'a Value) -> &'a Value {
        schema["$ref"]
            .as_str()
            .and_then(|name| self.schemas.get(name.strip_prefix(REFERENCE)?))
            .unwrap_or(schema)
    }

    fn names_another_kind(&self, option: &'a Value, value: &Value) -> bool {
        let kind = self.resolved(&self.resolved(option)["properties"]["type"]);
        let known = kind["enum"].as_array().map_or_else(
            || kind.get("const").into_iter().collect::<Vec<_>>(),
            |options| options.iter().collect(),
        );

        !known.is_empty() && !value["type"].is_null() && !known.contains(&&value["type"])
    }

    fn read_options(&mut self, options: &'a [Value], value: &Value, place: &str) {
        let mut closest: Option<Vec<Misfit>> = None;

        for option in options {
            let misfits = self.misfits_of(option, value, place);

            if misfits.is_empty() {
                return;
            }

            let is_other = self.names_another_kind(option, value)
                || misfits
                    .iter()
                    .any(|misfit| misfit.place == place && misfit.reason.starts_with("must be"));

            if !is_other
                && closest
                    .as_ref()
                    .is_none_or(|closest| misfits.len() < closest.len())
            {
                closest = Some(misfits);
            }
        }

        match closest {
            Some(misfits) => self.misfits.extend(misfits),
            None => self.say(place, "fits none of the kinds Discord describes".to_owned()),
        }
    }

    fn read(&mut self, schema: &'a Value, value: &Value, place: &str) {
        let schema = self.resolved(schema);
        let kinds = kinds(schema);

        if !kinds.is_empty() && !kinds.iter().any(|kind| is_kind(value, kind)) {
            self.say(place, format!("must be {}", kinds.join(" or ")));
            return;
        }

        for part in schema["allOf"].as_array().into_iter().flatten() {
            self.read(part, value, place);
        }

        if let Some(options) = schema["oneOf"].as_array().or(schema["anyOf"].as_array()) {
            self.read_options(options, value, place);
        }

        self.read_choice(schema, value, place);

        match value {
            Value::Object(fields) => self.read_fields(schema, fields, place),
            Value::Array(items) => self.read_items(schema, items, place),
            Value::String(text) => self.read_text(schema, text, place),
            Value::Number(number) => {
                self.read_size(schema, "minimum", "maximum", number.as_f64(), place, "");
            }
            _ => {}
        }
    }

    fn read_choice(&mut self, schema: &Value, value: &Value, place: &str) {
        if schema.get("const").is_some_and(|only| only != value) {
            self.say(place, format!("must be {}", schema["const"]));
        }

        if let Some(options) = schema["enum"].as_array()
            && !options.contains(value)
        {
            self.say(place, format!("{value} is not one of Discord's values"));
        }
    }

    fn read_size(
        &mut self,
        schema: &Value,
        least: &str,
        most: &str,
        size: Option<f64>,
        place: &str,
        unit: &str,
    ) {
        let size = size.unwrap_or_default();

        if let Some(least) = schema[least].as_f64().filter(|least| size < *least) {
            self.say(place, format!("needs at least {least}{unit}"));
        }

        if let Some(most) = schema[most].as_f64().filter(|most| size > *most) {
            self.say(place, format!("takes at most {most}{unit}"));
        }
    }

    fn read_text(&mut self, schema: &Value, text: &str, place: &str) {
        let length = text.chars().count() as f64;
        self.read_size(
            schema,
            "minLength",
            "maxLength",
            Some(length),
            place,
            " characters",
        );

        match schema["format"].as_str() {
            Some("snowflake") if !is_snowflake(text) => {
                self.say(place, "must be an ID".to_owned());
            }
            Some("date-time") if !is_moment(text) => {
                self.say(place, "must be a date and time".to_owned());
            }
            _ => {}
        }
    }

    fn read_items(&mut self, schema: &'a Value, items: &[Value], place: &str) {
        let count = Some(items.len() as f64);
        self.read_size(schema, "minItems", "maxItems", count, place, " entries");

        if let Some(wanted) = schema.get("items") {
            for (index, item) in items.iter().enumerate() {
                self.read(wanted, item, &format!("{place}[{index}]"));
            }
        }
    }

    fn read_fields(&mut self, schema: &'a Value, fields: &Map<String, Value>, place: &str) {
        let required = schema["required"].as_array().into_iter().flatten();

        for name in required.filter_map(Value::as_str) {
            if !fields.contains_key(name) {
                self.say(&join(place, name), "is missing".to_owned());
            }
        }

        let known = schema["properties"].as_object();

        for (name, value) in fields {
            let wanted = known.and_then(|known| known.get(name)).or_else(|| {
                schema
                    .get("additionalProperties")
                    .filter(|rest| rest.is_object())
            });

            if let Some(wanted) = wanted {
                self.read(wanted, value, &join(place, name));
            }
        }
    }
}

impl Description {
    pub fn parse(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }

    pub fn route(&self, method: &str, path: &str) -> Option<&str> {
        let parts = path_parts(path);

        self.routes
            .keys()
            .filter(|template| is_like(template, method, &parts))
            .min_by_key(|template| template.matches(ANY).count())
            .map(String::as_str)
    }

    pub fn routes(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(String::as_str)
    }

    pub fn schema(&self, route: &str) -> Option<&Value> {
        self.routes.get(route)
    }

    pub fn misfits(&self, schema: &Value, value: &Value) -> Vec<Misfit> {
        let mut reader = Reader {
            schemas: &self.schemas,
            misfits: Vec::new(),
        };

        reader.read(schema, value, "");

        reader.misfits
    }
}

fn bodies() -> Option<&'static Description> {
    static READ: OnceLock<Option<Description>> = OnceLock::new();

    READ.get_or_init(|| Description::parse(BODIES).ok())
        .as_ref()
}

pub fn body_misfits(method: &str, path: &str, body: &Value) -> Vec<Misfit> {
    let Some(described) = bodies() else {
        return Vec::new();
    };

    described
        .route(method, path)
        .and_then(|route| described.schema(route))
        .map(|schema| {
            if body.is_null() {
                described.misfits(schema, &Value::Object(Map::new()))
            } else {
                described.misfits(schema, body)
            }
        })
        .unwrap_or_default()
}
