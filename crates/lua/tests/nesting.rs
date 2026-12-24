use astral_lua::{branches, callbacks, compiler, fn_keyword, origins};

/// The smallest stack of a thread in the app, and room for what an unoptimized build adds.
const SMALLEST_THREAD: usize = if cfg!(debug_assertions) {
    4096 * 1024
} else {
    512 * 1024
};

const SHAPES: [[&str; 4]; 14] = [
    ["return ", "(", "1", ")"],
    ["return ", "{ a = ", "1", "}"],
    ["return ", "f(", "1", ")"],
    ["return ", "- ", "a", ""],
    ["return ", "a + ", "a", ""],
    ["return ", "a or ", "a", ""],
    ["return a", ".b", "", ""],
    ["return a", ":b()", "", ""],
    ["return ", "fn() return ", "1", " end"],
    ["return ", "$\"{", "1", "}\""],
    ["", "do ", "", " end"],
    ["", "if a then ", "", " end"],
    ["", "fn f() ", "", " end"],
    ["", "switch a do case 1: ", "", " end"],
];

fn nested([before, opening, middle, closing]: [&str; 4], levels: usize) -> String {
    [
        before,
        &opening.repeat(levels),
        middle,
        &closing.repeat(levels),
    ]
    .concat()
}

#[test]
fn code_of_any_depth_is_read_or_refused_on_a_small_stack() {
    for shape in SHAPES {
        for levels in [60, 199, 900, 20_000] {
            let source = nested(shape, levels);
            println!("{shape:?} {levels}");
            std::thread::Builder::new()
                .stack_size(SMALLEST_THREAD)
                .spawn(move || {
                    origins::mark(&source);
                    callbacks::handlers(&source);
                    branches::mark("nested", &source);
                    fn_keyword::desugar(source.as_bytes());
                    compiler::syntax_error(&source);
                })
                .expect("a thread")
                .join()
                .expect("the stack is large enough");
        }
    }
}
