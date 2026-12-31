import {
	snippetCompletion,
	type Completion,
	type CompletionContext,
	type CompletionResult,
} from '@codemirror/autocomplete';
import { StateEffect, StateField, type EditorState } from '@codemirror/state';
import {
	hoverTooltip,
	showTooltip,
	ViewPlugin,
	type EditorView,
	type Tooltip,
	type ViewUpdate,
} from '@codemirror/view';

import type { ApiEntry } from '~/studio/engine/tools';

import { mediaCompletions } from './media-paths';
import { completionsAt, signatureAt, type Signature, type Suggestion } from './language-server';
import { FUNCTION_DECLARATION } from './language';

type Entries = () => Map<string, ApiEntry>;

const SIGNATURE_DELAY = 60;

function signature(entry: ApiEntry): string {
	return entry.kind === 'function' ? `${entry.path}${entry.detail}` : entry.path;
}

function documented(label: string, doc: string): HTMLElement {
	const box = document.createElement('div');
	const code = document.createElement('code');

	box.className = 'pg-doc';
	code.textContent = label;
	box.append(code);

	if (doc) {
		const text = document.createElement('p');

		text.textContent = doc;
		box.append(text);
	}

	return box;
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

function completion(item: Suggestion): Completion {
	const base = {
		label: item.label,
		type: item.type,
		detail: item.detail || undefined,
		info: item.documentation ? () => documented(item.label, item.documentation) : undefined,
	};

	return item.detail.startsWith('(')
		? snippetCompletion(`${item.label}(\${})`, { ...base, detail: item.detail })
		: base;
}

function completionSource(context: CompletionContext): CompletionResult | null {
	const word = context.matchBefore(/\w*/);
	const before = context.state.sliceDoc(Math.max(0, context.pos - 1), context.pos);

	if (!context.view || (!context.explicit && !/[\w.:"'/-]/.test(before))) {
		return null;
	}

	const options = completionsAt(context.view, context.pos).map(completion);
	const media = mediaCompletions(context);

	if (media && (options.length === 0 || media.from !== word?.from)) {
		return media;
	}

	options.push(...(media?.options ?? []));

	return options.length > 0
		? { from: word?.from ?? context.pos, options, validFor: /^\w*$/ }
		: null;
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
			create: () => ({ dom: documented(signature(entry), entry.doc) }),
		};
	});
}

function signatureLabel(call: Signature): string {
	const names = call.parameters.map((name, index) =>
		index === call.active ? `[${name}]` : name,
	);

	return `${call.label.slice(0, call.label.indexOf('('))}(${names.join(', ')})`;
}

function signatureTooltip(view: EditorView): Tooltip | null {
	const selection = view.state.selection.main;
	const call = selection.empty ? signatureAt(view, selection.head) : undefined;

	if (!call) {
		return null;
	}

	return {
		pos: selection.head,
		above: true,
		strictSide: true,
		create: () => ({ dom: documented(signatureLabel(call), call.documentation) }),
	};
}

const showSignature = StateEffect.define<Tooltip | null>();

const signatureField = StateField.define<Tooltip | null>({
	create: () => null,
	update(tooltip, transaction) {
		const shown = transaction.effects.find((effect) => effect.is(showSignature));

		if (shown) {
			return shown.value;
		}

		return tooltip && transaction.docChanged
			? { ...tooltip, pos: transaction.changes.mapPos(tooltip.pos) }
			: tooltip;
	},
	provide: (field) => showTooltip.from(field),
});

const signatureHelp = ViewPlugin.fromClass(
	class {
		private pending: number | undefined;

		constructor(private readonly view: EditorView) {}

		update(update: ViewUpdate) {
			if (!update.docChanged && !update.selectionSet) {
				return;
			}

			window.clearTimeout(this.pending);
			this.pending = window.setTimeout(() => this.refresh(), SIGNATURE_DELAY);
		}

		destroy() {
			window.clearTimeout(this.pending);
		}

		private refresh() {
			const tooltip = signatureTooltip(this.view);

			if (tooltip || this.view.state.field(signatureField)) {
				this.view.dispatch({ effects: showSignature.of(tooltip) });
			}
		}
	},
);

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
		completions: completionSource,
		extensions: [hover(entries), signatureField, signatureHelp],
	};
}
