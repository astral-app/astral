(identifier) @variable

((identifier) @variable.builtin
  (#eq? @variable.builtin "self"))

((identifier) @module
  (#eq? @module "astral"))

((identifier) @constant
  (#match? @constant "^[A-Z][A-Z_0-9]*$"))

((identifier) @type
  (#match? @type "^[A-Z][a-z][A-Za-z0-9]*$"))

((identifier) @module.builtin
  (#any-of? @module.builtin "table" "string" "math" "utf8" "coroutine" "os" "io" "debug" "package" "json" "crypto"))

(dot_index_expression
  field: (identifier) @property)

(safe_index_expression
  field: (identifier) @property)

(field
  name: (identifier) @property)

(parameter
  name: (identifier) @variable.parameter)

(lambda_parameters
  (identifier) @variable.parameter)

(function_declaration
  name: [
    (identifier) @function
    (dot_index_expression
      field: (identifier) @function)
    (method_index_expression
      method: (identifier) @function.method)
  ])

(method_declaration
  name: (identifier) @function.method)

(function_call
  name: [
    (identifier) @function.call
    (dot_index_expression
      field: (identifier) @function.call)
    (method_index_expression
      method: (identifier) @function.method.call)
  ])

(function_call
  name: (identifier) @function.builtin
  (#any-of? @function.builtin
    "assert" "collectgarbage" "error" "getmetatable" "ipairs" "load" "next" "pairs" "pcall" "print"
    "rawequal" "rawget" "rawlen" "rawset" "require" "select" "setmetatable" "tonumber" "tostring"
    "type" "xpcall"))

(class_declaration
  name: (identifier) @type)

(enum_declaration
  name: (identifier) @type)

(enum_member
  name: (identifier) @constant)

(new_expression
  class: (identifier) @type)

(type
  (identifier) @type)

(field_declaration
  name: (identifier) @property)

(variable_list
  (attribute
    "<" @punctuation.bracket
    (identifier) @attribute
    ">" @punctuation.bracket))

(modifier) @keyword.modifier

[
  "return"
] @keyword.return

[
  "function"
  "fn"
] @keyword.function

[
  "if"
  "then"
  "elseif"
  "else"
  "switch"
  "case"
  "default"
  "$if"
  "$elseif"
  "$else"
  "$end"
] @keyword.conditional

[
  "for"
  "while"
  "repeat"
  "until"
  "do"
  "in"
  "as"
] @keyword.repeat

[
  "local"
  "global"
  "goto"
  "end"
  "class"
  "extends"
  "enum"
  "begin"
  "export"
  "new"
] @keyword

[
  (break_statement)
  (continue_statement)
] @keyword

[
  "and"
  "or"
  "not"
] @keyword.operator

(label_statement) @label

(binary_expression
  operator: _ @operator)

(unary_expression
  operator: _ @operator)

(compound_assignment_statement
  operator: _ @operator)

(ternary_expression
  [
    "?"
    ":"
  ] @operator)

[
  "="
  "->"
] @operator

(lambda_expression
  "|" @punctuation.bracket)

[
  ";"
  ":"
  ","
  "."
  "?."
] @punctuation.delimiter

[
  "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

(interpolation
  [
    "{"
    "}"
  ] @punctuation.special)

(vararg_expression) @constant

(nil) @constant.builtin

[
  (false)
  (true)
] @boolean

(number) @number

(string) @string

(interpolated_string) @string

(escape_sequence) @string.escape

(comment) @comment

(hash_bang_line) @keyword.directive
