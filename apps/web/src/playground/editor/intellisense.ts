import {
	snippetCompletion,
	type Completion,
	type CompletionContext,
	type CompletionResult,
} from '@codemirror/autocomplete';
import { StateField, type EditorState } from '@codemirror/state';
import { hoverTooltip, showTooltip, type Tooltip } from '@codemirror/view';

import type { ApiEntry } from '~/playground/engine/tools';

import { FUNCTION_DECLARATION, candidates, prefixAt, type Candidate } from './language';

type Entries = () => Map<string, ApiEntry>;
type Call = { path: string; argument: number };

function params(entry: ApiEntry): string[] {
	const inner = entry.detail.replace(/^\(|\)$/g, '').trim();

	return inner ? inner.split(',').map((name) => name.trim()) : [];
}

function signature(entry: ApiEntry): string {
	return entry.kind === 'function' ? `${entry.path}${entry.detail}` : entry.path;
}

function documented(entry: ApiEntry, label = signature(entry)): HTMLElement {
	const box = document.createElement('div');
	const code = document.createElement('code');

	box.className = 'pg-doc';
	code.textContent = label;
	box.append(code);

	if (entry.doc) {
		const text = document.createElement('p');

		text.textContent = entry.doc;
		box.append(text);
	}

	return box;
}

function snippetText(item: Candidate): string {
	const names = params(item);

	return `${item.name}(${names.map((name) => `\${${name}}`).join(', ')})`;
}

function typeOf(item: Candidate): string {
	if (item.detail === 'keyword') {
		return 'keyword';
	}

	return {
		function: 'function',
		enum: 'enum',
		table: 'namespace',
		value: item.detail === 'global' ? 'variable' : 'constant',
	}[item.kind];
}

// The dotted path under the cursor, cut after the hovered segment: hovering `ui` in `astral.ui.dialog` gives `astral.ui`.
function pathAt(line: string, column: number): { path: string; start: number; end: number } | null {
	for (const match of line.matchAll(/[A-Za-z_][\w.]*/g)) {
		const start = match.index + 1;
		const end = start + match[0].length;

		if (column < start || column > end) {
			continue;
		}

		const segmentEnd = line.slice(column - 1).match(/^\w*/)?.[0].length ?? 0;
		const path = line.slice(start - 1, column - 1 + segmentEnd).replace(/\.$/, '');

		return { path, start, end: column + segmentEnd };
	}

	return null;
}

// Finds the call the caret sits in: the unclosed `(` before it, the path before that, and the argument index.
function callAt(text: string): Call | null {
	let depth = 0;
	let argument = 0;

	for (let index = text.length - 1; index >= 0; index -= 1) {
		const character = text[index];

		if (character === ')' || character === ']' || character === '}') {
			depth += 1;
		} else if (character === '(' || character === '[' || character === '{') {
			if (depth === 0) {
				if (character !== '(') {
					return null;
				}

				const path = text
					.slice(0, index)
					.match(/[A-Za-z_][\w.]*\s*$/)?.[0]
					.trim();

				return path ? { path, argument } : null;
			}

			depth -= 1;
		} else if (character === ',' && depth === 0) {
			argument += 1;
		} else if (
			character === '\n' &&
			depth === 0 &&
			/\b(?:end|then|do)\s*$/.test(text.slice(0, index))
		) {
			return null;
		}
	}

	return null;
}

function completion(item: Candidate): Completion {
	const base = {
		label: item.name,
		type: typeOf(item),
		detail:
			item.detail === 'keyword' || item.detail === 'global'
				? item.detail
				: item.kind === 'function'
					? item.detail
					: undefined,
		info: item.doc ? () => documented(item) : undefined,
	};

	return item.kind === 'function' ? snippetCompletion(snippetText(item), base) : base;
}

function completionSource(entries: Entries) {
	return (context: CompletionContext): CompletionResult | null => {
		const line = context.state.doc.lineAt(context.pos);
		const prefix = prefixAt(line.text.slice(0, context.pos - line.from));

		if (!prefix && !context.explicit) {
			return null;
		}

		const partial = prefix.slice(prefix.lastIndexOf('.') + 1);

		return {
			from: context.pos - partial.length,
			options: candidates(entries(), prefix).map(completion),
			validFor: /^\w*$/,
		};
	};
}

function hover(entries: Entries) {
	return hoverTooltip((view, position) => {
		const line = view.state.doc.lineAt(position);
		const found = pathAt(line.text, position - line.from + 1);
		const entry = found && entries().get(found.path);

		if (!found || !entry) {
			return null;
		}

		return {
			pos: line.from + found.start - 1,
			end: line.from + found.end - 1,
			above: true,
			create: () => ({ dom: documented(entry) }),
		};
	});
}

function signatureTooltip(state: EditorState, entries: Entries): Tooltip | null {
	const selection = state.selection.main;

	if (!selection.empty) {
		return null;
	}

	const first = state.doc.line(Math.max(1, state.doc.lineAt(selection.head).number - 20));
	const call = callAt(state.sliceDoc(first.from, selection.head));
	const entry = call && entries().get(call.path);

	if (!call || !entry || entry.kind !== 'function') {
		return null;
	}

	const names = params(entry);
	const label = `${entry.path}(${names
		.map((name, index) => (index === call.argument ? `[${name}]` : name))
		.join(', ')})`;

	return {
		pos: selection.head,
		above: true,
		strictSide: true,
		create: () => ({ dom: documented(entry, label) }),
	};
}

function signatureHelp(entries: Entries) {
	return StateField.define<Tooltip | null>({
		create: (state) => signatureTooltip(state, entries),
		update: (tooltip, transaction) =>
			transaction.docChanged || transaction.selection
				? signatureTooltip(transaction.state, entries)
				: tooltip,
		provide: (field) => showTooltip.from(field),
	});
}

export function symbols(state: EditorState): { name: string; line: number }[] {
	const found: { name: string; line: number }[] = [];

	for (let number = 1; number <= state.doc.lines; number += 1) {
		const name = FUNCTION_DECLARATION.exec(state.doc.line(number).text)?.[1];

		if (name) {
			found.push({ name, line: number });
		}
	}

	return found;
}

export function intellisense(entries: Entries) {
	return {
		completions: completionSource(entries),
		extensions: [hover(entries), signatureHelp(entries)],
	};
}
