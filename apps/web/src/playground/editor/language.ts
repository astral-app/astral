import type { languages } from 'monaco-editor/editor/editor.api';

import type { ApiEntry } from '~/playground/engine/tools';

/** The id Monaco knows Pluto by. */
export const PLUTO = 'pluto';

const KEYWORDS =
	'and break class continue do else elseif end enum export false fn for function goto if in local new nil not or repeat return switch case default then true until while begin'.split(
		' ',
	);
const BUILTINS =
	'print pairs ipairs type tostring tonumber select setmetatable getmetatable rawget rawset require pcall xpcall error assert next table string math utf8 coroutine self'.split(
		' ',
	);

export type Candidate = ApiEntry & { name: string };

/**
 * Pluto's tokenizer: Lua plus `fn`, `$"…{expr}…"` strings, lambdas and compound assignment.
 * Token names match the editor theme's rules.
 */
export const monarch: languages.IMonarchLanguage = {
	defaultToken: '',
	tokenPostfix: '.pluto',
	keywords: KEYWORDS,
	builtins: BUILTINS,
	brackets: [
		{ open: '{', close: '}', token: 'delimiter.curly' },
		{ open: '[', close: ']', token: 'delimiter.square' },
		{ open: '(', close: ')', token: 'delimiter.parenthesis' },
	],
	symbols: /[=><!~?:&|+\-*/^%#.]+/,
	escapes: /\\(?:[abfnrtvz\\"'{}\n]|x[0-9A-Fa-f]{2}|\d{1,3}|u\{[0-9A-Fa-f]+\})/,
	tokenizer: {
		root: [
			[/--\[(=*)\[/, 'comment', '@comment.$1'],
			[/--.*$/, 'comment'],
			[/\[(=*)\[/, 'string', '@longString.$1'],
			[/\$"/, 'string', '@interpolated'],
			[/"/, 'string', '@string."'],
			[/'/, 'string', "@string.'"],
			[/0[xX][\da-fA-F_]+/, 'number.hex'],
			[/0[bB][01_]+/, 'number'],
			[/\d[\d_]*(?:\.\d+)?(?:[eE][-+]?\d+)?/, 'number'],
			[/\|[\w,\s]*\|\s*->/, 'operator'],
			[/astral\b/, 'namespace'],
			[
				/[A-Za-z_]\w*(?=\s*\()/,
				{
					cases: {
						'@keywords': 'keyword',
						'@builtins': 'predefined',
						'~[A-Z].*': 'type',
						'@default': 'function',
					},
				},
			],
			[
				/[A-Za-z_]\w*/,
				{
					cases: {
						'@keywords': 'keyword',
						'@builtins': 'predefined',
						'~[A-Z].*': 'type',
						'@default': 'identifier',
					},
				},
			],
			[/[{}()[\]]/, '@brackets'],
			[/[;,]/, 'delimiter'],
			[/@symbols/, 'operator'],
			[/\s+/, 'white'],
		],
		comment: [
			[/[^\]]+/, 'comment'],
			[
				/\](=*)\]/,
				{ cases: { '$1==$S2': { token: 'comment', next: '@pop' }, '@default': 'comment' } },
			],
			[/./, 'comment'],
		],
		longString: [
			[/[^\]]+/, 'string'],
			[
				/\](=*)\]/,
				{ cases: { '$1==$S2': { token: 'string', next: '@pop' }, '@default': 'string' } },
			],
			[/./, 'string'],
		],
		string: [
			[/[^\\"'\n]+/, 'string'],
			[/@escapes/, 'string.escape'],
			[/\\./, 'string.escape.invalid'],
			[
				/["']/,
				{ cases: { '$#==$S2': { token: 'string', next: '@pop' }, '@default': 'string' } },
			],
			[/$/, 'string', '@pop'],
		],
		interpolated: [
			[/[^\\"{\n]+/, 'string'],
			[/@escapes/, 'string.escape'],
			[/\{/, 'delimiter.interpolation', '@interpolation'],
			[/"/, 'string', '@pop'],
			[/$/, 'string', '@pop'],
		],
		interpolation: [[/\}/, 'delimiter.interpolation', '@pop'], { include: 'root' }],
	},
};

/** Comments, brackets, auto-closing pairs and the block keywords that indent, as astral's formatter does. */
export const configuration: languages.LanguageConfiguration = {
	comments: { lineComment: '--', blockComment: ['--[[', ']]'] },
	brackets: [
		['{', '}'],
		['[', ']'],
		['(', ')'],
	],
	autoClosingPairs: [
		{ open: '{', close: '}' },
		{ open: '[', close: ']' },
		{ open: '(', close: ')' },
		{ open: '"', close: '"', notIn: ['string'] },
		{ open: "'", close: "'", notIn: ['string', 'comment'] },
	],
	surroundingPairs: [
		{ open: '{', close: '}' },
		{ open: '[', close: ']' },
		{ open: '(', close: ')' },
		{ open: '"', close: '"' },
		{ open: "'", close: "'" },
	],
	wordPattern: /(-?\d*\.\d\w*)|([^`~!@#%^&*()\-=+[{\]}\\|;:'",.<>/?\s]+)/g,
	indentationRules: {
		increaseIndentPattern:
			/^((?!--).)*((\b(else|function|fn|then|do|repeat|class|begin)\b((?!\b(end|until)\b).)*)|(\{\s*)|(\(\s*)|(\[\s*))$/,
		decreaseIndentPattern: /^\s*((\b(elseif|else|end|until)\b)|(\})|(\))|(\]))/,
	},
	folding: { markers: { start: /^\s*--\s*#?region\b/, end: /^\s*--\s*#?endregion\b/ } },
};

/**
 * The dotted name being typed before the caret.
 * @param textBefore The line up to the caret.
 * @returns The prefix, such as `astral.ui.de`.
 */
export function prefixAt(textBefore: string): string {
	return textBefore.match(/[A-Za-z_][\w.]*$/)?.[0] ?? '';
}

/**
 * Completions for a prefix: keywords and globals at the top level, SDK members after a dot.
 * @param entries The SDK's API entries.
 * @param prefix The prefix being typed.
 * @returns Every candidate; the editor filters and ranks them.
 */
export function candidates(entries: Map<string, ApiEntry>, prefix: string): Candidate[] {
	const cut = prefix.lastIndexOf('.');
	const parent = cut >= 0 ? prefix.slice(0, cut) : '';
	const found: Candidate[] = [];

	if (!parent) {
		for (const word of KEYWORDS) {
			found.push({ path: word, name: word, kind: 'value', detail: 'keyword', doc: '' });
		}

		for (const word of BUILTINS) {
			found.push({ path: word, name: word, kind: 'value', detail: 'global', doc: '' });
		}

		found.push({
			...(entries.get('astral') ?? { kind: 'table', detail: '', doc: '' }),
			path: 'astral',
			name: 'astral',
		});

		return found;
	}

	for (const entry of entries.values()) {
		const name = entry.path.slice(parent.length + 1);

		if (entry.path.startsWith(`${parent}.`) && !name.includes('.')) {
			found.push({ ...entry, name });
		}
	}

	return found;
}
