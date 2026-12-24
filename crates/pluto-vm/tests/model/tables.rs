use std::collections::BTreeMap;

use astral_pluto_vm::{Kind, Value, Vm};

use super::Choices;

const SCRIPT: &[u8] = br#"
return {
	get = function(t, k) return t[k] end,
	set = function(t, k, v) t[k] = v end,
	length = function(t) return #t end,
	append = function(t, v) t[#t + 1] = v end,
	get_name = function(t) return t.name end,
	set_name = function(t, v) t.name = v end,
	pairs = function(t)
		local keys, values, n = {}, {}, 0
		for k, v in pairs(t) do
			n += 1
			rawset(keys, n, k)
			rawset(values, n, v)
		end
		return n, keys, values
	end,
	clear_while_walking = function(t, k)
		for key in pairs(t) do
			if key != k then t[key] = nil end
		end
	end,
	fill = function(t, from, count, v)
		for i = from, from + count - 1 do t[i] = v end
	end,
	list = function(a, b, c) return { a, b, c, name = b, [2] = c } end,
	insert = table.insert,
	remove = table.remove,
	move = table.move,
	unpack = table.unpack,
	clone = table.clone,
	sort = table.sort,
	concat = table.concat,
	next = next,
}
"#;

const NAME: &str = "name";

const NAMES: [&str; 6] = [
    NAME,
    "a",
    "b",
    "1",
    "",
    "a longer name than the short strings are",
];

const FAR: [i64; 8] = [
    i64::MAX,
    i64::MIN,
    1 << 53,
    -1,
    0,
    1 << 31,
    1000,
    (1 << 53) + 1,
];

const LARGEST: i64 = 40;
const MOST_STEPS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Int(i64),
    Half(i64),
    Name(&'static str),
    Flag(bool),
}

impl Key {
    fn value(self) -> Value {
        match self {
            Key::Int(int) => Value::Int(int),
            Key::Half(int) => Value::Float(int as f64 + 0.5),
            Key::Name(name) => Value::str(name),
            Key::Flag(flag) => Value::Bool(flag),
        }
    }

    fn of(value: &Value) -> Key {
        match value.kind() {
            Kind::Int(int) => Key::Int(int),
            Kind::Float(float) => Key::Half(float.floor() as i64),
            Kind::Bool(flag) => Key::Flag(flag),
            Kind::Str(text) => Key::Name(
                NAMES
                    .iter()
                    .find(|name| name.as_bytes() == &text[..])
                    .expect("a known name"),
            ),
            other => panic!("a {} is no key of this table", other.type_name()),
        }
    }
}

type Model = BTreeMap<Key, i64>;

struct Pair {
    vm: Vm,
    functions: Value,
    table: Value,
    model: Model,
    steps: Vec<String>,
}

fn stored(value: Option<i64>) -> Value {
    value.map_or(Value::Nil, Value::Int)
}

fn number(value: Option<&Value>) -> Option<i64> {
    value.and_then(|value| match value.kind() {
        Kind::Int(int) => Some(int),
        _ => None,
    })
}

impl Pair {
    fn new() -> Self {
        let mut vm = Vm::new();
        let functions = vm
            .run(SCRIPT, "=tables")
            .ok()
            .expect("the script runs")
            .swap_remove(0);
        let table = Value::Table(vm.fresh_table(0, 0));

        Self {
            vm,
            functions,
            table,
            model: Model::new(),
            steps: Vec::new(),
        }
    }

    fn call(&mut self, name: &str, arguments: &[Value]) -> Option<Vec<Value>> {
        let function = self
            .functions
            .table()
            .expect("the functions")
            .borrow()
            .get_str(name);
        let mut given = vec![self.table.clone()];
        given.extend_from_slice(arguments);
        self.vm.call(function, given).ok()
    }

    fn done(&mut self, name: &str, arguments: &[Value]) -> Vec<Value> {
        let result = self.call(name, arguments);
        result.unwrap_or_else(|| panic!("{name} failed after {:#?}", self.steps))
    }

    fn put(&mut self, key: Key, value: Option<i64>) {
        match value {
            Some(value) => self.model.insert(key, value),
            None => self.model.remove(&key),
        };
    }

    fn at(&self, index: i64) -> Option<i64> {
        self.model.get(&Key::Int(index)).copied()
    }

    /// The length the VM gives, which can be any border of a list with gaps.
    fn length(&mut self) -> i64 {
        let length = number(self.done("length", &[]).first()).expect("a length");
        let is_border = length >= 0
            && (length == 0 || self.at(length).is_some())
            && (length == i64::MAX || self.at(length + 1).is_none());
        assert!(
            is_border,
            "{length} is no border of {:?} after {:#?}",
            self.model, self.steps
        );
        length
    }

    fn compare(&mut self) {
        let mut walked = self.done("pairs", &[]);
        let values = walked.pop().expect("the values");
        let keys = walked.pop().expect("the keys");
        let count = number(walked.first()).expect("a count");
        let mut found = Model::new();

        for index in 1..=count {
            let key = Key::of(&keys.table().expect("keys").borrow().get_int(index));
            let value = number(Some(
                &values.table().expect("values").borrow().get_int(index),
            ));
            let again = found.insert(key, value.expect("a number"));
            assert_eq!(again, None, "{key:?} comes twice after {:#?}", self.steps);
        }

        assert_eq!(found, self.model, "after {:#?}", self.steps);
        let first = self.done("next", &[]);
        assert_eq!(
            first.first().is_none_or(Value::is_nil),
            self.model.is_empty(),
            "next after {:#?}",
            self.steps
        );
    }

    fn insert(&mut self, position: i64, value: i64) {
        let length = self.length();
        let given = [Value::Int(position), Value::Int(value)];
        let is_done = self.call("insert", &given).is_some();
        assert_eq!(
            is_done,
            (1..=length + 1).contains(&position),
            "insert after {:#?}",
            self.steps
        );

        if is_done {
            for index in (position..=length).rev() {
                self.put(Key::Int(index + 1), self.at(index));
            }

            self.put(Key::Int(position), Some(value));
        }
    }

    fn remove(&mut self, position: Option<i64>) {
        let length = self.length();
        let at = position.unwrap_or(length);
        let given: Vec<Value> = position.into_iter().map(Value::Int).collect();
        let removed = self.call("remove", &given);
        let is_allowed = at == length || (1..=length + 1).contains(&at);
        assert_eq!(
            removed.is_some(),
            is_allowed,
            "remove after {:#?}",
            self.steps
        );

        let Some(removed) = removed else {
            return;
        };

        assert_eq!(
            number(removed.first()),
            self.at(at),
            "remove after {:#?}",
            self.steps
        );

        for index in at..length {
            self.put(Key::Int(index), self.at(index + 1));
        }

        if at <= length {
            self.put(Key::Int(length.max(at)), None);
        } else {
            self.put(Key::Int(at), None);
        }
    }

    fn shift(&mut self, from: i64, to: i64, target: i64) {
        self.done(
            "move",
            &[Value::Int(from), Value::Int(to), Value::Int(target)],
        );
        let moved: Vec<_> = (from..=to).map(|index| self.at(index)).collect();

        for (offset, value) in moved.into_iter().enumerate() {
            self.put(Key::Int(target + offset as i64), value);
        }
    }

    fn sort(&mut self) {
        let length = self.length();
        let mut values: Vec<Option<i64>> = (1..=length).map(|index| self.at(index)).collect();
        let is_full = values.iter().all(Option::is_some);
        let is_sorted = self.call("sort", &[]).is_some();

        if !is_full {
            for index in 1..=length {
                let value = self.done("get", &[Value::Int(index)]);
                self.put(Key::Int(index), number(value.first()));
            }

            return;
        }

        assert!(is_sorted, "sort after {:#?}", self.steps);
        values.sort_unstable();

        for (index, value) in values.into_iter().enumerate() {
            self.put(Key::Int(index as i64 + 1), value);
        }
    }

    fn joined(&mut self) {
        let length = self.length();
        let values: Option<Vec<String>> = (1..=length)
            .map(|index| self.at(index).map(|value| value.to_string()))
            .collect();
        let joined = self.call("concat", &[Value::str(",")]).map(|result| {
            let Kind::Str(text) = result[0].kind() else {
                panic!("concat returns text");
            };

            String::from_utf8_lossy(&text).into_owned()
        });
        assert_eq!(
            joined,
            values.map(|values| values.join(",")),
            "concat after {:#?}",
            self.steps
        );
    }
}

fn key(choices: &mut Choices) -> Key {
    match choices.below(12) {
        0..=6 => Key::Int(choices.below(LARGEST as usize) as i64 + 1),
        7 => Key::Int(*choices.pick(&FAR)),
        8 => Key::Half(choices.below(4) as i64),
        9 => Key::Flag(choices.byte() % 2 == 0),
        _ => Key::Name(choices.pick(&NAMES)),
    }
}

fn small(choices: &mut Choices) -> i64 {
    choices.below(LARGEST as usize) as i64 - 2
}

/// Does the same random steps to a table of the VM and to a plain map.
pub fn check(data: &[u8]) {
    let mut choices = Choices::new(data);
    let mut pair = Pair::new();

    while !choices.is_done() && pair.steps.len() < MOST_STEPS {
        let step = choices.below(20);
        let value = i64::from(choices.byte());
        let key = key(&mut choices);
        let (from, to, target) = (
            small(&mut choices),
            small(&mut choices),
            small(&mut choices),
        );
        pair.steps
            .push(format!("{step}: {key:?} {value} {from} {to} {target}"));

        match step {
            0..=4 => {
                pair.done("set", &[key.value(), Value::Int(value)]);
                pair.put(key, Some(value));
            }
            5..=7 => {
                pair.done("set", &[key.value(), Value::Nil]);
                pair.put(key, None);
            }
            8 => {
                let length = pair.length();
                pair.done("append", &[Value::Int(value)]);
                pair.put(Key::Int(length + 1), Some(value));
            }
            9 => {
                let given = Some(value).filter(|value| value % 3 != 0);
                pair.done("set_name", &[stored(given)]);
                pair.put(Key::Name(NAME), given);
            }
            10 => {
                pair.done("clear_while_walking", &[key.value()]);
                pair.model.retain(|known, _| *known == key);
            }
            11 => {
                pair.done(
                    "fill",
                    &[Value::Int(from), Value::Int(to.max(0)), Value::Int(value)],
                );

                for index in from..from + to.max(0) {
                    pair.put(Key::Int(index), Some(value));
                }
            }
            12 => {
                let table = pair.done("list", &[Value::Int(from), Value::Int(value)]);
                let function = pair.call("clone", &[]);
                assert!(function.is_some(), "clone after {:#?}", pair.steps);

                if value % 4 == 0 {
                    pair.table = table[0].clone();
                    pair.model.clear();
                    let own = pair.done("get", &[Value::Int(1)]);
                    assert!(own[0].table().is_some(), "a list keeps its first value");
                    pair.done("set", &[Value::Int(1), Value::Int(from)]);
                    pair.put(Key::Int(1), Some(from));
                    pair.put(Key::Int(2), Some(from));
                    pair.put(Key::Int(3), Some(value));
                    pair.put(Key::Name(NAME), Some(from));
                } else {
                    pair.table = function.expect("a copy").swap_remove(0);
                }
            }
            13 => pair.insert(from, value),
            14 => pair.remove(None),
            15 => pair.remove(Some(from)),
            16 => pair.shift(from, to, target),
            17 => pair.sort(),
            18 => pair.joined(),
            _ => {
                let found = pair.done("unpack", &[Value::Int(from), Value::Int(to)]);
                let expected: Vec<_> = (from..=to).map(|index| pair.at(index)).collect();
                let found: Vec<_> = found.iter().map(|value| number(Some(value))).collect();
                assert_eq!(found, expected, "unpack after {:#?}", pair.steps);
            }
        }

        let read = pair.done("get", &[key.value()]);
        let expected = pair.model.get(&key).copied();
        assert_eq!(
            number(read.first()),
            expected,
            "{key:?} after {:#?}",
            pair.steps
        );
        let name = pair.done("get_name", &[]);
        assert_eq!(
            number(name.first()),
            pair.model.get(&Key::Name(NAME)).copied(),
            "name after {:#?}",
            pair.steps
        );
        pair.length();
        pair.compare();
    }
}
