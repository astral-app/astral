use astral_lsp::complete::{Around, Help, help, suggestions};
use astral_lsp::infer::alone;
use astral_lsp::{api_entries, sdk_source};

const CURSOR: char = '|';

fn at_cursor(source: &str) -> (String, usize) {
    let offset = source.find(CURSOR).expect("a cursor");

    (source.replacen(CURSOR, "", 1), offset)
}

fn labels(source: &str) -> Vec<String> {
    let (text, offset) = at_cursor(source);
    let entries = api_entries(sdk_source());

    let around = Around {
        entries: &entries,
        settings: &Vec::new,
        texts: &Vec::new,
        modules: &Vec::new,
        module: &|_| None,
    };

    suggestions(&text, offset, &around)
        .into_iter()
        .map(|item| item.label)
        .collect()
}

fn has(source: &str, wanted: &[&str]) {
    let found = labels(source);

    for name in wanted {
        assert!(
            found.iter().any(|label| label == name),
            "{name} is missing in {source}\n{found:?}"
        );
    }
}

fn lacks(source: &str, unwanted: &[&str]) {
    let found = labels(source);

    for name in unwanted {
        assert!(
            !found.iter().any(|label| label == name),
            "{name} should not be in {source}"
        );
    }
}

fn helped(source: &str) -> Option<Help> {
    let (text, offset) = at_cursor(source);

    help(&text, offset, &api_entries(sdk_source()), &alone)
}

#[test]
fn a_word_offers_what_is_in_scope() {
    let source = "local first = 1\nlocal fn run(amount)\n\tlocal inside = 2\n\tfor index = 1, 2 do\n\t\t|\n\tend\nend\nlocal later = 3\n";
    has(
        source,
        &[
            "first", "run", "amount", "inside", "index", "astral", "string", "return",
        ],
    );
    lacks(source, &["later"]);
    lacks(
        "local fn run(amount) local inside = 1 end\n|",
        &["amount", "inside"],
    );
    has(
        "local fn run(amount)\n\tlocal inside = 1\n\t|\nend\n",
        &["amount", "inside"],
    );
    lacks("if a then local inside = 1 else | end", &["inside"]);
    has("local long_name = 1\nif lon|", &["long_name"]);
    has("match x do\ncase { author } then\n\tau|\nend", &["author"]);
    assert!(labels("local fi|").is_empty());
    assert!(labels("local x = 12|").is_empty());
    assert!(labels("-- a word|\nprint(1)").is_empty());
    assert!(labels("print(\"a word|\")").is_empty());
}

#[test]
fn a_dot_offers_the_fields_of_what_stands_before_it() {
    let user = "local user = astral.discord.user('1')\n";
    has(&format!("{user}user.|"), &["global_name", "username"]);
    has(
        &format!("{user}if user then\n\tprint(user.gl|\nend"),
        &["global_name"],
    );
    has("astral.|", &["ui", "discord"]);
    has("astral.discord.us|\nlocal x = 1", &["user"]);
    has("local discord = astral.discord\ndiscord.|", &["user"]);
    has(
        "local box = { width = 1, label = 'a' }\nbox.|",
        &["width", "label"],
    );
    has(
        "local M = {}\nfn M.pick() end\nM.count = 1\nM.|",
        &["pick", "count"],
    );
    has(
        "astral.events.on(astral.Event.MessageCreate, fn(event)\n\tevent.|\nend)",
        &["message_id", "mentioned"],
    );
}

#[test]
fn a_colon_offers_methods() {
    has("local name = 'a'\nname:|", &["upper", "split"]);
    has("local name = 'a'\nprint(name:up|)", &["upper"]);
    has("local list = { 1, 2 }\nlist:|", &["insert", "map"]);
    lacks("local list = { 1, 2 }\nlist:|", &["upper"]);
}

#[test]
fn a_test_tells_the_record() {
    let records = "record Reply { id: string }\nlocal x = f()\n";
    has(
        &format!("{records}if x is Reply then\n\tprint(x.|)\nend"),
        &["id"],
    );
    has(&format!("{records}if x is Reply then\n\tx.|\nend"), &["id"]);
    has(
        &format!("{records}match x do\ncase is Reply then\n\tprint(x.|)\nend"),
        &["id"],
    );
    has(
        &format!("{records}match x do\ncase {{ a is Reply }} then\n\tprint(a.|)\nend"),
        &["id"],
    );
}

#[test]
fn records_offer_their_fields() {
    let records = "record Author { name: string }\nrecord Reply { id: string, author: Author }\n";
    has(&format!("{records}local r = Reply {{ |"), &["id", "author"]);
    has(
        &format!("{records}local fn f(reply: Reply)\n\tprint(reply.|)\nend"),
        &["id", "author"],
    );
    has(
        &format!("{records}local fn f(reply: Reply)\n\tprint(reply.author.|)\nend"),
        &["name"],
    );
    has(
        &format!("{records}local x = f()\nif x is Reply then print(x.|) end"),
        &["author"],
    );
    has(&format!("{records}if x is |"), &["Reply", "string"]);
    has(
        &format!("{records}local r = Reply {{ id = '1', author = a }}\nr.|"),
        &["author"],
    );
}

#[test]
fn a_call_shows_its_parameters() {
    let found = helped("astral.i18n.t('A', |").unwrap();
    assert_eq!(found.name, "astral.i18n.t");
    assert_eq!(found.active, 1);
    assert!(found.parameters[0].starts_with("key"), "{found:?}");

    let found =
        helped("local fn add(left: number, right)\nend\nadd({ 1, 2 }, |\nlocal x = 1").unwrap();
    assert_eq!(found.name, "add");
    assert_eq!(found.parameters, ["left: number", "right"]);
    assert_eq!(found.active, 1);

    assert_eq!(helped("print(1) |"), None);
    assert_eq!(helped("astral.async(fn() |"), None);
    assert_eq!(helped("local t = { |"), None);
}

fn suggested(source: &str, wanted: &str) -> astral_lsp::complete::Suggestion {
    let (text, offset) = at_cursor(source);
    let entries = api_entries(sdk_source());

    let around = Around {
        entries: &entries,
        settings: &Vec::new,
        texts: &Vec::new,
        modules: &Vec::new,
        module: &|_| None,
    };

    suggestions(&text, offset, &around)
        .into_iter()
        .find(|item| item.label == wanted)
        .unwrap_or_else(|| panic!("{wanted} is missing in {source}"))
}

#[test]
fn built_in_functions_come_with_their_signature_and_help() {
    for source in ["string.|", "local name = 'a'\nname:|"] {
        let strip = suggested(source, "strip");
        assert_eq!(strip.detail, "(text: string, characters?: string): string");
        assert!(strip.doc.starts_with("Removes spaces"), "{}", strip.doc);
    }

    assert_eq!(suggested("math.|", "pi").detail, ": number");
    assert_eq!(
        suggested("coroutine.|", "resume").detail,
        "(routine: thread, ...: any): boolean, any..."
    );
    assert!(
        suggested("tonum|", "tonumber")
            .doc
            .starts_with("Reads a number")
    );
    lacks("string.|", &["trim"]);
}

#[test]
fn built_in_functions_show_what_the_next_argument_is() {
    let called = helped("string.replace('a', |").expect("help");
    assert_eq!(called.active, 1);
    assert_eq!(
        called.parameters,
        [
            "text: string",
            "original: string",
            "replacement: string",
            "limit: integer?"
        ]
    );
    assert_eq!(called.returns, "string");

    let method = helped("local name = 'a'\nname:replace(|").expect("help");
    assert_eq!(method.active, 0);
    assert_eq!(method.parameters[0], "original: string");
    assert!(method.doc.starts_with("Replaces `original`"));
}

#[test]
fn a_dot_where_a_value_starts_offers_choices() {
    has("local row = { type = .|", &["Text", "Image", "View"]);
    has("f(on ? .Ce|)", &["Center"]);
    lacks("f(.|)", &["Reply", "Bold", "BAN_MEMBERS"]);
    lacks("local row = {}\nrow.|", &["Text", "Center"]);
}

#[test]
fn a_type_asked_for_in_plain_words_is_known_in_the_branch() {
    has(
        "local fn f(data)\n\tif data is string then\n\t\tdata:|",
        &["upper", "gmatch"],
    );
    has(
        "local fn f(data)\n\tif not (data is string) then return end\n\tdata:|",
        &["upper"],
    );
}
