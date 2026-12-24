pub const KEYWORDS: [&str; 35] = ["and", "break", "case", "class", "continue", "default", "defer", "do", "else", "elseif", "end", "enum", "export", "false", "fn", "for", "goto", "if", "in", "is", "local", "match", "new", "nil", "not", "or", "record", "repeat", "return", "switch", "then", "true", "try", "until", "while"];

pub const GLOBALS: [&str; 35] = ["assert", "base32", "base58", "base64", "bigint", "buffer", "canvas", "coroutine", "crypto", "error", "exportvar", "getmetatable", "ipairs", "math", "next", "pairs", "pcall", "print", "rawequal", "rawget", "rawlen", "rawset", "regex", "require", "select", "setmetatable", "string", "table", "tonumber", "tostring", "type", "url", "utf8", "xml", "xpcall"];

/// The functions of a library that every plugin has as a global.
pub fn members(library: &str) -> &'static [&'static str] {
    match library {
        "string" => &["byte", "casefold", "char", "contains", "endswith", "find", "format", "formatint", "fromhex", "gmatch", "gsub", "isalnum", "isalpha", "isascii", "islower", "isupper", "iswhitespace", "len", "levenshtein", "lower", "lstrip", "match", "pack", "packsize", "partition", "rep", "replace", "reverse", "rfind", "rstrip", "span", "split", "startswith", "strip", "sub", "tohex", "truncate", "uformat", "unpack", "upper"],
        "table" => &["back", "checkall", "chunk", "clear", "clone", "concat", "contains", "countvalues", "create", "dedup", "deduped", "deduplicate", "deduplicated", "filter", "filtered", "find", "findindex", "findkey", "foreach", "getn", "insert", "invert", "isarray", "keys", "map", "mapped", "max", "min", "modget", "modset", "move", "pack", "reduce", "remove", "reorder", "reordered", "reverse", "reversed", "size", "slice", "sort", "sorted", "unpack", "values"],
        "math" => &["abs", "acos", "asin", "atan", "atan2", "cbrt", "ceil", "clz", "cos", "ctz", "deg", "exp", "floor", "fmod", "frexp", "huge", "hypot", "inf", "isnan", "ldexp", "log", "max", "maxinteger", "min", "mininteger", "modf", "pi", "popcnt", "rad", "rand", "random", "randomseed", "round", "sdiv", "sin", "smod", "sqrt", "tan", "tointeger", "trunc", "type", "udiv", "ult", "umod"],
        "utf8" => &["char", "charpattern", "codepoint", "codes", "from16", "len", "offset", "to16"],
        "coroutine" => &["close", "create", "isyieldable", "resume", "running", "status", "wrap", "xresume", "yield"],
        _ => &[],
    }
}

/// The functions of `library` that a value takes as methods, without those that don't take it first.
pub fn methods(library: &str) -> impl Iterator<Item = &'static str> {
    let skipped: &[&str] = match library {
        "string" => &["char", "fromhex", "pack", "packsize", "formatint", "uformat", "unpack"],
        _ => &["create", "pack", "getn"],
    };

    members(library)
        .iter()
        .copied()
        .filter(move |name| !skipped.contains(name))
}
