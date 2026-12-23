use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Expr, Ident, Lit, Local, Pat, ReturnType, Signature, Stmt, Token, Type, UnOp};

use astral_tools_build::{problems, repo};

const INDEX: &str = "crates/tools-checks/objc-selectors.toml";
const SOURCES: &str = "apps/ios/*.rs";
const BINDINGS_VERSION: &str = "0.3.2";
const UNKNOWN: &str = "?";
const FALLBACK_INTEGER: &str = "i";
const FALLBACK_FLOAT: &str = "d";
const VOID: &str = "v";
const FLAG: &str = "B";
const ERROR_OUT: &str = "error:_";

const FRAMEWORKS: [&str; 28] = [
    "accessibility",
    "authentication-services",
    "av-foundation",
    "av-kit",
    "av-routing",
    "avf-audio",
    "background-tasks",
    "core-foundation",
    "core-graphics",
    "core-haptics",
    "core-image",
    "core-location",
    "core-media",
    "core-motion",
    "core-text",
    "foundation",
    "intents",
    "metric-kit",
    "natural-language",
    "photos",
    "photos-ui",
    "quartz-core",
    "quick-look",
    "safari-services",
    "speech",
    "ui-kit",
    "uniform-type-identifiers",
    "user-notifications",
];

const MORE_FRAMEWORKS: [&str; 2] = ["vision", "web-kit"];

const STRUCTS: [&str; 10] = [
    "CATransform3D",
    "CGAffineTransform",
    "CGPoint",
    "CGRect",
    "CGSize",
    "CGVector",
    "NSDirectionalEdgeInsets",
    "NSRange",
    "UIEdgeInsets",
    "UIOffset",
];

static METHOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?s)#\[unsafe\(method\(([^)]+)\)\)\].*?\bfn\s+\w+(?:<[^>]*>)?\s*\((.*?)\)\s*(?:->\s*([^;{]+?))?\s*(?:where[^;]*)?;")
        .expect("method pattern")
});

static ALIAS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"pub (?:type (\w+) = ([^;]+);|struct (\w+)\(pub ([\w:]+)\);)")
        .expect("alias pattern")
});

type Aliases = BTreeMap<String, String>;

/// The selectors the app sends, with what each returns and takes.
#[derive(Default, Deserialize, Serialize)]
pub struct Index {
    /// Selectors no public header has, such as Discord's own.
    pub private: BTreeSet<String>,
    pub public: BTreeMap<String, BTreeSet<String>>,
}

/// One `msg_send!` as the source spells it.
#[derive(Debug, PartialEq, Eq)]
pub struct Call {
    pub line: usize,
    pub selector: String,
    pub returns: String,
    pub arguments: Vec<String>,
}

fn is_pointer(code: &str) -> bool {
    matches!(code, "@" | "#" | "^" | ":")
}

fn agree(written: &str, declared: &str) -> bool {
    written == UNKNOWN
        || declared == UNKNOWN
        || written == declared
        || is_pointer(written) && is_pointer(declared)
}

fn inside<'text>(text: &'text str, wrapper: &str) -> Option<&'text str> {
    text.strip_prefix(wrapper)?
        .strip_prefix('<')?
        .strip_suffix('>')
}

fn first_argument(text: &str) -> &str {
    split(text).first().copied().unwrap_or(text)
}

fn split(text: &str) -> Vec<&str> {
    let mut depth = 0i32;
    let mut start = 0;
    let mut parts = Vec::new();
    let mut previous = ' ';

    for (index, letter) in text.char_indices() {
        match letter {
            '<' | '(' | '[' => depth += 1,
            '>' if previous != '-' => depth -= 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(text[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }

        previous = letter;
    }

    parts.push(text[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// The one-letter kind of a Rust type as Objective-C passes it.
pub fn code(written: &str, aliases: &Aliases) -> String {
    let text = written.trim();

    if text.starts_with('&') || text.starts_with('*') {
        return "@".to_owned();
    }

    if let Some(result) = inside(text, "Result") {
        let value = first_argument(result);

        return if value == "()" {
            FLAG.to_owned()
        } else {
            code(value, aliases)
        };
    }

    let name = text
        .split('<')
        .next()
        .unwrap_or(text)
        .rsplit("::")
        .next()
        .unwrap_or(text)
        .trim();

    if name == "Option" {
        return "@".to_owned();
    }

    let known = match name {
        "()" => VOID,
        "Retained" | "CFRetained" | "Allocated" | "NonNull" | "Self" | "Id" => "@",
        "Sel" => ":",
        "bool" | "Bool" => FLAG,
        "f32" | "c_float" => "f",
        "f64" | "c_double" | "CGFloat" => "d",
        "isize" | "i64" | "NSInteger" | "c_long" | "c_longlong" => "q",
        "usize" | "u64" | "NSUInteger" | "c_ulong" | "c_ulonglong" => "Q",
        "i32" | "c_int" => "i",
        "u32" | "c_uint" => "I",
        "i16" | "c_short" => "s",
        "u16" | "c_ushort" | "unichar" => "S",
        "i8" | "c_char" | "c_schar" => "c",
        "u8" | "c_uchar" => "C",
        _ => "",
    };

    if !known.is_empty() {
        return known.to_owned();
    }

    if STRUCTS.contains(&name) {
        return name.to_owned();
    }

    aliases
        .get(name)
        .filter(|target| target.as_str() != text)
        .map_or_else(|| UNKNOWN.to_owned(), |target| code(target, aliases))
}

fn learn_aliases(source: &str, aliases: &mut Aliases) {
    for found in ALIAS.captures_iter(source) {
        let pair = found
            .get(1)
            .zip(found.get(2))
            .or_else(|| found.get(3).zip(found.get(4)));

        if let Some((name, target)) = pair {
            aliases.insert(name.as_str().to_owned(), target.as_str().trim().to_owned());
        }
    }
}

fn is_receiver(parameter: &str) -> bool {
    parameter.ends_with("self")
        || parameter.starts_with("this:")
        || parameter.ends_with("MainThreadMarker")
}

/// Reads every method an objc2 framework crate declares.
pub fn learn_methods(
    source: &str,
    aliases: &Aliases,
    methods: &mut BTreeMap<String, BTreeSet<String>>,
) {
    let source: String = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(|line| [line, "\n"])
        .collect();

    for found in METHOD.captures_iter(&source) {
        let takes_error = found[1].ends_with(ERROR_OUT);
        let selector = found[1].trim_end_matches('_').to_owned();
        let returns = found
            .get(3)
            .map_or_else(|| VOID.to_owned(), |text| code(text.as_str(), aliases));
        let mut codes = vec![returns];

        codes.extend(
            split(&found[2])
                .into_iter()
                .filter(|parameter| !is_receiver(parameter))
                .filter_map(|parameter| parameter.split_once(':'))
                .map(|(_, kind)| code(kind, aliases)),
        );

        if takes_error {
            codes.push("^".to_owned());
        }

        if codes.len() == selector.matches(':').count() + 1 {
            methods.entry(selector).or_default().insert(codes.join(" "));
        }
    }
}

struct Sent {
    selector: String,
    arguments: Vec<Expr>,
}

impl Parse for Sent {
    fn parse(input: ParseStream<'_>) -> syn::Result<Sent> {
        if input.peek(Token![super]) {
            input.parse::<Token![super]>()?;
            input.parse::<proc_macro2::Group>()?;
        } else {
            input.parse::<Expr>()?;
        }

        input.parse::<Token![,]>()?;
        let mut selector = String::new();
        let mut arguments = Vec::new();

        while !input.is_empty() {
            if !input.peek(Token![:]) {
                selector.push_str(&input.call(Ident::parse_any)?.to_string());
            }

            if !input.peek(Token![:]) {
                input.parse::<Option<Token![,]>>()?;
                break;
            }

            input.parse::<Token![:]>()?;
            selector.push(':');
            arguments.push(input.parse()?);
            input.parse::<Option<Token![,]>>()?;
        }

        Ok(Sent {
            selector,
            arguments,
        })
    }
}

fn argument_code(argument: &Expr) -> String {
    match argument {
        Expr::Reference(_) => "@".to_owned(),
        Expr::Infer(_) => "^".to_owned(),
        Expr::Paren(inner) => argument_code(&inner.expr),
        Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => argument_code(&unary.expr),
        Expr::Cast(cast) => type_code(&cast.ty),
        Expr::Lit(literal) => match &literal.lit {
            Lit::Bool(_) => FLAG.to_owned(),
            Lit::Int(number) if number.suffix().is_empty() => FALLBACK_INTEGER.to_owned(),
            Lit::Int(number) => code(number.suffix(), &Aliases::new()),
            Lit::Float(number) if number.suffix().is_empty() => FALLBACK_FLOAT.to_owned(),
            Lit::Float(number) => code(number.suffix(), &Aliases::new()),
            _ => UNKNOWN.to_owned(),
        },
        _ => UNKNOWN.to_owned(),
    }
}

fn type_code(kind: &Type) -> String {
    kind.span()
        .source_text()
        .map_or_else(|| UNKNOWN.to_owned(), |text| code(&text, &Aliases::new()))
}

fn position(node: &impl Spanned) -> (usize, usize) {
    let start = node.span().start();
    (start.line, start.column)
}

#[derive(Default)]
struct Calls {
    expected: BTreeMap<(usize, usize), String>,
    found: Vec<Call>,
}

impl Calls {
    /// Follows a value through `unsafe` blocks and brackets to the call that makes it.
    fn expect(&mut self, value: &Expr, kind: &str) {
        match value {
            Expr::Unsafe(inner) => self.expect_tail(&inner.block, kind),
            Expr::Block(inner) => self.expect_tail(&inner.block, kind),
            Expr::Paren(inner) => self.expect(&inner.expr, kind),
            Expr::Macro(call) => {
                self.expected.insert(position(&call.mac), kind.to_owned());
            }
            _ => {}
        }
    }

    fn expect_tail(&mut self, block: &Block, kind: &str) {
        match block.stmts.last() {
            Some(Stmt::Expr(value, None)) => self.expect(value, kind),
            Some(Stmt::Macro(call)) if call.semi_token.is_none() => {
                self.expected.insert(position(&call.mac), kind.to_owned());
            }
            _ => {}
        }
    }

    fn function(&mut self, signature: &Signature, body: &Block) {
        let kind = match &signature.output {
            ReturnType::Default => VOID.to_owned(),
            ReturnType::Type(_, kind) => type_code(kind),
        };
        self.expect_tail(body, &kind);
    }
}

impl<'ast> Visit<'ast> for Calls {
    fn visit_item_fn(&mut self, function: &'ast syn::ItemFn) {
        self.function(&function.sig, &function.block);
        visit::visit_item_fn(self, function);
    }

    fn visit_impl_item_fn(&mut self, function: &'ast syn::ImplItemFn) {
        self.function(&function.sig, &function.block);
        visit::visit_impl_item_fn(self, function);
    }

    fn visit_local(&mut self, local: &'ast Local) {
        if let (Pat::Type(typed), Some(init)) = (&local.pat, &local.init) {
            self.expect(&init.expr, &type_code(&typed.ty));
        }

        visit::visit_local(self, local);
    }

    fn visit_macro(&mut self, call: &'ast syn::Macro) {
        if call
            .path
            .segments
            .last()
            .is_some_and(|name| name.ident == "msg_send")
            && let Ok(sent) = call.parse_body::<Sent>()
        {
            let place = position(call);

            self.found.push(Call {
                line: place.0,
                selector: sent.selector,
                returns: self
                    .expected
                    .remove(&place)
                    .unwrap_or_else(|| UNKNOWN.to_owned()),
                arguments: sent.arguments.iter().map(argument_code).collect(),
            });
        }

        visit::visit_macro(self, call);
    }
}

/// Every Objective-C message a Rust file sends.
pub fn calls(source: &str) -> Vec<Call> {
    let Ok(file) = syn::parse_file(source) else {
        return Vec::new();
    };
    let mut calls = Calls::default();
    calls.visit_file(&file);
    calls.found
}

fn matches(call: &Call, declared: &str) -> bool {
    let mut codes = declared.split(' ');

    codes.next().is_some_and(|kind| agree(&call.returns, kind))
        && call
            .arguments
            .iter()
            .zip(codes)
            .all(|(written, declared)| agree(written, declared))
}

fn spelled(call: &Call) -> String {
    std::iter::once(&call.returns)
        .chain(&call.arguments)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines whose call does not fit what Apple declares, and why.
pub fn findings(source: &str, index: &Index) -> Vec<(usize, String)> {
    calls(source)
        .into_iter()
        .filter_map(|call| {
            let Some(declared) = index.public.get(&call.selector) else {
                return (!index.private.contains(&call.selector)).then(|| {
                    let selector = &call.selector;
                    (
                        call.line,
                        format!("{selector} is not a known selector; run astral objc-index, which adds it from Apple's API or lists it as private"),
                    )
                });
            };

            (!declared.iter().any(|kinds| matches(&call, kinds))).then(|| {
                let declared: Vec<&str> = declared.iter().map(String::as_str).collect();
                (
                    call.line,
                    format!(
                        "{} is sent as `{}`, but Apple declares `{}` (result, then arguments)",
                        call.selector,
                        spelled(&call),
                        declared.join("` or `")
                    ),
                )
            })
        })
        .collect()
}

fn stored() -> Result<Index, String> {
    toml::from_str(&repo::read(&repo::path(&[INDEX]))?).map_err(|error| format!("{INDEX}: {error}"))
}

pub fn check(files: &[String]) -> Result<(), String> {
    let index = stored()?;

    problems::check_files("objective-c calls", files.iter(), |source| {
        findings(source, &index)
    })
}

pub fn check_all() -> Result<(), String> {
    check(&repo::tracked_files(&[SOURCES])?)
}

fn bindings(framework: &str) -> Result<Vec<String>, String> {
    let name = format!("objc2-{framework}");
    let url = format!("https://static.crates.io/crates/{name}/{name}-{BINDINGS_VERSION}.crate");
    let packed = ureq::get(&url)
        .call()
        .map_err(|error| format!("{url}: {error}"))?
        .into_body()
        .into_reader();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(packed));
    let mut sources = Vec::new();

    for entry in archive.entries().map_err(|error| error.to_string())? {
        let mut entry = entry.map_err(|error| error.to_string())?;
        let is_source = entry
            .path()
            .is_ok_and(|path| path.extension().is_some_and(|kind| kind == "rs"));

        if is_source {
            let mut text = String::new();
            entry
                .read_to_string(&mut text)
                .map_err(|error| format!("{name}: {error}"))?;
            sources.push(text);
        }
    }

    Ok(sources)
}

/// Rebuilds the list of selectors the app sends from objc2's bindings.
pub fn run(_arguments: &[String]) -> Result<(), String> {
    let mut sources = Vec::new();

    for framework in FRAMEWORKS.iter().chain(&MORE_FRAMEWORKS) {
        sources.extend(bindings(framework)?);
    }

    let mut aliases = Aliases::new();
    let mut methods = BTreeMap::new();

    for source in &sources {
        learn_aliases(source, &mut aliases);
    }

    for source in &sources {
        learn_methods(source, &aliases, &mut methods);
    }

    let mut index = Index::default();

    for file in repo::tracked_files(&[SOURCES])? {
        for call in calls(&repo::read(&repo::path(&[&file]))?) {
            if let Some(declared) = methods.get(&call.selector) {
                index.public.insert(call.selector, declared.clone());
            } else {
                index.private.insert(call.selector);
            }
        }
    }

    let text = toml::to_string_pretty(&index).map_err(|error| error.to_string())?;
    std::fs::write(repo::path(&[INDEX]), text).map_err(|error| format!("{INDEX}: {error}"))?;
    println!(
        "{INDEX}: {} selectors from Apple's API, {} private",
        index.public.len(),
        index.private.len()
    );
    Ok(())
}
