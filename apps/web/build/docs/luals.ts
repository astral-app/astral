import type { LanguageRegistration } from 'shiki';

// LuaLS type syntax, as the SDK reference writes signatures and types: `name?: type`, `fun(a: T): R`,
// `{ key: type }`, unions and dotted class names. Lua's own grammar reads none of it as types.
const identifier = '[A-Za-z_][A-Za-z0-9_]*';

/** The `luals` language: signatures and type expressions from LuaLS annotations. */
export const luals: LanguageRegistration = {
	name: 'luals',
	displayName: 'Lua',
	scopeName: 'source.luals',
	repository: {},
	patterns: [
		{ match: String.raw`"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'`, name: 'string.quoted.luals' },
		// A parameter or field name: the word before `:` or `?:`, even one named like a type (`table?: table`).
		{
			match: String.raw`(${identifier})(\?)?(?=\s*:)`,
			captures: {
				1: { name: 'variable.parameter.function.luals' },
				2: { name: 'keyword.operator.optional.luals' },
			},
		},
		{ match: String.raw`\bfun\b`, name: 'keyword.other.fun.luals' },
		{ match: String.raw`\b(?:nil|true|false)\b`, name: 'constant.language.luals' },
		{ match: String.raw`\b\d+(?:\.\d+)?\b`, name: 'constant.numeric.luals' },
		{
			match: String.raw`\b(?:string|integer|number|boolean|table|any|unknown|userdata|thread|function|self|void)\b`,
			name: 'support.type.primitive.luals',
		},
		// The called name: the last segment before `(` or `<`.
		{
			match: String.raw`(${identifier})(?=\s*[(<])`,
			name: 'entity.name.function.luals',
		},
		// Classes: a capitalised name, or a dotted one ending in one (`astral.ConfirmSpec`, `T`).
		{
			match: String.raw`\b(?:${identifier}\.)*[A-Z][A-Za-z0-9_]*\b`,
			name: 'support.type.class.luals',
		},
		{ match: String.raw`[|?]`, name: 'keyword.operator.luals' },
		{ match: String.raw`[(){}\[\],:<>]`, name: 'punctuation.separator.luals' },
	],
};
