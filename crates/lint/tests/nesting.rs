use std::time::{Duration, Instant};

use astral_lint::syntax::{concrete, parser, printer};
use astral_lint::{format, mask};

const DEEP: usize = 100_000;

/// The smallest stack of a thread in the app, and room for what an unoptimized build adds.
const SMALLEST_THREAD: usize = if cfg!(debug_assertions) {
    4096 * 1024
} else {
    512 * 1024
};

const MOST_TIME: Duration = Duration::from_secs(20);

const SHAPES: [[&str; 4]; 34] = [
    ["return ", "(", "1", ")"],
    ["return ", "{", "", "}"],
    ["return ", "{ a = ", "1", "}"],
    ["return ", "{ [", "1", "] = 1 }"],
    ["return ", "f(", "1", ")"],
    ["return ", "f{", "", "}"],
    ["return ", "a[", "1", "]"],
    ["return ", "- ", "a", ""],
    ["return ", "not ", "a", ""],
    ["return ", "a .. ", "a", ""],
    ["return ", "a ^ ", "a", ""],
    ["return ", "a + ", "a", ""],
    ["return ", "a or ", "a", ""],
    ["return a", ".b", "", ""],
    ["return a", ":b()", "", ""],
    ["return a", "[1]", "", ""],
    ["return a", "()", "", ""],
    ["return ", "a ? ", "b", " : c"],
    ["return ", "a ? b : ", "c", ""],
    ["return ", "|a| -> ", "a", ""],
    ["return ", "function(a = ", "1", ") end"],
    ["return ", "function() return ", "1", " end"],
    ["return ", "if a then b else ", "c", ""],
    ["return ", "$\"{", "1", "}\""],
    ["return ", "class A = ", "1", ""],
    ["", "do ", "", " end"],
    ["", "while a do ", "", " end"],
    ["", "if a then ", "", " end"],
    ["", "function f() ", "", " end"],
    ["", "f(1) do ", "", " end"],
    ["", "switch a do case 1: ", "", " end"],
    ["", "class A a = class B ", "", " end"],
    ["local a: ", "{ b: ", "int", " }"],
    ["match a do case ", "{ b = ", "1", " }"],
];

fn nested(shape: [&str; 4], levels: usize) -> String {
    let [before, opening, middle, closing] = shape;
    [
        before,
        &opening.repeat(levels),
        middle,
        &closing.repeat(levels),
    ]
    .concat()
}

fn on_a_small_thread(work: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(SMALLEST_THREAD)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the stack is large enough");
}

fn read_everywhere(source: &str) {
    let tree = concrete::parse(source);
    tree.root_node().to_sexp();
    tree.root_node().has_error();
    drop(tree);
    concrete::errors(source);
    concrete::highlight(source);
    mask::masked(source);

    if let Ok(block) = parser::parse(source) {
        printer::print(&block, None);
    }
}

#[test]
fn code_of_any_depth_is_read_or_refused_on_a_small_stack() {
    for shape in SHAPES {
        for levels in [60, 199, 900, DEEP] {
            on_a_small_thread(move || {
                let started = Instant::now();
                println!("{shape:?} {levels}");
                read_everywhere(&nested(shape, levels));
                assert!(started.elapsed() < MOST_TIME, "{shape:?} {levels}");
            });
        }
    }
}

#[test]
fn code_of_any_depth_is_formatted_or_left_alone_on_a_small_stack() {
    for shape in SHAPES {
        for levels in [60, 199, 900, 5000] {
            on_a_small_thread(move || {
                let started = Instant::now();
                println!("{shape:?} {levels}");
                format::format(&nested(shape, levels));
                assert!(started.elapsed() < MOST_TIME, "{shape:?} {levels}");
            });
        }
    }
}

#[test]
fn code_that_is_nested_too_deeply_is_one_error() {
    let source = nested(["return ", "(", "1", ")"], 300);
    assert_eq!(concrete::errors(&source), [[207, 208]]);
    assert_eq!(
        parser::parse(&source).map(|_| ()),
        Err("code is nested too deeply on line 1".to_owned())
    );

    let source = nested(["return ", "(", "1", ")"], 100);
    assert!(concrete::errors(&source).is_empty());
    assert!(parser::parse(&source).is_ok());
}

#[test]
fn a_text_inside_a_text_is_masked_like_before() {
    let source = r#"local a = $"x {f($"y {b} z", { c = 1 })} w" -- "d"
local e = $"open {f("}")"#;
    let masked = mask::masked(source);

    assert_eq!(
        masked.code.lines().next().map(str::trim_end),
        Some(r#"local a =      f(     b    , { c = 1 })"#)
    );
}
