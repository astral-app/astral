use astral_pluto::{compile, warnings};

const POINT: &str = "record Point { x: number, y: number, label: ?string }\n";
const NESTED: &str = "record Line { from: Point, to: ?Point }\n";

fn problem(source: &str) -> String {
    match compile(format!("{POINT}{NESTED}{source}").as_bytes(), "=records") {
        Ok(_) => "fine".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn fine(source: &str) {
    assert_eq!(problem(source), "fine", "{source}");
}

fn refused(source: &str, reason: &str) {
    let problem = problem(source);
    assert!(problem.contains(reason), "{source}\n{problem}");
}

#[test]
fn a_record_is_built_read_and_written() {
    for source in [
        "local p = Point { x = 1, y = 2.5 } p.x = 3 p.label = 'a' p.label = nil return p.x + p.y",
        "local p = Point { x = 1, y = 2, label = 'a', }",
        "local l = Line { from = Point { x = 1, y = 2 } } return l.from.x, l.to?.x",
        "local l = Line { from = { x = 1, y = 2 } }",
        "return Point { x = 1, y = 2 }.x",
        "local function f(p: Point, q: ?Point): Point return p end return f(Point { x = 1, y = 2 }).x",
        "local p = Point { x = 1, y = 2 } p = nil p = Point { x = 1, y = 2 } return p",
        "record Node { value: any, next: ?Node } local n = Node { value = 1, next = Node { value = 2 } } return n.next.next",
    ] {
        fine(source);
    }
}

#[test]
fn values_of_unknown_type_are_left_alone() {
    for source in [
        "local p = Point { x = tonumber('1'), y = print }",
        "local p = Point { x = a.b[1].c, y = a:b(), label = a and b }",
        "local p = Point { x = 1, y = 2 } local t = {} t.x = p t.z = p.x return t.z, t.q.z",
        "local p = Point { x = 1, y = 2 } return p['z'], (p or {}).z, p:z()",
        "local l = Line { from = {x=1,y=1} } return l.from[1].z, l.from:get().z, l.from().z",
        "local t = c and Point { x = 1, y = 2 } or { z = 1 } return t.z",
    ] {
        fine(source);
    }
}

#[test]
fn the_name_can_still_be_a_variable() {
    fine("local record = 1 record = 2 record += 1 return record");
    fine("record.x = 1 record('a') record { x = 1 } record:go() return record");
    fine("local Point = { z = 1 } return Point.z, Point");
    fine("local function f(Point) return Point { z = 1 } end return f");
}

#[test]
fn a_wrong_constructor_is_refused() {
    refused("return Point { x = 1 }", "record 'Point' is missing 'y'");
    refused("return Point {}", "record 'Point' is missing 'x', 'y'");
    refused(
        "return Point { x = 1, y = 2, z = 3 }",
        "record 'Point' has no field 'z'; it has x, y, label",
    );
    refused(
        "return Point { x = 1, x = 2, y = 3 }",
        "record 'Point' gets 'x' twice",
    );
    refused(
        "return Point { x = 'a', y = 2 }",
        "field 'x' is 'number', but gets a 'string' value",
    );
    refused(
        "return Line { from = { x = 1 } }",
        "field 'from' is 'Point', but gets a",
    );
    refused(
        "local l = Line { from = Point { x = 1, y = 2 } } return Line { from = l }",
        "field 'from' is 'Point', but gets a",
    );
    refused("return Point", "record 'Point' is a type");
}

#[test]
fn unknown_fields_are_refused_wherever_the_type_is_known() {
    for source in [
        "local p = Point { x = 1, y = 2 } return p.z",
        "local p = Point { x = 1, y = 2 } p.z = 1",
        "local p = Point { x = 1, y = 2 } return function() return p.z end",
        "local p = Point { x = 1, y = 2 } return function() return function() p.z = 2 end end",
        "local function f(p: Point) return p.z end",
        "local function f(p: ?Point) return p.z end",
        "local l = Line { from = { x = 1, y = 2 } } return l.from.z",
        "local l = Line { from = { x = 1, y = 2 } } l.to.z = 1",
        "return Point { x = 1, y = 2 }.z",
    ] {
        refused(source, "record 'Point' has no field 'z'");
    }
}

#[test]
fn a_field_keeps_its_type() {
    refused(
        "local p = Point { x = 1, y = 2 } p.x = 'a'",
        "field 'x' is 'number', but gets a 'string' value",
    );
    refused(
        "local p = Point { x = 1, y = 2 } p.x = nil",
        "field 'x' is 'number', but gets a 'nil' value",
    );
    fine("local p = Point { x = 1, y = 2 } p.x = p.y + 1 p.x += 1 p.label = 'a' .. p.x");
}

#[test]
fn a_wrong_declaration_is_refused() {
    refused(
        "record Point { x: number }",
        "record 'Point' is already declared",
    );
    refused(
        "record P { x: number, x: string }",
        "record 'P' declares 'x' twice",
    );
    refused("record P {}", "record 'P' needs 1 to 255 fields");
}

#[test]
fn a_variable_that_stops_being_its_record_is_warned_about() {
    let found = warnings(
        format!("{POINT}local p = Point {{ x = 1, y = 2 }}\np = 'a'\nreturn p\n").as_bytes(),
        "=records",
    )
    .expect("compiles");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("'?Point'"), "{found:?}");
}

#[test]
fn a_test_tells_what_the_variable_is() {
    let refused_after = "record 'Point' has no field 'z'";

    for source in [
        "local p = f() if p is Point then return p.z end",
        "local p = f() if p is Point and p.x then return p.z end",
        "local p = f() if not (p is Point) then return end return p.z",
        "local p = f() if not (p is Point) then return else return p.z end",
        "local p = f() if not p is Point or p.x == 1 then return end return p.z",
        "local p, q = f() if q is Line then return elseif p is Point then return p.z end",
        "for _, p in f() do if not (p is Point) then continue end print(p.z) end",
        "local p = f() if p is Point then local q = p return q.z end",
        "local p = f() if p is Point then if c then return p.z end end",
    ] {
        refused(source, refused_after);
    }

    for source in [
        "local p = f() if p is Point then return p.x end return p.z",
        "local p = f() if p is Point or c then return p.z end",
        "local p = f() if not (p is Point) then print(p.z) end return p.z",
        "local p = f() if (p is Point) == c then return p.z end",
        "local p = f() if p is Point then p = f() return p.z end",
        "local p = f() if p is Point then p, c = f() return p.z end",
        "local p = f() if p is Point then c(function() p = f() end) return p.z end",
        "local p = f() if p is Point then local p = f() return p.z end",
        "return f() is Point ? 1 : 2, not f().x is Line",
        "local p = f() return function() return p is Point end",
    ] {
        fine(source);
    }
}

#[test]
fn a_test_needs_a_record_and_is_can_still_be_a_variable() {
    refused(
        "return f() is Circle",
        "'is' needs a type or a record, and 'Circle' is neither",
    );
    refused(
        "local Point = 1 return f() is Point",
        "'is' needs a type or a record, and 'Point' is neither",
    );
    fine("local is = 1 is = 2 is += 1 return is, { is = is }.is");
    fine("local p = f() is(p) is.x = 1 is { 1 } is:go() return is");
    fine("local p = is\nlocal q = p\nis = q");
}

#[test]
fn a_match_knows_the_record_it_tested() {
    for source in [
        "match a do case is Point then return a.x end",
        "match a do case { from is Point, to = { x } } if from.x > x then return from.y end",
        "match a do case { b, c is string }, { b is nil } then return b, c end",
        "local match, case = 1, 2 match = case match.x = 1 match(case) match { 1 } match 'a' match:go()",
    ] {
        fine(source);
    }

    refused(
        "match a do case { from is Point } then return from.z end",
        "record 'Point' has no field 'z'",
    );
    refused("match a do case { 1 } then end", "expected");
    refused(
        "match a do case _ if b do end end",
        "expected 'then' after the condition",
    );
    refused(
        "match a do print(1) case _ then end",
        "syntax error near 'a'",
    );
}
