use std::time::{Duration, Instant};

const DEEP: usize = 100_000;
const TOO_DEEP: &str = "too many nested levels";
const SMALLEST_THREAD: usize = 512 * 1024;
const LIMIT: &str = "(limit is ";
const LARGE_THREAD: usize = 16 << 20;
const MOST_TIME: Duration = Duration::from_secs(20);

struct Shape {
    before: &'static str,
    opening: &'static str,
    middle: &'static str,
    closing: &'static str,
}

const fn shape(
    before: &'static str,
    opening: &'static str,
    middle: &'static str,
    closing: &'static str,
) -> Shape {
    Shape {
        before,
        opening,
        middle,
        closing,
    }
}

const SHAPES: [Shape; 31] = [
    shape("return ", "(", "1", ")"),
    shape("return ", "{", "", "}"),
    shape("return ", "{ a = ", "1", "}"),
    shape("return ", "{ [", "1", "] = 1 }"),
    shape("return ", "f(", "1", ")"),
    shape("return ", "f{", "", "}"),
    shape("return ", "a[", "1", "]"),
    shape("return ", "- ", "a", ""),
    shape("return ", "not ", "a", ""),
    shape("return ", "+ ", "a", ""),
    shape("return ", "++(", "a", ")"),
    shape("return ", "a .. ", "a", ""),
    shape("return ", "a ^ ", "a", ""),
    shape("return ", "a ? ", "b", " : c"),
    shape("return ", "a ? b : ", "c", ""),
    shape("return ", "|a| -> ", "a", ""),
    shape("return ", "function(a = ", "1", ") end"),
    shape("return ", "function() return ", "1", " end"),
    shape("return ", "if a then b else ", "c", ""),
    shape("return ", "1 < (", "1", ") < 1"),
    shape("return ", "$\"{", "1", "}\""),
    shape("return ", "$tostring(", "1", ")"),
    shape("", "do ", "", " end"),
    shape("", "while a do ", "", " end"),
    shape("", "if a then ", "", " end"),
    shape("", "function f() ", "", " end"),
    shape("", "f(1) do ", "", " end"),
    shape("a", ", a", " = 1", ""),
    shape("local a: ", "function(", "int", ")"),
    shape("local a: ", "{ b: ", "int", " }"),
    shape("match a do case ", "{ b = ", "1", " }"),
];

impl Shape {
    fn nested(&self, levels: usize) -> String {
        [
            self.before,
            &self.opening.repeat(levels),
            self.middle,
            &self.closing.repeat(levels),
        ]
        .concat()
    }
}

fn on_thread<T: Send + 'static>(size: usize, work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(size)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the stack is large enough")
}

fn failure(size: usize, source: String) -> String {
    on_thread(size, move || {
        match astral_pluto::compile_optimized(source.as_bytes(), "=main.lua") {
            Ok(_) => "compiled".to_owned(),
            Err(error) => error.to_string(),
        }
    })
}

#[test]
fn code_nested_without_end_is_an_error_with_its_line() {
    for shape in &SHAPES {
        for (size, expected) in [(SMALLEST_THREAD, TOO_DEEP), (LARGE_THREAD, LIMIT)] {
            let source = shape.nested(DEEP);
            let started = Instant::now();
            let message = failure(size, source);
            let shown: String = message.chars().take(200).collect();

            assert!(
                message.starts_with("main.lua:1: ") && message.contains(expected),
                "{}: {shown}",
                shape.opening
            );
            assert!(started.elapsed() < MOST_TIME, "{}", shape.opening);
        }
    }
}

#[test]
fn code_nested_as_far_as_lua_allows_compiles() {
    for (before, opening, middle, closing) in [
        ("return ", "(", "1", ")"),
        ("return ", "{", "", "}"),
        ("return ", "f(", "1", ")"),
        ("", "do ", "", " end"),
        ("", "if a then else ", "", " end"),
        ("", "function f() ", "", " end"),
    ] {
        let source = shape(before, opening, middle, closing).nested(100);
        assert_eq!(failure(LARGE_THREAD, source), "compiled", "{opening}");
    }
}

#[test]
fn deep_code_that_is_read_twice_ends() {
    for (opening, middle, closing) in [("1 < (", "1", ") < 1 < 2"), ("++(", "a.b", ")")] {
        let started = Instant::now();
        failure(
            LARGE_THREAD,
            shape("return ", opening, middle, closing).nested(90),
        );
        assert!(started.elapsed() < MOST_TIME, "{opening}");
    }
}

#[test]
fn types_that_hold_each_other_over_many_lines_compile() {
    let started = Instant::now();
    let chain = "local t = {}\n".to_owned() + &"t = { a = t }\n".repeat(20_000);
    let tree = "local t = {}\n".to_owned() + &"t = { a = t, b = t, c = t }\n".repeat(200);
    let globals = "t = {}\n".to_owned() + &"t = { a = t, b = t }\n".repeat(200);

    for source in [chain, tree, globals] {
        assert_eq!(failure(LARGE_THREAD, source), "compiled");
    }

    assert!(started.elapsed() < MOST_TIME);
}
