/// <reference types="tree-sitter-cli/dsl" />

const PREC = {
	TERNARY: 1,
	COALESCE: 2,
	OR: 3,
	AND: 4,
	COMPARE: 5,
	BIT_OR: 6,
	BIT_NOT: 7,
	BIT_AND: 8,
	BIT_SHIFT: 9,
	CONCAT: 10,
	PLUS: 11,
	MULTI: 12,
	UNARY: 13,
	POWER: 14,
};

const RESERVED = [
	'and',
	'break',
	'do',
	'else',
	'elseif',
	'end',
	'false',
	'for',
	'function',
	'goto',
	'if',
	'in',
	'local',
	'nil',
	'not',
	'or',
	'repeat',
	'return',
	'then',
	'true',
	'until',
	'while',
];

const SOFT_KEYWORDS = [
	'fn',
	'case',
	'class',
	'switch',
	'enum',
	'export',
	'new',
	'extends',
	'static',
	'begin',
	'continue',
	'as',
	'public',
	'private',
	'protected',
];

const COMPOUND_OPERATORS = ['+=', '-=', '*=', '/=', '//=', '%=', '^=', '|=', '&=', '<<=', '>>=', '..=', '??='];

const listOf = (rule: RuleOrLiteral, separator: RuleOrLiteral, trailing = false) =>
	trailing
		? seq(rule, repeat(seq(separator, rule)), optional(separator))
		: seq(rule, repeat(seq(separator, rule)));

const optionalBlock = ($: GrammarSymbols<string>) => alias(optional($._block), $.block);

const nameList = ($: GrammarSymbols<string>) => listOf(field('name', $.identifier), ',');

const numberLiteral = (digits: RegExp, exponent: string, exponentDigits: RegExp) =>
	choice(
		seq(digits, /U?LL/i),
		seq(
			choice(seq(optional(digits), optional('.'), digits), seq(digits, optional('.'), optional(digits))),
			optional(seq(choice(exponent, exponent.toUpperCase()), seq(optional(choice('-', '+')), exponentDigits))),
			optional(choice('i', 'I')),
		),
	);

export default grammar({
	name: 'pluto',

	extras: ($) => [$.comment, /\s/],

	externals: ($) => [
		$._block_comment_start,
		$._block_comment_content,
		$._block_comment_end,
		$._block_string_start,
		$._block_string_content,
		$._block_string_end,
	],

	supertypes: ($) => [$.statement, $.expression, $.declaration, $.variable],

	word: ($) => $.identifier,

	reserved: {
		global: (_) => [...RESERVED],
	},

	rules: {
		chunk: ($) => seq(optional($.hash_bang_line), repeat($.statement), optional($.return_statement)),

		hash_bang_line: (_) => /#.*/,

		_block: ($) =>
			choice(seq(repeat1($.statement), optional($.return_statement)), seq(repeat($.statement), $.return_statement)),

		statement: ($) =>
			choice(
				$.empty_statement,
				$.assignment_statement,
				$.compound_assignment_statement,
				$.function_call,
				$.label_statement,
				$.break_statement,
				$.continue_statement,
				$.goto_statement,
				$.do_statement,
				$.while_statement,
				$.repeat_statement,
				$.if_statement,
				$.for_statement,
				$.switch_statement,
				$.compile_time_if_statement,
				$.declaration,
				$.export_statement,
			),

		return_statement: ($) => seq('return', optional(alias($._expression_list, $.expression_list)), optional(';')),

		empty_statement: (_) => ';',

		assignment_statement: ($) =>
			seq(
				alias($._variable_assignment_varlist, $.variable_list),
				field('operator', '='),
				alias($._variable_assignment_explist, $.expression_list),
			),

		compound_assignment_statement: ($) =>
			seq(field('name', $.variable), field('operator', choice(...COMPOUND_OPERATORS)), field('value', $.expression)),

		_variable_assignment_varlist: ($) => listOf(field('name', $.variable), ','),

		_variable_assignment_explist: ($) => listOf(field('value', $.expression), ','),

		label_statement: ($) => seq('::', $.identifier, '::'),

		break_statement: (_) => 'break',

		continue_statement: (_) => 'continue',

		goto_statement: ($) => seq('goto', $.identifier),

		do_statement: ($) => seq('do', field('body', optionalBlock($)), 'end'),

		while_statement: ($) => seq('while', field('condition', $.expression), 'do', field('body', optionalBlock($)), 'end'),

		repeat_statement: ($) => seq('repeat', field('body', optionalBlock($)), 'until', field('condition', $.expression)),

		if_statement: ($) =>
			seq(
				'if',
				field('condition', $.expression),
				'then',
				field('consequence', optionalBlock($)),
				repeat(field('alternative', $.elseif_statement)),
				optional(field('alternative', $.else_statement)),
				'end',
			),

		elseif_statement: ($) =>
			seq('elseif', field('condition', $.expression), 'then', field('consequence', optionalBlock($))),

		else_statement: ($) => seq('else', field('body', optionalBlock($))),

		for_statement: ($) =>
			seq(
				'for',
				field('clause', choice($.for_generic_clause, $.for_numeric_clause, $.for_as_clause)),
				'do',
				field('body', optionalBlock($)),
				'end',
			),

		for_generic_clause: ($) =>
			seq(alias($._name_list, $.variable_list), 'in', alias($._expression_list, $.expression_list)),

		for_numeric_clause: ($) =>
			seq(
				field('name', $.identifier),
				field('operator', '='),
				field('start', $.expression),
				',',
				field('end', $.expression),
				optional(seq(',', field('step', $.expression))),
			),

		for_as_clause: ($) =>
			seq(field('table', $.expression), 'as', alias($._name_list, $.variable_list)),

		_name_list: ($) => nameList($),

		compile_time_if_statement: ($) =>
			seq(
				'$if',
				field('condition', $.expression),
				'then',
				field('consequence', optionalBlock($)),
				repeat(field('alternative', $.compile_time_elseif_clause)),
				optional(field('alternative', $.compile_time_else_clause)),
				'$end',
			),

		compile_time_elseif_clause: ($) =>
			seq('$elseif', field('condition', $.expression), 'then', field('consequence', optionalBlock($))),

		compile_time_else_clause: ($) => seq('$else', field('body', optionalBlock($))),

		switch_statement: ($) =>
			seq(
				'switch',
				field('value', $.expression),
				'do',
				repeat(field('case', $.case_clause)),
				optional(field('default', $.default_clause)),
				'end',
			),

		case_clause: ($) => seq('case', listOf(field('value', $.expression), ','), ':', field('body', optionalBlock($))),

		default_clause: ($) => seq(alias(token(prec(1, /default\s*:/)), 'default'), field('body', optionalBlock($))),

		export_statement: ($) => seq('export', $.declaration),

		declaration: ($) =>
			choice(
				$.function_declaration,
				field('local_declaration', alias($._local_function_declaration, $.function_declaration)),
				field('local_declaration', $.variable_declaration),
				field('global_declaration', alias($._global_function_declaration, $.function_declaration)),
				field('global_declaration', alias($._global_variable_declaration, $.variable_declaration)),
				field(
					'global_declaration',
					alias($._global_implicit_variable_declaration, $.implicit_variable_declaration),
				),
				$.class_declaration,
				$.enum_declaration,
			),

		_function_keyword: (_) => choice('function', 'fn'),

		function_declaration: ($) => seq($._function_keyword, field('name', $._function_name), $._function_body),

		_local_function_declaration: ($) =>
			seq('local', $._function_keyword, field('name', $.identifier), $._function_body),

		_global_function_declaration: ($) =>
			seq('global', $._function_keyword, field('name', $.identifier), $._function_body),

		_function_name: ($) =>
			choice(
				$._function_name_prefix_expression,
				alias($._function_name_method_index_expression, $.method_index_expression),
			),

		_function_name_prefix_expression: ($) =>
			choice($.identifier, alias($._function_name_dot_index_expression, $.dot_index_expression)),

		_function_name_dot_index_expression: ($) =>
			seq(field('table', $._function_name_prefix_expression), '.', field('field', $.identifier)),

		_function_name_method_index_expression: ($) =>
			seq(field('table', $._function_name_prefix_expression), ':', field('method', $.identifier)),

		class_declaration: ($) =>
			seq(
				optional('local'),
				'class',
				field('name', $.identifier),
				optional(seq('extends', field('parent', $.expression))),
				repeat(field('member', $._class_member)),
				'end',
			),

		_class_member: ($) => choice($.method_declaration, $.field_declaration, $.empty_statement),

		method_declaration: ($) =>
			seq(
				optional(field('modifier', $.modifier)),
				$._function_keyword,
				field('name', $.identifier),
				$._function_body,
			),

		field_declaration: ($) =>
			seq(
				optional(field('modifier', $.modifier)),
				field('name', $.identifier),
				optional(seq(':', field('type', $.type))),
				optional(seq('=', field('value', $.expression))),
			),

		modifier: (_) => choice('static', 'public', 'private', 'protected'),

		enum_declaration: ($) =>
			seq(
				optional('local'),
				'enum',
				optional('class'),
				optional(field('name', $.identifier)),
				'begin',
				optional(listOf(field('member', $.enum_member), ',', true)),
				'end',
			),

		enum_member: ($) => seq(field('name', $.identifier), optional(seq('=', field('value', $.expression)))),

		variable_declaration: ($) =>
			seq(
				'local',
				choice(alias($._att_name_list, $.variable_list), alias($._variable_assignment, $.assignment_statement)),
			),

		_global_variable_declaration: ($) =>
			seq(
				'global',
				choice(alias($._att_name_list, $.variable_list), alias($._variable_assignment, $.assignment_statement)),
			),

		_variable_assignment: ($) =>
			seq(
				alias($._att_name_list, $.variable_list),
				field('operator', '='),
				alias($._variable_assignment_explist, $.expression_list),
			),

		_att_name_list: ($) =>
			seq(
				optional(field('attribute', alias($._attrib, $.attribute))),
				listOf(
					seq(
						field('name', $.identifier),
						optional(field('attribute', alias($._attrib, $.attribute))),
						optional(seq(':', field('type', $.type))),
					),
					',',
				),
			),

		_global_implicit_variable_declaration: ($) =>
			seq('global', optional(field('attribute', alias($._attrib, $.attribute))), '*'),

		_attrib: ($) => seq('<', $.identifier, '>'),

		type: ($) => prec.right(seq(optional('?'), listOf($.identifier, '|'))),

		_expression_list: ($) => listOf($.expression, ','),

		expression: ($) =>
			choice(
				$.nil,
				$.false,
				$.true,
				$.number,
				$.string,
				$.interpolated_string,
				$.vararg_expression,
				$.function_definition,
				$.lambda_expression,
				$.new_expression,
				$.variable,
				$.function_call,
				$.parenthesized_expression,
				$.table_constructor,
				$.binary_expression,
				$.unary_expression,
				$.ternary_expression,
			),

		nil: (_) => 'nil',

		false: (_) => 'false',

		true: (_) => 'true',

		number: (_) => {
			const decimal = /[0-9][0-9_]*/;
			const hex = /[a-fA-F0-9][a-fA-F0-9_]*/;
			const binary = /[01][01_]*/;

			return token(
				choice(
					numberLiteral(decimal, 'e', decimal),
					seq(choice('0x', '0X'), numberLiteral(hex, 'p', decimal)),
					seq(choice('0b', '0B'), choice(seq(binary, /U?LL/i), seq(binary, optional(choice('i', 'I'))))),
				),
			);
		},

		string: ($) => choice($._quote_string, $._block_string),

		_quote_string: ($) =>
			choice(
				seq(
					field('start', alias('"', '"')),
					field('content', optional(alias($._doublequote_string_content, $.string_content))),
					field('end', alias('"', '"')),
				),
				seq(
					field('start', alias("'", "'")),
					field('content', optional(alias($._singlequote_string_content, $.string_content))),
					field('end', alias("'", "'")),
				),
			),

		_doublequote_string_content: ($) =>
			repeat1(choice(token.immediate(prec(1, /[^"\\]+/)), $.escape_sequence)),

		_singlequote_string_content: ($) =>
			repeat1(choice(token.immediate(prec(1, /[^'\\]+/)), $.escape_sequence)),

		_block_string: ($) =>
			seq(
				field('start', alias($._block_string_start, '[[')),
				field('content', alias($._block_string_content, $.string_content)),
				field('end', alias($._block_string_end, ']]')),
			),

		interpolated_string: ($) =>
			choice(
				seq(
					'$"',
					repeat(
						choice(
							alias(token.immediate(prec(1, /[^"\\{]+/)), $.string_content),
							$.escape_sequence,
							$.interpolation,
						),
					),
					token.immediate('"'),
				),
				seq(
					"$'",
					repeat(
						choice(
							alias(token.immediate(prec(1, /[^'\\{]+/)), $.string_content),
							$.escape_sequence,
							$.interpolation,
						),
					),
					token.immediate("'"),
				),
			),

		interpolation: ($) => seq(token.immediate('{'), field('value', $.expression), '}'),

		escape_sequence: () =>
			token.immediate(
				seq(
					'\\',
					choice(/[\nabfnrtv\\'"{}]/, /z\s*/, /[0-9]{1,3}/, /x[0-9a-fA-F]{2}/, /u\{[0-9a-fA-F]+\}/),
				),
			),

		vararg_expression: (_) => '...',

		function_definition: ($) => seq($._function_keyword, $._function_body),

		_function_body: ($) =>
			seq(
				field('parameters', $.parameters),
				optional(seq(':', field('return_type', $.type))),
				field('body', optionalBlock($)),
				'end',
			),

		parameters: ($) => seq('(', optional($._parameter_list), ')'),

		_parameter_list: ($) =>
			choice(
				seq(listOf($.parameter, ','), optional(seq(',', $._vararg_parameter))),
				$._vararg_parameter,
			),

		parameter: ($) =>
			seq(
				field('name', $.identifier),
				optional(seq(':', field('type', $.type))),
				optional(seq('=', field('default', $.expression))),
			),

		_vararg_parameter: ($) => seq($.vararg_expression, optional(field('name', $.identifier))),

		lambda_expression: ($) =>
			prec.right(
				seq(
					'|',
					optional(field('parameters', alias(nameList($), $.lambda_parameters))),
					'|',
					'->',
					field('body', $.expression),
				),
			),

		new_expression: ($) => prec(1, seq('new', field('class', $._prefix_expression), field('arguments', $.arguments))),

		_prefix_expression: ($) => prec(1, choice($.variable, $.function_call, $.parenthesized_expression)),

		variable: ($) =>
			choice(
				$._contextual_keyword,
				$.identifier,
				$.bracket_index_expression,
				$.dot_index_expression,
				$.safe_index_expression,
			),

		bracket_index_expression: ($) =>
			seq(field('table', $._prefix_expression), '[', field('field', $.expression), ']'),

		dot_index_expression: ($) =>
			seq(field('table', $._prefix_expression), '.', field('field', choice($.identifier, $._soft_keyword_name))),

		safe_index_expression: ($) => seq(field('table', $._prefix_expression), '?.', field('field', $.identifier)),

		function_call: ($) =>
			seq(
				field('name', choice($._prefix_expression, $.method_index_expression)),
				field('arguments', $.arguments),
			),

		method_index_expression: ($) =>
			seq(field('table', $._prefix_expression), choice(':', '?:'), field('method', $.identifier)),

		arguments: ($) =>
			choice(seq('(', optional(listOf($.expression, ',')), ')'), $.table_constructor, $.string),

		parenthesized_expression: ($) => seq('(', $.expression, ')'),

		table_constructor: ($) => seq('{', optional($._field_list), '}'),

		_field_list: ($) => listOf($.field, $._field_sep, true),

		_field_sep: (_) => choice(',', ';'),

		field: ($) =>
			choice(
				seq('[', field('name', $.expression), ']', field('operator', '='), field('value', $.expression)),
				seq(field('name', choice($._contextual_keyword, $.identifier, $._soft_keyword_name)), '=', field('value', $.expression)),
				field('value', $.expression),
			),

		binary_expression: ($) =>
			choice(
				...(
					[
						['??', PREC.COALESCE],
						['or', PREC.OR],
						['and', PREC.AND],
						['<', PREC.COMPARE],
						['<=', PREC.COMPARE],
						['==', PREC.COMPARE],
						['~=', PREC.COMPARE],
						['!=', PREC.COMPARE],
						['>=', PREC.COMPARE],
						['>', PREC.COMPARE],
						['|', PREC.BIT_OR],
						['~', PREC.BIT_NOT],
						['&', PREC.BIT_AND],
						['<<', PREC.BIT_SHIFT],
						['>>', PREC.BIT_SHIFT],
						['+', PREC.PLUS],
						['-', PREC.PLUS],
						['*', PREC.MULTI],
						['/', PREC.MULTI],
						['//', PREC.MULTI],
						['%', PREC.MULTI],
					] as const
				).map(([operator, precedence]) =>
					prec.left(
						precedence,
						seq(field('left', $.expression), field('operator', operator), field('right', $.expression)),
					),
				),
				...(
					[
						['..', PREC.CONCAT],
						['^', PREC.POWER],
					] as const
				).map(([operator, precedence]) =>
					prec.right(
						precedence,
						seq(field('left', $.expression), field('operator', operator), field('right', $.expression)),
					),
				),
			),

		ternary_expression: ($) =>
			prec.right(
				PREC.TERNARY,
				seq(
					field('condition', $.expression),
					'?',
					field('consequence', $.expression),
					':',
					field('alternative', $.expression),
				),
			),

		unary_expression: ($) =>
			prec.left(PREC.UNARY, seq(field('operator', choice('not', '!', '#', '-', '~')), field('operand', $.expression))),

		identifier: (_) =>
			token(seq(/[^\p{Control}\s+\-*/%^#&~|<>=(){}\[\];:,.\\'"\d?!$]/, /[^\p{Control}\s+\-*/%^#&~|<>=(){}\[\];:,.\\'"?!$]*/)),

		comment: ($) =>
			choice(
				seq(field('start', '--'), field('content', alias(/[^\r\n]*/, $.comment_content))),
				seq(
					field('start', alias($._block_comment_start, '[[')),
					field('content', alias($._block_comment_content, $.comment_content)),
					field('end', alias($._block_comment_end, ']]')),
				),
			),

		_contextual_keyword: (_) => 'global',

		_soft_keyword_name: ($) => alias(choice(...SOFT_KEYWORDS), $.identifier),
	},
});
