import { StreamLanguage, type StreamParser, type StringStream } from '@codemirror/language';
import { tags, type Tag } from '@lezer/highlight';

import type { ApiEntry } from '~/playground/engine/tools';

const KEYWORDS =
	'and break class continue do else elseif end enum export false fn for function goto if in local new nil not or repeat return switch case default then true until while begin'.split(
		' ',
	);
const BUILTINS =
	'print pairs ipairs type tostring tonumber select setmetatable getmetatable rawget rawset require pcall xpcall error assert next table string math utf8 coroutine self'.split(
		' ',
	);

export type Candidate = ApiEntry & { name: string };

type Frame =
	| { kind: 'long'; token: 'comment' | 'string'; level: number }
	| { kind: 'string'; quote: string }
	| { kind: 'interpolated' }
	| { kind: 'interpolation'; depth: number };

type State = { stack: Frame[] };

const KEYWORD_SET = new Set(KEYWORDS);
const BUILTIN_SET = new Set(BUILTINS);
const ESCAPE = /^\\(?:[abfnrtvz\\"'{}]|x[0-9A-Fa-f]{2}|\d{1,3}|u\{[0-9A-Fa-f]+\})/;

function closeLong(stream: StringStream, state: State, frame: Frame & { kind: 'long' }) {
	const close = `]${'='.repeat(frame.level)}]`;
	const rest = stream.string.slice(stream.pos);
	const at = rest.indexOf(close);

	if (at < 0) {
		stream.skipToEnd();
	} else {
		stream.pos += at + close.length;
		state.stack.pop();
	}

	return frame.token;
}

function quoted(stream: StringStream, state: State, quote: string) {
	if (stream.match(ESCAPE)) {
		return 'escape';
	}

	if (stream.eat('\\')) {
		stream.next();
		return 'invalid';
	}

	while (!stream.eol()) {
		const next = stream.peek();

		if (next === quote) {
			stream.next();
			state.stack.pop();
			return 'string';
		}

		if (next === '\\') {
			return 'string';
		}

		stream.next();
	}

	state.stack.pop();
	return 'string';
}

function interpolated(stream: StringStream, state: State) {
	if (stream.match(ESCAPE)) {
		return 'escape';
	}

	if (stream.eat('{')) {
		state.stack.push({ kind: 'interpolation', depth: 0 });
		return 'interpolation';
	}

	if (stream.eat('"')) {
		state.stack.pop();
		return 'string';
	}

	while (!stream.eol() && !['{', '"', '\\'].includes(stream.peek() ?? '')) {
		stream.next();
	}

	if (stream.eol()) {
		state.stack.pop();
	}

	return 'string';
}

function word(stream: StringStream) {
	const name = stream.current();
	const called = /^\s*\(/.test(stream.string.slice(stream.pos));

	if (name === 'astral') {
		return 'namespace';
	}

	if (KEYWORD_SET.has(name)) {
		return 'keyword';
	}

	if (BUILTIN_SET.has(name)) {
		return 'builtin';
	}

	if (/^[A-Z]/.test(name)) {
		return 'type';
	}

	return called ? 'function' : 'variable';
}

function root(stream: StringStream, state: State, frame: Frame | undefined) {
	if (stream.eatSpace()) {
		return null;
	}

	const long = stream.match(/^--\[(=*)\[/) as RegExpMatchArray | null;

	if (long) {
		state.stack.push({ kind: 'long', token: 'comment', level: long[1].length });
		return 'comment';
	}

	if (stream.match(/^--.*/)) {
		return 'comment';
	}

	const longString = stream.match(/^\[(=*)\[/) as RegExpMatchArray | null;

	if (longString) {
		state.stack.push({ kind: 'long', token: 'string', level: longString[1].length });
		return 'string';
	}

	if (stream.match('$"')) {
		state.stack.push({ kind: 'interpolated' });
		return 'string';
	}

	const quote = stream.match(/^["']/) as RegExpMatchArray | null;

	if (quote) {
		state.stack.push({ kind: 'string', quote: quote[0] });
		return 'string';
	}

	if (stream.match(/^0[xX][\da-fA-F_]+/) || stream.match(/^0[bB][01_]+/)) {
		return 'number';
	}

	if (stream.match(/^\d[\d_]*(?:\.\d+)?(?:[eE][-+]?\d+)?/)) {
		return 'number';
	}

	if (stream.match(/^\|[\w,\s]*\|\s*->/)) {
		return 'operator';
	}

	if (stream.match(/^[A-Za-z_]\w*/)) {
		return word(stream);
	}

	if (frame?.kind === 'interpolation') {
		if (stream.eat('{')) {
			frame.depth += 1;
			return 'bracket';
		}

		if (stream.eat('}')) {
			if (frame.depth === 0) {
				state.stack.pop();
				return 'interpolation';
			}

			frame.depth -= 1;
			return 'bracket';
		}
	}

	if (stream.match(/^[{}()[\]]/)) {
		return 'bracket';
	}

	if (stream.match(/^[;,]/)) {
		return 'punctuation';
	}

	if (stream.match(/^[=><!~?:&|+\-*/^%#.]+/)) {
		return 'operator';
	}

	stream.next();
	return null;
}

const TOKEN_TAGS: Record<string, Tag> = {
	namespace: tags.namespace,
	builtin: tags.standard(tags.variableName),
	function: tags.function(tags.variableName),
	type: tags.typeName,
	escape: tags.escape,
	interpolation: tags.special(tags.brace),
	invalid: tags.invalid,
};

const parser: StreamParser<State> = {
	name: 'pluto',
	startState: () => ({ stack: [] }),
	copyState: (state) => ({ stack: state.stack.map((frame) => ({ ...frame })) }),
	token(stream, state) {
		const frame = state.stack.at(-1);

		if (frame?.kind === 'long') {
			return closeLong(stream, state, frame);
		}

		if (frame?.kind === 'string') {
			return quoted(stream, state, frame.quote);
		}

		if (frame?.kind === 'interpolated') {
			return interpolated(stream, state);
		}

		return root(stream, state, frame);
	},
	tokenTable: TOKEN_TAGS,
	languageData: {
		commentTokens: { line: '--', block: { open: '--[[', close: ']]' } },
		closeBrackets: { brackets: ['(', '[', '{', '"', "'"] },
		indentOnInput: /^\s*(?:elseif|else|end|until|\}|\)|\])$/,
	},
};

export const pluto = StreamLanguage.define(parser);

export const INCREASE_INDENT =
	/^((?!--).)*((\b(else|function|fn|then|do|repeat|class|begin)\b((?!\b(end|until)\b).)*)|(\{\s*)|(\(\s*)|(\[\s*))$/;
export const DECREASE_INDENT = /^\s*((\b(elseif|else|end|until)\b)|(\})|(\))|(\]))/;
export const FUNCTION_DECLARATION = /^\s*(?:local\s+)?(?:fn|function)\s+([A-Za-z_][\w.:]*)\s*\(/;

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
