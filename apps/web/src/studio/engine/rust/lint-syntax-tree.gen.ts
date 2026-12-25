export type Binding = { name: string; attribute?: string | null; hint?: string | null };

export type Block = { statements: Array<Statement>; comments_after?: Array<Comment> };

export type Branch = { condition: Expression; body: Block };

export type Comment = { text: string; blank_before?: boolean; same_line?: boolean };

export type Expression = { kind: 'nil' } | { kind: 'true' } | { kind: 'false' } | { kind: 'vararg' } | { kind: 'number'; text: string } | { kind: 'string'; text: string } | { kind: 'interpolated'; quote: string; parts: Array<Part> } | { kind: 'function'; function: Function } | { kind: 'lambda'; parameters: Array<string>; body: Expression } | { kind: 'table'; fields: Array<Field>; multiline?: boolean } | { kind: 'binary'; operator: string; left: Expression; right: Expression } | { kind: 'unary'; operator: string; operand: Expression } | { kind: 'name'; name: string } | { kind: 'member'; object: Expression; name: string; safe?: boolean } | { kind: 'index'; object: Expression; key: Expression } | { kind: 'call'; callee: Expression; arguments: Array<Expression>; style?: string | null } | { kind: 'method'; object: Expression; name: string; arguments: Array<Expression>; style?: string | null } | { kind: 'paren'; inner: Expression } | { kind: 'new'; class: Expression; arguments: Array<Expression> } | { kind: 'code'; text: string };

export type Field = { comments?: Array<Comment>; trailing?: Comment | null; blank_before?: boolean; blank_after_comments?: boolean } & FieldKind;

export type FieldKind = { field: 'positional'; value: Expression } | { field: 'named'; name: string; value: Expression; short?: boolean } | { field: 'keyed'; key: Expression; value: Expression };

export type Function = { parameters: Array<Parameter>; vararg?: boolean; returns?: string | null; body: Block };

export type FunctionName = { path: Array<string>; method?: string | null };

export type Parameter = { name: string; hint?: string | null; default?: Expression | null };

export type Part = { part: 'text'; text: string } | { part: 'value'; value: Expression; format?: string | null };

export type Statement = { comments?: Array<Comment>; inner_comments?: Array<Comment>; trailing?: Comment | null; blank_before?: boolean; blank_after_comments?: boolean; span?: [number, number] | null } & StatementKind;

export type StatementKind = { kind: 'local'; bindings: Array<Binding>; values: Array<Expression>; otherwise?: Block | null } | { kind: 'assign'; targets: Array<Expression>; values: Array<Expression> } | { kind: 'compound'; operator: string; target: Expression; value: Expression } | { kind: 'call'; call: Expression } | { kind: 'do'; body: Block } | { kind: 'while'; condition: Expression; body: Block } | { kind: 'repeat'; body: Block; condition: Expression } | { kind: 'if'; branches: Array<Branch>; otherwise?: Block | null } | { kind: 'numeric_for'; variable: string; start: Expression; finish: Expression; step?: Expression | null; body: Block } | { kind: 'generic_for'; names: Array<string>; values: Array<Expression>; body: Block } | { kind: 'as_for'; list: Expression; name: string; body: Block } | { kind: 'function'; name: FunctionName; function: Function } | { kind: 'local_function'; name: string; function: Function } | { kind: 'class'; local?: boolean; name: string; parent?: Expression | null; body: Block } | { kind: 'return'; values: Array<Expression> } | { kind: 'break' } | { kind: 'continue' } | { kind: 'goto'; label: string } | { kind: 'label'; label: string } | { kind: 'code'; text: string };
