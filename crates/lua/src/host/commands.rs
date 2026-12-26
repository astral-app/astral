use core::ffi::c_int;

use serde_json::{Map, Value, json};

use crate::enums::OptionType;
use crate::handle::Lua;

const MOST_OPTIONS: usize = 25;
const MOST_CHOICES: usize = 25;
const DEEPEST_BRANCH: usize = 2;
const LONGEST_NAME: usize = 32;
const LONGEST_TEXT: usize = 100;
const LONGEST_VALUE: i64 = 6000;
const SUBCOMMAND: i64 = 1;
const SUBCOMMAND_GROUP: i64 = 2;
const COMPLETED: [OptionType; 3] = [OptionType::String, OptionType::Integer, OptionType::Number];
const NUMBERS: [OptionType; 2] = [OptionType::Integer, OptionType::Number];

pub struct Command {
    pub name: String,
    pub description: String,
    pub options: Value,
    actions: Vec<Action>,
    completers: Vec<Completer>,
}

struct Action {
    path: String,
    reference: c_int,
}

struct Completer {
    path: String,
    option: String,
    reference: c_int,
}

/// What someone chose: the subcommand by its names, and the values they gave it.
pub struct Chosen<'a> {
    pub path: String,
    pub values: &'a [Value],
}

pub fn chosen(options: &Value) -> Chosen<'_> {
    let mut path = String::new();
    let mut values = options.as_array().map_or(&[][..], Vec::as_slice);

    while let [branch] = values
        && matches!(branch["type"].as_i64(), Some(SUBCOMMAND | SUBCOMMAND_GROUP))
    {
        path = joined(&path, branch["name"].as_str().unwrap_or_default());
        values = branch["options"].as_array().map_or(&[][..], Vec::as_slice);
    }

    Chosen { path, values }
}

/// The command and options Discord would send for a name such as `note add`.
pub fn under_subcommands<'a>(name: &'a str, options: &Value) -> (&'a str, Value) {
    let mut names = name.split_whitespace();
    let command = names.next().unwrap_or(name);
    let options = names.rev().fold(
        options.clone(),
        |inner, branch| json!([{ "type": SUBCOMMAND, "name": branch, "options": inner }]),
    );

    (command, options)
}

pub fn is_branch(option: &Value) -> bool {
    matches!(option["type"].as_i64(), Some(SUBCOMMAND | SUBCOMMAND_GROUP))
}

fn joined(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path} {name}")
    }
}

impl Command {
    pub fn read(lua: &mut Lua) -> Result<Self, String> {
        let name = text_field(lua, 1, "name", "");
        let description = text_field(lua, 1, "description", "");
        check_name(&name)?;
        check_description(&description)?;

        let mut command = Self {
            name,
            description,
            options: Value::Null,
            actions: Vec::new(),
            completers: Vec::new(),
        };

        match command.read_level(lua, 1, "") {
            Ok(options) => {
                command.options = Value::Array(options);
                Ok(command)
            }
            Err(problem) => {
                command.release(lua);
                Err(problem)
            }
        }
    }

    pub fn release(&self, lua: &mut Lua) {
        for reference in self.references() {
            lua.release(reference);
        }
    }

    pub fn references(&self) -> impl Iterator<Item = c_int> {
        let actions = self.actions.iter().map(|action| action.reference);

        actions.chain(self.completers.iter().map(|completer| completer.reference))
    }

    pub fn action(&self, path: &str) -> Option<c_int> {
        self.actions
            .iter()
            .find(|action| action.path == path)
            .map(|action| action.reference)
    }

    pub fn completer(&self, path: &str, option: &str) -> Option<c_int> {
        self.completers
            .iter()
            .find(|completer| completer.path == path && completer.option == option)
            .map(|completer| completer.reference)
    }

    /// The first option whose value its own limits refuse.
    pub fn refused<'a>(&'a self, chosen: &Chosen) -> Option<&'a str> {
        let options = self.options_at(&chosen.path)?;

        chosen.values.iter().find_map(|given| {
            let option = options
                .iter()
                .find(|option| option["name"] == given["name"])?;

            (!accepts(option, &given["value"]))
                .then(|| option["name"].as_str())
                .flatten()
        })
    }

    fn options_at(&self, path: &str) -> Option<&[Value]> {
        let mut options = self.options.as_array()?;

        for name in path.split_whitespace() {
            options =
                options.iter().find(|option| option["name"] == name)?["options"].as_array()?;
        }

        Some(options)
    }

    fn read_level(
        &mut self,
        lua: &mut Lua,
        index: c_int,
        path: &str,
    ) -> Result<Vec<Value>, String> {
        lua.get_field(index, "subcommands");
        let branches = lua.is_table(-1);

        let read = if branches {
            let branches = lua.absolute(-1);
            self.read_branches(lua, branches, path)
        } else {
            Ok(Vec::new())
        };

        lua.pop(1);
        let read = read?;

        if branches {
            return if has_field(lua, index, "options") || has_field(lua, index, "execute") {
                Err(refusal(
                    "a command with subcommands has no options or execute of its own",
                ))
            } else {
                Ok(read)
            };
        }

        let options = self.read_options(lua, index, path)?;
        lua.get_field(index, "execute");

        if !lua.is_function(-1) {
            lua.pop(1);
            return Err(refusal("execute must be a function"));
        }

        self.actions.push(Action {
            path: path.to_owned(),
            reference: lua.reference(),
        });

        Ok(options)
    }

    fn read_branches(
        &mut self,
        lua: &mut Lua,
        index: c_int,
        path: &str,
    ) -> Result<Vec<Value>, String> {
        if path.split_whitespace().count() >= DEEPEST_BRANCH {
            return Err(refusal("subcommands nest at most two deep"));
        }

        let count = lua.len(index);

        if count == 0 || count as usize > MOST_OPTIONS {
            return Err(refusal("subcommands are 1 to 25"));
        }

        let mut branches = Vec::with_capacity(count as usize);

        for position in 1..=count {
            lua.raw_get_index(index, position);
            let entry = lua.absolute(-1);

            let branch = if lua.is_table(entry) {
                self.read_branch(lua, entry, path)
            } else {
                Err(refusal("each subcommand is a table"))
            };

            lua.pop(1);
            branches.push(branch?);
        }

        Ok(branches)
    }

    fn read_branch(&mut self, lua: &mut Lua, index: c_int, path: &str) -> Result<Value, String> {
        let name = text_field(lua, index, "name", "");
        let description = text_field(lua, index, "description", &name);
        check_name(&name)?;
        check_description(&description)?;

        let kind = if has_field(lua, index, "subcommands") {
            SUBCOMMAND_GROUP
        } else {
            SUBCOMMAND
        };

        let options = self.read_level(lua, index, &joined(path, &name))?;

        Ok(json!({ "type": kind, "name": name, "description": description, "options": options }))
    }

    fn read_options(
        &mut self,
        lua: &mut Lua,
        index: c_int,
        path: &str,
    ) -> Result<Vec<Value>, String> {
        lua.get_field(index, "options");

        if !lua.is_table(-1) {
            lua.pop(1);
            return Ok(Vec::new());
        }

        let list = lua.absolute(-1);
        let count = lua.len(list);
        let mut options = Vec::new();
        let mut problem = (count as usize > MOST_OPTIONS).then(|| refusal("at most 25 options"));

        for position in 1..=count {
            if problem.is_some() {
                break;
            }

            lua.raw_get_index(list, position);
            let entry = lua.absolute(-1);

            match self.read_option(lua, entry, path) {
                Ok(option) => options.push(option),
                Err(wrong) => problem = Some(refusal(&format!("option {position} {wrong}"))),
            }

            lua.pop(1);
        }

        lua.pop(1);

        problem.map_or(Ok(options), Err)
    }

    fn read_option(&mut self, lua: &mut Lua, index: c_int, path: &str) -> Result<Value, String> {
        let is_table = lua.is_table(index);

        let name = if is_table {
            text_field(lua, index, "name", "")
        } else {
            String::new()
        };

        if !is_command_name(&name) {
            return Err("needs a valid name and type".into());
        }

        let kind = OptionType::parse(&text_field(lua, index, "type", "string"))
            .ok_or("needs a valid name and type")?;
        let description = text_field(lua, index, "description", &name);
        lua.get_field(index, "required");
        let required = lua.to_bool(-1);
        lua.pop(1);

        let mut option = Map::new();
        option.insert("name".into(), name.as_str().into());
        option.insert("description".into(), clipped(&description).into());
        option.insert("type".into(), kind.discord_type().into());
        option.insert("required".into(), required.into());
        read_limits(lua, index, kind, &mut option)?;

        lua.get_field(index, "autocomplete");
        let completes = lua.is_function(-1) && COMPLETED.contains(&kind);

        if completes && option.contains_key("choices") {
            lua.pop(1);
            return Err("has either choices or autocomplete".into());
        }

        if completes {
            self.completers.push(Completer {
                path: path.to_owned(),
                option: name,
                reference: lua.reference(),
            });
        } else {
            lua.pop(1);
        }

        option.insert("autocomplete".into(), completes.into());

        Ok(Value::Object(option))
    }
}

fn refusal(problem: &str) -> String {
    format!("astral.commands.register: {problem}")
}

fn is_command_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

fn check_name(name: &str) -> Result<(), String> {
    is_command_name(name)
        .then_some(())
        .ok_or_else(|| refusal("names are 1 to 32 lower-case letters, digits, - or _"))
}

fn check_description(description: &str) -> Result<(), String> {
    (!description.is_empty() && description.chars().count() <= LONGEST_TEXT)
        .then_some(())
        .ok_or_else(|| refusal("descriptions are 1 to 100 characters"))
}

fn clipped(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

fn has_field(lua: &mut Lua, index: c_int, name: &str) -> bool {
    lua.get_field(index, name);
    let present = !lua.is_none_or_nil(-1);
    lua.pop(1);

    present
}

fn text_field(lua: &mut Lua, index: c_int, name: &str, fallback: &str) -> String {
    lua.get_field(index, name);
    let text = lua.is_string(-1).then(|| lua.text(-1)).flatten();
    lua.pop(1);

    text.unwrap_or_else(|| fallback.to_owned())
}

fn json_field(lua: &mut Lua, index: c_int, name: &str) -> Result<Option<Value>, String> {
    if !has_field(lua, index, name) {
        return Ok(None);
    }

    lua.get_field(index, name);
    let value = lua.to_json(-1, 0);
    lua.pop(1);

    value
        .map(Some)
        .ok_or_else(|| format!("has {name} that can't be read"))
}

fn read_limits(
    lua: &mut Lua,
    index: c_int,
    kind: OptionType,
    option: &mut Map<String, Value>,
) -> Result<(), String> {
    for (name, kinds, check) in [
        (
            "choices",
            &COMPLETED[..],
            choices as fn(&Value, OptionType) -> Option<Value>,
        ),
        ("min_value", &NUMBERS, number),
        ("max_value", &NUMBERS, number),
        ("min_length", &[OptionType::String], length),
        ("max_length", &[OptionType::String], length),
        ("channel_types", &[OptionType::Channel], channel_types),
    ] {
        let Some(value) = json_field(lua, index, name)? else {
            continue;
        };

        if !kinds.contains(&kind) {
            return Err(format!("is a {} and can't have {name}", kind.value()));
        }

        let value = check(&value, kind).ok_or_else(|| format!("has a wrong {name}"))?;
        option.insert(name.into(), value);
    }

    for (least, most) in [("min_value", "max_value"), ("min_length", "max_length")] {
        if let (Some(least), Some(most)) = (option.get(least), option.get(most))
            && least.as_f64() > most.as_f64()
        {
            return Err("has a minimum above its maximum".into());
        }
    }

    Ok(())
}

fn number(value: &Value, kind: OptionType) -> Option<Value> {
    let fits = if kind == OptionType::Integer {
        value.is_i64()
    } else {
        value.is_number()
    };

    fits.then(|| value.clone())
}

fn length(value: &Value, _: OptionType) -> Option<Value> {
    value
        .as_i64()
        .filter(|length| (0..=LONGEST_VALUE).contains(length))
        .map(Value::from)
}

fn channel_types(value: &Value, _: OptionType) -> Option<Value> {
    value
        .as_array()
        .is_some_and(|kinds| !kinds.is_empty() && kinds.iter().all(Value::is_u64))
        .then(|| value.clone())
}

fn choices(value: &Value, kind: OptionType) -> Option<Value> {
    let entries = value
        .as_array()
        .filter(|entries| (1..=MOST_CHOICES).contains(&entries.len()))?;

    entries
        .iter()
        .map(|entry| choice(entry, kind))
        .collect::<Option<Vec<_>>>()
        .map(Value::Array)
}

fn choice(entry: &Value, kind: OptionType) -> Option<Value> {
    let value = entry.get("value").unwrap_or(entry);

    let fits = match value {
        Value::String(text) => {
            kind == OptionType::String && !text.is_empty() && text.chars().count() <= LONGEST_TEXT
        }
        Value::Number(_) => kind != OptionType::String && number(value, kind).is_some(),
        _ => false,
    };

    let name = match entry.get("name") {
        Some(name) => name.as_str()?.to_owned(),
        None => value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned),
    };

    (fits && !name.is_empty()).then(|| json!({ "name": clipped(&name), "value": value }))
}

fn equal(left: &Value, right: &Value) -> bool {
    match (left.as_f64(), right.as_f64()) {
        (Some(left), Some(right)) => left.total_cmp(&right).is_eq(),
        _ => left == right,
    }
}

fn accepts(option: &Value, value: &Value) -> bool {
    let within = |amount: Option<f64>, least: &str, most: &str| {
        amount.is_none_or(|amount| {
            option[least].as_f64().is_none_or(|least| amount >= least)
                && option[most].as_f64().is_none_or(|most| amount <= most)
        })
    };

    let characters = value
        .as_str()
        .and_then(|text| u32::try_from(text.chars().count()).ok());

    option["choices"]
        .as_array()
        .is_none_or(|choices| choices.iter().any(|choice| equal(&choice["value"], value)))
        && within(value.as_f64(), "min_value", "max_value")
        && within(characters.map(f64::from), "min_length", "max_length")
}

/// Gives each file option the file Discord uploaded for it instead of that file's number.
pub fn with_files(values: &[Value], attachments: &Value) -> Vec<Value> {
    values
        .iter()
        .map(|given| {
            if given["type"].as_i64() != Some(OptionType::Attachment.discord_type()) {
                return given.clone();
            }

            let wanted = plain(&given["value"]);
            let file = attachments
                .as_array()
                .into_iter()
                .flatten()
                .find(|file| plain(&file["id"]) == wanted);

            match file {
                Some(file) => json!({ "name": given["name"], "value": file }),
                None => given.clone(),
            }
        })
        .collect()
}

fn plain(id: &Value) -> String {
    id.as_str().map_or_else(|| id.to_string(), str::to_owned)
}
