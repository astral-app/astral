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

import { highlight } from '~/studio/engine/tools';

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

function decoratedOr(before: DecorationSet, view: EditorView): DecorationSet {
	try {
		return decorate(view);
	} catch (error) {
		console.error('Failed to highlight the open file:', error);

		return before;
	}
}

const highlighter = ViewPlugin.fromClass(
	class {
		decorations: DecorationSet;

		constructor(view: EditorView) {
			this.decorations = decoratedOr(Decoration.none, view);
		}

		update(update: ViewUpdate) {
			if (update.docChanged) {
				this.decorations = decoratedOr(this.decorations.map(update.changes), update.view);
			}
		}
	},
	{ decorations: (plugin) => plugin.decorations },
);

export const pluto = [EditorState.languageData.of(() => [LANGUAGE_DATA]), highlighter];

export const INCREASE_INDENT =
	/^((?!--).)*((\b(else|function|fn|then|do|repeat|class|begin)\b((?!\b(end|until)\b).)*)|(\{\s*)|(\(\s*)|(\[\s*))$/;
export const DECREASE_INDENT =
	/^\s*((\b(elseif|else|end|until)\b)|(case\b.*\bthen\b)|(\})|(\))|(\]))/;
export const FUNCTION_DECLARATION = /^\s*(?:local\s+)?(?:fn|function)\s+([A-Za-z_][\w.:]*)\s*\(/;
