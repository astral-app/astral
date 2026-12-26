use std::collections::BTreeMap;

use astral_lsp::complete::{Around, help, suggestions};
use astral_lsp::infer::{certain_problems, infer};

const USERS: &str = "export record User {
  name: string,
  friends: User[],
}
export type Status = 'online' | 'idle'
export type Team = User[]

export function shorten(text: string, length: integer?): string
  return text:sub(1, length ?? 3)
end

export function find(name: string)
  return User { name = name, friends = {} }
end

export limit = 5
";

const UTIL: &str = "local users = require('lib.users')
local util = { version = '1.0' }

function util.pair()
  return { count = 2, owner = users.find('mia') }
end

function util.show(user: users.User, status: users.Status?)
  return $'{user.name} is {status}'
end

return util
";

const FIRST: &str = "local second = require('second')
local first = {}
function first.number() return 1 end
function first.other() return second.text() end
return first";

const SECOND: &str = "local first = require('first')
local second = {}
function second.text() return 'a' end
function second.other() return first.number() end
return second";

fn read(name: &str) -> Option<String> {
    let source = match name {
        "lib.users" => USERS,
        "util" => UTIL,
        "first" => FIRST,
        "second" => SECOND,
        "itself" => "local own = require('itself')\nreturn { value = 1, own = own.value }",
        _ => return None,
    };

    Some(source.to_owned())
}

fn seen(source: &str, name: &str) -> Option<String> {
    infer(source, &read)
        .seen
        .into_iter()
        .rev()
        .find(|seen| seen.name == name)
        .and_then(|seen| seen.value.label())
}

fn messages(source: &str) -> Vec<String> {
    certain_problems(source, &read)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

fn offered(source: &str) -> Vec<String> {
    let around = Around {
        entries: &BTreeMap::new(),
        settings: &Vec::new,
        texts: &Vec::new,
        modules: &Vec::new,
        module: &read,
    };

    suggestions(source, source.len(), &around)
        .into_iter()
        .map(|found| found.label)
        .collect()
}

#[test]
fn values_of_another_file_have_types() {
    let source = "local util = require('util')
local people = require('lib.users')
local count = util.pair().count
local owner = util.pair().owner
local name = util.pair().owner.name
local short = people.shorten('abc', 2)
local friend = people.find('mia').friends[1]
local limit = people.limit
local version = util.version
local lib = require('lib.users').shorten('a')
";

    for (name, label) in [
        ("count", "integer"),
        ("owner", "lib.users.User"),
        ("name", "string"),
        ("short", "string"),
        ("friend", "lib.users.User?"),
        ("limit", "integer"),
        ("version", "string"),
        ("lib", "string"),
    ] {
        assert_eq!(seen(source, name).as_deref(), Some(label), "{name}");
    }
}

#[test]
fn a_type_of_another_file_works_in_a_type() {
    let source = "local people = require('lib.users')
local function f(user: people.User, all: people.Team?)
  local name = user.name
  local first = all?[1]
  local read, problem = people.User(name)
  local built = people.User { name = 'a', friends = {} }
end
";

    for (name, label) in [
        ("name", "string"),
        ("first", "lib.users.User?"),
        ("read", "lib.users.User?"),
        ("problem", "string?"),
        ("built", "lib.users.User?"),
    ] {
        assert_eq!(seen(source, name).as_deref(), Some(label), "{name}");
    }
}

#[test]
fn a_wrong_call_into_another_file_is_a_mistake() {
    let source = "local people = require('lib.users')
local util = require('util')
people.shorten(5)
people.shorten('a', 'b')
util.show('mia')
";

    assert_eq!(
        messages(source),
        [
            "lib.users.shorten: argument 1 'text' expects string, got integer",
            "lib.users.shorten: argument 2 'length' expects integer?, got string",
            "util.show: argument 1 'user' expects lib.users.User, got string",
        ]
    );

    let right = "local people = require('lib.users')
local util = require('util')
local function f(any, maybe: string?)
  people.shorten(any, 1.5)
  people.shorten(maybe)
  people.shorten('a')
  people.shorten('a', nil)
  util.show(people.find('mia'), 'idle')
  util.show({ name = 'a', friends = {} })
end
";
    assert_eq!(messages(right), Vec::<String>::new());
}

#[test]
fn files_that_load_each_other_end() {
    let source = "local first = require('first')
local second = require('second')
local a = first.other()
local b = second.other()
local c = require('itself').value
local d = require('nothing')
";

    assert_eq!(seen(source, "b").as_deref(), Some("integer"));
    assert_eq!(seen(source, "a").as_deref(), Some("string"));
    assert_eq!(seen(source, "c").as_deref(), Some("integer"));
    assert_eq!(seen(source, "d"), None);
}

#[test]
fn a_changed_file_is_read_again() {
    let source = "local a = require('a')\nlocal b = a.value()\n";

    let label = |inner: &str| {
        let read = |name: &str| match name {
            "a" => Some("local b = require('b')\nreturn { value = b.value }".to_owned()),
            "b" => Some(format!(
                "return {{ value = function() return {inner} end }}"
            )),
            _ => None,
        };

        infer(source, &read)
            .seen
            .into_iter()
            .rfind(|seen| seen.name == "b")
            .and_then(|seen| seen.value.label())
    };

    assert_eq!(label("1").as_deref(), Some("integer"));
    assert_eq!(label("'a'").as_deref(), Some("string"));
    assert_eq!(label("1").as_deref(), Some("integer"));
}

#[test]
fn completion_knows_the_other_file() {
    let loads = "local people = require('lib.users')\n";
    assert_eq!(
        offered(&format!("{loads}local a = people.")),
        ["Status", "Team", "User", "find", "limit", "shorten"]
    );
    assert_eq!(
        offered(&format!("{loads}local function f(user: people.")),
        ["Status", "Team", "User"]
    );
    assert_eq!(
        offered(&format!("{loads}local a = people.find('a').")),
        ["friends", "name"]
    );

    let source = format!("{loads}people.shorten(");
    let shown = help(&source, source.len(), &BTreeMap::new(), &read).expect("help");
    assert_eq!(shown.name, "lib.users.shorten");
    assert_eq!(shown.parameters, ["text: string", "length: integer?"]);
    assert_eq!(shown.returns, "string");
}

#[test]
fn a_field_that_another_file_lacks_is_a_mistake() {
    let load = "local util = require('util')\n";
    let told = |rest: &str| messages(&format!("{load}{rest}"));

    assert_eq!(
        told("astral.log(util.shown())"),
        ["util has no 'shown'; did you mean 'show'?"]
    );
    assert_eq!(told("astral.log(util.show, util.version)"), [""; 0]);
    assert_eq!(told("util.extra = 1\nastral.log(util.extra)"), [""; 0]);
    assert_eq!(told("local other = {}\nastral.log(other.shown)"), [""; 0]);
}
