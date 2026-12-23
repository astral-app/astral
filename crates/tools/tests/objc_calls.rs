use std::collections::BTreeMap;

use astral_tools::objc_calls::{Index, calls, code, findings, learn_methods};

const BINDINGS: &str = r#"
impl UILabel {
    extern_methods!(
        #[unsafe(method(setNumberOfLines:))]
        #[unsafe(method_family = none)]
        pub fn setNumberOfLines(&self, number_of_lines: NSInteger);

        #[unsafe(method(isEnabled))]
        pub fn isEnabled(&self) -> bool;

        /// Not a method: fn nothing(&self);
        #[unsafe(method(initWithFrame:style:))]
        pub fn initWithFrame_style(
            this: Allocated<Self>,
            frame: CGRect,
            style: UITableViewStyle,
        ) -> Retained<Self>;

        #[unsafe(method(removeItemAtURL:error:_))]
        pub fn removeItemAtURL_error(&self, url: &NSURL) -> Result<(), Retained<NSError>>;
    );
}
"#;

fn index() -> Index {
    let aliases = BTreeMap::from([("UITableViewStyle".to_owned(), "NSInteger".to_owned())]);
    let mut index = Index::default();
    learn_methods(BINDINGS, &aliases, &mut index.public);
    index.private.insert("guestHandle".to_owned());
    index
}

fn problems(body: &str) -> Vec<(usize, String)> {
    findings(
        &format!("fn run(view: &AnyObject) {{\n{body}\n}}\n"),
        &index(),
    )
}

#[test]
fn reads_what_a_binding_returns_and_takes() {
    let declared = |selector: &str| index().public[selector].iter().cloned().collect::<Vec<_>>();

    assert_eq!(declared("setNumberOfLines:"), ["v q"]);
    assert_eq!(declared("isEnabled"), ["B"]);
    assert_eq!(declared("initWithFrame:style:"), ["@ CGRect q"]);
    assert_eq!(declared("removeItemAtURL:error:"), ["B @ ^"]);
}

#[test]
fn accepts_calls_that_fit() {
    assert_eq!(
        problems(
            "let _: () = unsafe { msg_send![view, setNumberOfLines: 0isize] };
let on: bool = unsafe { msg_send![view, isEnabled] };
let done: Result<(), Retained<NSError>> = unsafe { msg_send![view, removeItemAtURL: &*url, error: _] };
let handle: u64 = unsafe { msg_send![view, guestHandle] };"
        ),
        []
    );
}

#[test]
fn names_a_wrong_result_argument_or_selector() {
    let found = problems(
        "let _: () = unsafe { msg_send![view, setNumberOfLines: 0] };
let on: f64 = unsafe { msg_send![view, isEnabled] };
let _: () = unsafe { msg_send![view, setNumberOfLine: 0isize] };",
    );
    let lines: Vec<usize> = found.iter().map(|(line, _)| *line).collect();

    assert_eq!(lines, [2, 3, 4]);
    assert!(
        found[0]
            .1
            .contains("sent as `v i`, but Apple declares `v q`")
    );
    assert!(
        found[2]
            .1
            .contains("setNumberOfLine: is not a known selector")
    );
}

#[test]
fn follows_a_result_through_a_functions_last_line() {
    let found =
        calls("fn on(view: &AnyObject) -> bool {\n    unsafe { msg_send![view, isEnabled] }\n}\n");

    assert_eq!(found[0].returns, "B");
    assert_eq!(code("Option<Retained<NSString>>", &BTreeMap::new()), "@");
}
