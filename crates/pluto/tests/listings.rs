fn listing(source: &str) -> String {
    astral_pluto::listing(source.as_bytes(), "=snapshot").unwrap()
}

#[test]
fn locals_and_arithmetic() {
    insta::assert_snapshot!(listing(
        "local a, b = 1, 2.5\nlocal c <const> = 10\nreturn a + b * c - 3"
    ));
}

#[test]
fn tables_and_fields() {
    insta::assert_snapshot!(listing(
        "local t = { 1, 2, x = 'y', [3] = true }\nt.z = t.x .. '!'\nreturn #t, t[1]"
    ));
}

#[test]
fn closures_and_upvalues() {
    insta::assert_snapshot!(listing(
        "local count = 0\nlocal function bump(by)\n  count = count + (by or 1)\n  return count\nend\nreturn bump(2)"
    ));
}

#[test]
fn loops_and_branches() {
    insta::assert_snapshot!(listing(
        "local sum = 0\nfor i = 1, 10 do\n  if i % 2 == 0 then sum = sum + i elseif i > 7 then break end\nend\nfor k, v in pairs({}) do sum = sum + v end\nwhile sum > 100 do sum = sum // 2 end\nreturn sum"
    ));
}

#[test]
fn varargs_and_calls() {
    insta::assert_snapshot!(listing(
        "local function pack(...)\n  return select('#', ...), { ... }\nend\nreturn pack(1, nil, 3)"
    ));
}

#[test]
fn pluto_operators() {
    insta::assert_snapshot!(listing(
        "local t = { a = 1 }\nlocal x = t?.a ?? 0\nlocal o = new t(1)\nlocal is = o instanceof t\nlocal order = 3 <=> 4\nlocal power = 2 ** 10\nt.a **= 2\nreturn x, is, order, power"
    ));
}

#[test]
fn compound_assignment_and_switch() {
    insta::assert_snapshot!(listing(
        "local n = 1\nn += 2\nn *= 3\nswitch n do\n  case 9: n = 0\n  default: n = -1\nend\nreturn n"
    ));
}

#[test]
fn global_declarations() {
    insta::assert_snapshot!(listing(
        "global <const> print\nglobal counter, total = 0, 10\nglobal function bump() counter = counter + 1 end\nreturn total % -3.0"
    ));
}

#[test]
fn keyword_toggles() {
    insta::assert_snapshot!(listing(
        "pluto_use switch = false\nlocal switch = 1\nlocal y = switch + 1\npluto_use \"0.6.0\"\nlocal x = 2\nswitch x do\n  case 2: x = y\nend\npluto_use * = false\nlocal class = 3\nreturn x, class"
    ));
}

#[test]
fn destructuring() {
    insta::assert_snapshot!(listing(
        "local t = { a = 1, b = 2, [\"c d\"] = 3 }\nlocal { a, b } = t\nlocal { x = a, y = [\"c d\"] } = t\nlocal [ first, second ] = { 10, 20 }\nreturn a, b, x, y, first, second"
    ));
}

#[test]
fn enums() {
    insta::assert_snapshot!(listing(
        "enum Color begin RED, GREEN = 5, BLUE end\nenum class Mode begin ON, OFF = 10 end\nlocal r = Color.RED + Mode.OFF + GREEN\nreturn r, Color:values(), Mode:names(), Color:kvmap(), Mode:vkmap()"
    ));
}

#[test]
fn constant_expressions() {
    insta::assert_snapshot!(listing(
        "$define N = 10\n$define DEBUG = true\nlocal a = $tostring(N)\nlocal b = $tonumber(\"ff\", 16)\nlocal c = $math.floor(2.7)\nlocal x, y = 1, 2\nlocal t = $object(x, y)\n$if DEBUG then\nprint(a)\n$else\nprint(b)\n$end\nreturn a, b, c, t"
    ));
}

#[test]
fn named_arguments() {
    insta::assert_snapshot!(listing(
        "local function area(width, height, depth)\n  return width * height * (depth or 1)\nend\nlocal a = area(height = 2, width = 3)\nlocal b = area(4, depth = 5, height = 6)\nreturn a, b"
    ));
}

#[test]
fn exports() {
    insta::assert_snapshot!(listing(
        "export version = \"1.0\"\nexport function greet(name)\n  return \"hi \" .. name\nend\nexport count, total = 1, 2"
    ));
}

#[test]
fn classes() {
    insta::assert_snapshot!(listing(
        "class Animal\n  protected sound = \"...\"\n  function __construct(public name, private age)\n  end\n  function speak()\n    return self.name .. self.sound\n  end\nend\nclass Dog extends Animal\n  function speak()\n    return parent.speak(self) .. \"!\"\n  end\nend\nreturn new Dog(\"rex\")"
    ));
}

#[test]
fn aliases() {
    insta::assert_snapshot!(listing(
        "$alias add(a, b) = a + b\n$alias two = 2\nreturn add(1, two)"
    ));
}

#[test]
fn defer_and_try() {
    insta::assert_snapshot!(listing(
        "local function save(f)\n  for i = 1, 2 do\n    defer f(i) end\n    if i == 2 then break end\n  end\n  local v = try f(1, 2)\n  return v, try f.open()\nend\nreturn save"
    ));
}

#[test]
fn record_test() {
    insta::assert_snapshot!(listing(
        "record Node { value: number|string, next: ?Node, at: { x: int }, any: any }\nlocal n = f()\nif n is Node then return n.value end"
    ));
}
