//! Writes the TypeScript types of the studio's tools, and of the service the studio calls, from the
//! Rust types they read and answer with.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;
use std::path::{Path, PathBuf};

use astral_tools_build::repo;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;

use syn::{
    Attribute, Expr, Fields, GenericArgument, Item, ItemEnum, ItemStruct, Lit, LitStr, Meta,
    PathArguments, Token, Type, UseTree,
};

const TABLE: [&str; 4] = ["crates", "studio", "src", "tools.rs"];
const TABLE_CRATE: &str = "studio";
const TABLE_MACRO: &str = "tools";
const SERVICE_CRATE: &str = "service";

/// The types of the studio's requests to the service and of its answers, by module.
const SERVICE_TYPES: [(&str, &str, Direction); 13] = [
    ("account", "Me", Direction::Reply),
    ("api", "Failure", Direction::Reply),
    ("mirror", "Profile", Direction::Reply),
    ("relay", "Answered", Direction::Reply),
    ("relay", "Asked", Direction::Input),
    ("signal", "Answered", Direction::Reply),
    ("signal", "Offered", Direction::Reply),
    ("signal", "Paired", Direction::Reply),
    ("studio_files", "FileList", Direction::Input),
    ("studio_files", "Missing", Direction::Reply),
    ("studio_shares", "Share", Direction::Input),
    ("studio_shares", "Shared", Direction::Reply),
    ("studio_shares", "SharedAddon", Direction::Reply),
];

const PROJECTS_CRATE: &str = "studio_projects";
const PROJECTS_MODULE: &str = "merge";
const PROJECTS_TYPE: &str = "State";

const OUTPUT: [&str; 6] = ["apps", "web", "src", "studio", "engine", "rust"];
const TABLE_FILE: &str = "tools.gen.ts";
const GENERATED: &str = ".gen.ts";
const JSON_TYPES: [&str; 2] = ["JsonObject", "JsonValue"];
const CRATE_PREFIX: &str = "astral_";
const NULLABLE: &str = " | null";
const USAGE: &str = "usage: studio types [--check]";

struct Tool {
    name: String,
    input: Type,
    reply: Type,
}

struct Table(Vec<Tool>);

impl Parse for Table {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut tools = Vec::new();

        while !input.is_empty() {
            input.call(Attribute::parse_outer)?;
            let name: LitStr = input.parse()?;
            input.parse::<Token![:]>()?;
            let asked: Type = input.parse()?;
            input.parse::<Token![=>]>()?;
            let reply: Type = input.parse()?;
            input.parse::<Token![=]>()?;
            input.parse::<Expr>()?;
            input.parse::<Token![;]>()?;
            tools.push(Tool {
                name: name.value(),
                input: asked,
                reply,
            });
        }

        Ok(Self(tools))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Direction {
    Input,
    Reply,
}

struct Module {
    crate_name: String,
    path: Vec<String>,
    items: Vec<Item>,
}

impl Module {
    fn file_name(&self) -> String {
        std::iter::once(&self.crate_name)
            .chain(&self.path)
            .map(|part| part.replace('_', "-"))
            .collect::<Vec<_>>()
            .join("-")
    }

    fn alias(&self) -> String {
        std::iter::once(&self.crate_name)
            .chain(&self.path)
            .map(|part| pascal(part))
            .collect()
    }
}

type Place = (usize, String);

#[derive(Default)]
struct Imports {
    json: BTreeSet<&'static str>,
    modules: BTreeSet<usize>,
}

struct Types {
    modules: RefCell<Vec<&'static Module>>,
    wanted: RefCell<BTreeMap<Place, Direction>>,
    queue: RefCell<VecDeque<Place>>,
}

fn pascal(name: &str) -> String {
    name.split(['_', '-'])
        .map(|word| {
            let mut letters = word.chars();

            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect()
}

fn snake(name: &str) -> String {
    let mut out = String::new();

    for letter in name.chars() {
        if letter.is_uppercase() && !out.is_empty() {
            out.push('_');
        }

        out.extend(letter.to_lowercase());
    }

    out
}

fn renamed(name: &str, rule: Option<&str>, is_variant: bool) -> Result<String, String> {
    let words = if is_variant {
        snake(name)
    } else {
        name.to_owned()
    };

    match rule {
        None => Ok(name.to_owned()),
        Some("snake_case") => Ok(words),
        Some("lowercase") => Ok(name.to_lowercase()),
        Some("kebab-case") => Ok(words.replace('_', "-")),
        Some("camelCase") => {
            let pascal = pascal(&words);

            Ok(pascal[..1].to_lowercase() + &pascal[1..])
        }
        Some(other) => Err(format!("serde's rename_all = \"{other}\" is not supported")),
    }
}

#[derive(Default)]
struct Serde {
    flags: BTreeSet<String>,
    values: BTreeMap<String, String>,
}

impl Serde {
    fn of(attributes: &[Attribute]) -> Result<Self, String> {
        let mut found = Self::default();

        for attribute in attributes {
            if !attribute.path().is_ident("serde") {
                continue;
            }

            let options = attribute
                .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
                .map_err(|error| error.to_string())?;

            for option in options {
                let name = option
                    .path()
                    .get_ident()
                    .map(ToString::to_string)
                    .unwrap_or_default();

                if let Meta::NameValue(pair) = &option
                    && let Expr::Lit(value) = &pair.value
                    && let Lit::Str(text) = &value.lit
                {
                    found.values.insert(name.clone(), text.value());
                }

                found.flags.insert(name);
            }
        }

        Ok(found)
    }

    fn has(&self, name: &str) -> bool {
        self.flags.contains(name)
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn is_skipped(&self, direction: Direction) -> bool {
        self.has("skip")
            || match direction {
                Direction::Input => self.has("skip_deserializing"),
                Direction::Reply => self.has("skip_serializing"),
            }
    }
}

fn item_name(item: &Item) -> Option<String> {
    match item {
        Item::Struct(found) => Some(found.ident.to_string()),
        Item::Enum(found) => Some(found.ident.to_string()),
        Item::Type(found) => Some(found.ident.to_string()),
        _ => None,
    }
}

fn used_path(tree: &UseTree, wanted: &str, before: &mut Vec<String>) -> Option<Vec<String>> {
    match tree {
        UseTree::Path(path) => {
            before.push(path.ident.to_string());
            let found = used_path(&path.tree, wanted, before);
            before.pop();
            found
        }
        UseTree::Name(name) if name.ident == "self" && before.last()? == wanted => {
            Some(before.clone())
        }
        UseTree::Name(name) if name.ident == wanted => {
            Some([before.as_slice(), &[wanted.to_owned()]].concat())
        }
        UseTree::Rename(rename) if rename.rename == wanted => {
            Some([before.as_slice(), &[rename.ident.to_string()]].concat())
        }
        UseTree::Group(group) => group
            .items
            .iter()
            .find_map(|tree| used_path(tree, wanted, before)),
        _ => None,
    }
}

fn module_file(crate_name: &str, path: &[String]) -> Option<PathBuf> {
    let home = if crate_name == SERVICE_CRATE {
        "apps"
    } else {
        "crates"
    };

    let source = repo::path(&[home, &crate_name.replace('_', "-"), "src"]);

    if path.is_empty() {
        return Some(source.join("lib.rs"));
    }

    let base = path.iter().fold(source, |folder, part| folder.join(part));

    [base.with_extension("rs"), base.join("mod.rs")]
        .into_iter()
        .find(|file| file.is_file())
}

fn is_optional(kind: &Type) -> bool {
    matches!(kind, Type::Path(path) if path.path.segments.last().is_some_and(|last| last.ident == "Option"))
}

fn quoted(text: &str) -> String {
    format!("'{text}'")
}

fn key(name: &str) -> String {
    if name.contains('-') {
        quoted(name)
    } else {
        name.to_owned()
    }
}

fn arguments(segment: &syn::PathSegment) -> Vec<&Type> {
    let PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return Vec::new();
    };

    arguments
        .args
        .iter()
        .filter_map(|argument| match argument {
            GenericArgument::Type(kind) => Some(kind),
            _ => None,
        })
        .collect()
}

struct Object<'a> {
    fields: &'a Fields,
    rule: Option<&'a str>,
    first: Option<String>,
    all_default: bool,
}

impl Types {
    fn new() -> Self {
        Self {
            modules: RefCell::default(),
            wanted: RefCell::default(),
            queue: RefCell::default(),
        }
    }

    fn module(&self, index: usize) -> &'static Module {
        self.modules.borrow()[index]
    }

    fn open(&self, crate_name: &str, path: &[String]) -> Result<Option<usize>, String> {
        if let Some(known) = self
            .modules
            .borrow()
            .iter()
            .position(|module| module.crate_name == crate_name && module.path == path)
        {
            return Ok(Some(known));
        }

        let Some(file) = module_file(crate_name, path) else {
            return Ok(None);
        };

        let source = std::fs::read_to_string(&file)
            .map_err(|error| format!("Failed to read {}: {error}", file.display()))?;
        let parsed = syn::parse_file(&source)
            .map_err(|error| format!("Failed to parse {}: {error}", file.display()))?;
        let module = Box::leak(Box::new(Module {
            crate_name: crate_name.to_owned(),
            path: path.to_vec(),
            items: parsed.items,
        }));
        let mut modules = self.modules.borrow_mut();
        modules.push(module);

        Ok(Some(modules.len() - 1))
    }

    fn find(
        &self,
        from: usize,
        path: &[String],
        may_descend: bool,
    ) -> Result<Option<Place>, String> {
        let module = self.module(from);
        let (first, rest) = path.split_first().ok_or("an empty path")?;

        match first.as_str() {
            "crate" => return self.within(&module.crate_name, &[], rest),
            "self" => return self.within(&module.crate_name, &module.path, rest),
            "super" => {
                let parent = &module.path[..module.path.len().saturating_sub(1)];

                return self.within(&module.crate_name, parent, rest);
            }
            _ => {}
        }

        if let Some(name) = first.strip_prefix(CRATE_PREFIX)
            && !rest.is_empty()
        {
            return self.within(name, &[], rest);
        }

        if rest.is_empty()
            && module
                .items
                .iter()
                .any(|item| item_name(item).as_deref() == Some(first))
        {
            return Ok(Some((from, first.clone())));
        }

        for item in &module.items {
            if let Item::Use(used) = item
                && let Some(full) = used_path(&used.tree, first, &mut Vec::new())
                && full.first() != Some(first)
            {
                return self.find(from, &[full.as_slice(), rest].concat(), true);
            }
        }

        if rest.is_empty() || !may_descend {
            return Ok(None);
        }

        self.within(&module.crate_name, &module.path, path)
    }

    fn within(
        &self,
        crate_name: &str,
        base: &[String],
        path: &[String],
    ) -> Result<Option<Place>, String> {
        let Some((name, folders)) = path.split_last() else {
            return Ok(None);
        };

        for depth in (0..=folders.len()).rev() {
            let module = [base, &folders[..depth]].concat();

            if let Some(opened) = self.open(crate_name, &module)? {
                let left = [&folders[depth..], std::slice::from_ref(name)].concat();

                return self.find(opened, &left, false);
            }
        }

        Ok(None)
    }

    fn want(&self, place: Place, direction: Direction) {
        let mut wanted = self.wanted.borrow_mut();
        let known = wanted.get(&place).copied();

        if known.is_none_or(|known| known < direction) {
            wanted.insert(place.clone(), direction);
            self.queue.borrow_mut().push_back(place);
        }
    }

    fn named(
        &self,
        from: usize,
        path: &syn::Path,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        let last = path.segments.last().ok_or("an empty path")?;
        let name = last.ident.to_string();
        let given = arguments(last);

        let text = |index: usize, imports: &mut Imports| {
            let kind = given
                .get(index)
                .ok_or_else(|| format!("{name} is missing a type argument"))?;

            self.text(from, kind, direction, imports)
        };

        match name.as_str() {
            "String" | "str" | "char" => return Ok("string".to_owned()),
            "bool" => return Ok("boolean".to_owned()),
            "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
            | "f32" | "f64" => return Ok("number".to_owned()),
            "Nothing" => return Ok("null".to_owned()),
            "Value" => {
                imports.json.insert("JsonValue");

                return Ok("JsonValue".to_owned());
            }
            "Json" | "Box" | "Arc" => return text(0, imports),
            "Option" => return Ok(text(0, imports)? + NULLABLE),
            "Vec" | "VecDeque" | "BTreeSet" | "HashSet" => {
                return Ok(format!("Array<{}>", text(0, imports)?));
            }
            "Map" | "BTreeMap" | "HashMap" if given.len() == 2 => {
                let value = text(1, imports)?;

                if value == "JsonValue" {
                    imports.json.insert("JsonObject");

                    return Ok("JsonObject".to_owned());
                }

                return Ok(format!("Record<string, {value}>"));
            }
            _ => {}
        }

        let parts: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        let place = self.find(from, &parts, true)?.ok_or_else(|| {
            format!(
                "{} is not found from {}",
                parts.join("::"),
                self.module(from).file_name()
            )
        })?;

        let written = if place.0 == from {
            place.1.clone()
        } else {
            imports.modules.insert(place.0);
            format!("{}.{}", self.module(place.0).alias(), place.1)
        };

        self.want(place, direction);

        Ok(written)
    }

    fn text(
        &self,
        from: usize,
        kind: &Type,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        match kind {
            Type::Path(path) => self.named(from, &path.path, direction, imports),
            Type::Reference(reference) => self.text(from, &reference.elem, direction, imports),
            Type::Slice(slice) => Ok(format!(
                "Array<{}>",
                self.text(from, &slice.elem, direction, imports)?
            )),
            Type::Tuple(tuple) if tuple.elems.is_empty() => Ok("null".to_owned()),
            Type::Tuple(tuple) => {
                let elements = tuple
                    .elems
                    .iter()
                    .map(|element| self.text(from, element, direction, imports))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(format!("[{}]", elements.join(", ")))
            }
            Type::Array(array) => {
                let element = self.text(from, &array.elem, direction, imports)?;

                let Expr::Lit(length) = &array.len else {
                    return Ok(format!("Array<{element}>"));
                };

                let Lit::Int(length) = &length.lit else {
                    return Ok(format!("Array<{element}>"));
                };

                let length: usize = length.base10_parse().map_err(|error| error.to_string())?;

                Ok(format!("[{}]", vec![element; length].join(", ")))
            }
            _ => Err("a type that has no JSON form".to_owned()),
        }
    }

    fn fields(
        &self,
        from: usize,
        object: Object,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        let mut own: Vec<String> = object.first.into_iter().collect();
        let mut merged = Vec::new();

        for field in object.fields {
            let serde = Serde::of(&field.attrs)?;

            if serde.is_skipped(direction) {
                continue;
            }

            let mut text = self.text(from, &field.ty, direction, imports)?;

            if direction == Direction::Reply
                && serde.value("skip_serializing_if") == Some("Option::is_none")
            {
                text.truncate(text.len() - NULLABLE.len());
            }

            if serde.has("flatten") {
                merged.push(text);
                continue;
            }

            let ident = field.ident.as_ref().ok_or("a field without a name")?;

            let name = match serde.value("rename") {
                Some(name) => name.to_owned(),
                None => renamed(
                    ident.to_string().trim_start_matches("r#"),
                    object.rule,
                    false,
                )?,
            };

            let may_miss = match direction {
                Direction::Input => {
                    object.all_default || serde.has("default") || is_optional(&field.ty)
                }
                Direction::Reply => serde.has("skip_serializing_if"),
            };

            let mark = if may_miss { "?" } else { "" };
            own.push(format!("{}{mark}: {text}", key(&name)));
        }

        if !own.is_empty() || merged.is_empty() {
            merged.insert(0, format!("{{ {} }}", own.join("; ")));
        }

        Ok(merged.join(" & "))
    }

    fn structure(
        &self,
        from: usize,
        item: &ItemStruct,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        let serde = Serde::of(&item.attrs)?;

        match &item.fields {
            Fields::Named(_) => self.fields(
                from,
                Object {
                    fields: &item.fields,
                    rule: serde.value("rename_all"),
                    first: None,
                    all_default: serde.has("default"),
                },
                direction,
                imports,
            ),
            Fields::Unnamed(fields) => {
                let elements = fields
                    .unnamed
                    .iter()
                    .map(|field| self.text(from, &field.ty, direction, imports))
                    .collect::<Result<Vec<_>, _>>()?;

                Ok(match elements.as_slice() {
                    [only] => only.clone(),
                    _ => format!("[{}]", elements.join(", ")),
                })
            }
            Fields::Unit => Ok("null".to_owned()),
        }
    }

    fn choice(
        &self,
        from: usize,
        item: &ItemEnum,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        let serde = Serde::of(&item.attrs)?;
        let mut choices = Vec::new();

        for variant in &item.variants {
            let own = Serde::of(&variant.attrs)?;

            if own.is_skipped(direction) {
                continue;
            }

            let name = quoted(&match own.value("rename") {
                Some(name) => name.to_owned(),
                None => renamed(&variant.ident.to_string(), serde.value("rename_all"), true)?,
            });
            let rule = own
                .value("rename_all")
                .or_else(|| serde.value("rename_all_fields"));

            let body = |imports: &mut Imports, first: Option<String>| match &variant.fields {
                Fields::Unnamed(fields) if fields.unnamed.len() == 1 => {
                    let inner = self.text(from, &fields.unnamed[0].ty, direction, imports)?;

                    Ok(match first {
                        Some(first) => format!("{{ {first} }} & {inner}"),
                        None => inner,
                    })
                }
                Fields::Unnamed(_) if first.is_some() => {
                    Err(format!("{name} holds several unnamed values"))
                }
                Fields::Unnamed(fields) => {
                    let elements = fields
                        .unnamed
                        .iter()
                        .map(|field| self.text(from, &field.ty, direction, imports))
                        .collect::<Result<Vec<_>, _>>()?;

                    Ok(format!("[{}]", elements.join(", ")))
                }
                fields => self.fields(
                    from,
                    Object {
                        fields,
                        rule,
                        first,
                        all_default: false,
                    },
                    direction,
                    imports,
                ),
            };

            choices.push(if serde.has("untagged") {
                body(imports, None)?
            } else if let Some(tag) = serde.value("tag") {
                body(imports, Some(format!("{}: {name}", key(tag))))?
            } else if matches!(variant.fields, Fields::Unit) {
                name
            } else {
                format!("{{ {name}: {} }}", body(imports, None)?)
            });
        }

        Ok(choices.join(" | "))
    }

    fn declared(
        &self,
        place: &Place,
        direction: Direction,
        imports: &mut Imports,
    ) -> Result<String, String> {
        let (from, name) = place;
        let item = self
            .module(*from)
            .items
            .iter()
            .find(|item| item_name(item).as_deref() == Some(name))
            .ok_or_else(|| format!("{name} is gone"))?;

        let body = match item {
            Item::Struct(item) => self.structure(*from, item, direction, imports),
            Item::Enum(item) => self.choice(*from, item, direction, imports),
            Item::Type(item) => self.text(*from, &item.ty, direction, imports),
            _ => Err("not a type".to_owned()),
        }
        .map_err(|error| format!("{}: {name}: {error}", self.module(*from).file_name()))?;

        Ok(format!("export type {name} = {body};\n"))
    }

    fn header(&self, imports: &Imports) -> String {
        let mut header = String::new();
        let json: Vec<&str> = JSON_TYPES
            .into_iter()
            .filter(|name| imports.json.contains(name))
            .collect();

        if !json.is_empty() {
            let _ = writeln!(
                header,
                "import type {{ {} }} from '~/json';\n",
                json.join(", ")
            );
        }

        let mut modules: Vec<&Module> = imports
            .modules
            .iter()
            .map(|index| self.module(*index))
            .collect();
        modules.sort_by_key(|module| module.file_name());

        for module in &modules {
            let _ = writeln!(
                header,
                "import type * as {} from './{}.gen';",
                module.alias(),
                module.file_name()
            );
        }

        if !modules.is_empty() {
            header.push('\n');
        }

        header
    }
}

fn table() -> Result<Vec<Tool>, String> {
    let path = repo::path(&TABLE);
    let source = std::fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let file = syn::parse_file(&source)
        .map_err(|error| format!("Failed to parse {}: {error}", path.display()))?;

    file.items
        .iter()
        .find_map(|item| match item {
            Item::Macro(found) if found.mac.path.is_ident(TABLE_MACRO) => Some(&found.mac),
            _ => None,
        })
        .ok_or_else(|| format!("{} has no tools! table", path.display()))?
        .parse_body::<Table>()
        .map(|Table(tools)| tools)
        .map_err(|error| format!("Failed to read the tools! table: {error}"))
}

/// The generated files by name.
pub fn generated() -> Result<BTreeMap<String, String>, String> {
    let types = Types::new();
    let start = types
        .open(TABLE_CRATE, &[TABLE_MACRO.to_owned()])?
        .ok_or("the tools module is gone")?;
    let mut imports = Imports::default();
    let mut listed = String::from("export type Tools = {\n");

    for Tool { name, input, reply } in table()? {
        let explained = |error: String| format!("The tool {name}: {error}");
        let input = types
            .text(start, &input, Direction::Input, &mut imports)
            .map_err(explained)?;
        let reply = types
            .text(start, &reply, Direction::Reply, &mut imports)
            .map_err(explained)?;
        let _ = writeln!(listed, "\t{name}: {{ input: {input}; reply: {reply} }};");
    }

    listed.push_str("};\n");

    for (module, name, direction) in SERVICE_TYPES {
        let opened = types
            .open(SERVICE_CRATE, &[module.to_owned()])?
            .ok_or_else(|| format!("the service's {module} module is gone"))?;
        types.want((opened, name.to_owned()), direction);
    }

    let projects = types
        .open(PROJECTS_CRATE, &[PROJECTS_MODULE.to_owned()])?
        .ok_or("the studio projects' merge module is gone")?;
    types.want((projects, PROJECTS_TYPE.to_owned()), Direction::Reply);

    loop {
        let next = types.queue.borrow_mut().pop_front();

        let Some(place) = next else {
            break;
        };

        let direction = types.wanted.borrow()[&place];
        types.declared(&place, direction, &mut Imports::default())?;
    }

    let wanted = types.wanted.borrow().clone();
    let mut files = BTreeMap::from([(TABLE_FILE.to_owned(), types.header(&imports) + &listed)]);
    let modules: BTreeSet<usize> = wanted.keys().map(|(module, _)| *module).collect();

    for module in modules {
        let mut imports = Imports::default();
        let mut bodies = Vec::new();

        for (place, direction) in wanted.iter().filter(|(place, _)| place.0 == module) {
            bodies.push(types.declared(place, *direction, &mut imports)?);
        }

        files.insert(
            types.module(module).file_name() + GENERATED,
            types.header(&imports) + &bodies.join("\n"),
        );
    }

    Ok(files)
}

fn written(folder: &Path) -> Result<BTreeMap<String, String>, String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Ok(BTreeMap::new());
    };

    entries
        .filter_map(Result::ok)
        .map(|entry| {
            std::fs::read_to_string(entry.path())
                .map(|text| (entry.file_name().to_string_lossy().into_owned(), text))
                .map_err(|error| format!("Failed to read {}: {error}", entry.path().display()))
        })
        .collect()
}

/// Whether the committed types are the ones the Rust types give.
pub fn check() -> Result<(), String> {
    let folder = repo::path(&OUTPUT);

    if written(&folder)? == generated()? {
        return Ok(());
    }

    Err(format!(
        "{} is stale; run whizzler astral studio types",
        repo::relative(&folder)
    ))
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [] => {}
        [flag] if flag == "--check" => return check(),
        _ => return Err(USAGE.into()),
    }

    let folder = repo::path(&OUTPUT);
    let files = generated()?;
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("Failed to create {}: {error}", folder.display()))?;

    for outdated in written(&folder)?
        .keys()
        .filter(|name| !files.contains_key(*name))
    {
        std::fs::remove_file(folder.join(outdated))
            .map_err(|error| format!("Failed to remove {outdated}: {error}"))?;
    }

    for (name, text) in &files {
        std::fs::write(folder.join(name), text)
            .map_err(|error| format!("Failed to write {name}: {error}"))?;
    }

    println!("wrote {}", repo::relative(&folder));

    Ok(())
}
