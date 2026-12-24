import {
	Decoration,
	ViewPlugin,
	type DecorationSet,
	type EditorView,
	type ViewUpdate,
} from '@codemirror/view';
import { EditorState, RangeSetBuilder } from '@codemirror/state';
import { highlightingFor } from '@codemirror/language';
import { tags, type Tag } from '@lezer/highlight';

import { highlight, type ApiEntry } from '~/studio/engine/tools';

const KEYWORDS =
	'and break class continue defer do else elseif end enum export false fn for function goto if in is local match new nil not or record repeat return switch case default then true try until while begin'.split(
		' ',
	);
const BUILTINS =
	'print pairs ipairs type tostring tonumber select setmetatable getmetatable rawget rawset require pcall xpcall error assert next table string math utf8 coroutine self'.split(
		' ',
	);

export type Candidate = ApiEntry & { name: string };

const CAPTURE_TAGS: Record<string, Tag> = {
	keyword: tags.keyword,
	string: tags.string,
	'string.escape': tags.escape,
	'punctuation.special': tags.special(tags.brace),
	'punctuation.bracket': tags.bracket,
	'punctuation.delimiter': tags.punctuation,
	number: tags.number,
	boolean: tags.keyword,
	'constant.builtin': tags.keyword,
	constant: tags.constant(tags.variableName),
	module: tags.namespace,
	'module.builtin': tags.standard(tags.variableName),
	'variable.builtin': tags.standard(tags.variableName),
	'function.builtin': tags.standard(tags.variableName),
	type: tags.typeName,
	function: tags.function(tags.variableName),
	variable: tags.variableName,
	property: tags.propertyName,
	operator: tags.operator,
	comment: tags.comment,
	label: tags.labelName,
	attribute: tags.attributeName,
};

const LANGUAGE_DATA = {
	commentTokens: { line: '--', block: { open: '--[[', close: ']]' } },
	closeBrackets: { brackets: ['(', '[', '{', '"', "'"] },
	indentOnInput: /^\s*(?:elseif|else|end|until|case\b.*\bthen|\}|\)|\])$/,
};

function tagOf(capture: string): Tag | undefined {
	for (let name = capture; name; name = name.slice(0, Math.max(name.lastIndexOf('.'), 0))) {
		const tag = CAPTURE_TAGS[name];

		if (tag) {
			return tag;
		}
	}

	return undefined;
}

function decorate(view: EditorView): DecorationSet {
	const builder = new RangeSetBuilder<Decoration>();

	for (const [from, to, capture] of highlight(view.state.doc.toString())) {
		const tag = tagOf(capture);
		const className = tag && highlightingFor(view.state, [tag]);

		if (className) {
			builder.add(from, to, Decoration.mark({ class: className }));
		}
	}

	return builder.finish();
}

const highlighter = ViewPlugin.fromClass(
	class {
		decorations: DecorationSet;

		constructor(view: EditorView) {
			this.decorations = decorate(view);
		}

		update(update: ViewUpdate) {
			if (update.docChanged) {
				this.decorations = decorate(update.view);
			}
		}
	},
	{ decorations: (plugin) => plugin.decorations },
);

export const pluto = [EditorState.languageData.of(() => [LANGUAGE_DATA]), highlighter];

export const INCREASE_INDENT =
	/^((?!--).)*((\b(else|function|fn|then|do|repeat|class|begin)\b((?!\b(end|until)\b).)*)|(\{\s*)|(\(\s*)|(\[\s*))$/;
export const DECREASE_INDENT = /^\s*((\b(elseif|else|end|until)\b)|(case\b.*\bthen\b)|(\})|(\))|(\]))/;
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
