import type { Extension, Text } from '@codemirror/state';
import { StateEffect, StateField } from '@codemirror/state';
import {
	Decoration,
	type DecorationSet,
	EditorView,
	ViewPlugin,
	type ViewUpdate,
	WidgetType,
	keymap,
} from '@codemirror/view';

import type { JsonObject, JsonValue } from '~/json';
import { languageServer, type LspMessage } from '~/studio/engine/tools';

const FOLDER = 'file:///studio/editor-';
const FILE = '/main.lua';

type Position = { line: number; character: number };
type Range = { start: Position; end: Position };
type Location = { uri: string; range: Range };
type Hint = { position: Position; label: string; paddingLeft?: boolean; paddingRight?: boolean };
type TextEdit = { range: Range; newText: string };

export type Suggestion = { label: string; type: string; detail: string; documentation: string };
export type Signature = {
	label: string;
	documentation: string;
	parameters: string[];
	active: number;
};

const COMPLETION_TYPES: Record<number, string> = {
	2: 'method',
	3: 'function',
	5: 'property',
	6: 'variable',
	7: 'class',
	9: 'namespace',
	12: 'constant',
	13: 'enum',
	14: 'keyword',
};

type Document = { uri: string; version: number };

let nextId = 1;
let nextEditor = 1;
let initialized = false;
const documents = new WeakMap<EditorView, Document>();

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isPosition(value: JsonValue | undefined): value is Position {
	return isObject(value) && typeof value.line === 'number' && typeof value.character === 'number';
}

function isRange(value: JsonValue | undefined): value is Range {
	return isObject(value) && isPosition(value.start) && isPosition(value.end);
}

function isLocation(value: JsonValue | undefined): value is Location {
	return isObject(value) && typeof value.uri === 'string' && isRange(value.range);
}

function isHint(value: JsonValue | undefined): value is Hint {
	return isObject(value) && isPosition(value.position) && typeof value.label === 'string';
}

function isTextEdit(value: JsonValue | undefined): value is TextEdit {
	return isObject(value) && isRange(value.range) && typeof value.newText === 'string';
}

function send(method: string, params: JsonObject): void {
	languageServer({ jsonrpc: '2.0', method, params });
}

function request(method: string, params: JsonObject): JsonValue | undefined {
	const id = nextId++;
	const replies: LspMessage[] = languageServer({ jsonrpc: '2.0', id, method, params });

	return replies.find((reply) => reply.id === id)?.result;
}

function positionAt(doc: Text, offset: number): Position {
	const line = doc.lineAt(offset);

	return { line: line.number - 1, character: offset - line.from };
}

function offsetOf(doc: Text, position: Position): number {
	const line = doc.line(Math.min(Math.max(position.line + 1, 1), doc.lines));

	return Math.min(line.from + position.character, line.to);
}

function uriOf(view: EditorView): string {
	return documents.get(view)?.uri ?? '';
}

function opened(view: EditorView): void {
	if (!initialized) {
		request('initialize', { capabilities: {} });
		initialized = true;
	}

	const document: Document = { uri: `${FOLDER}${nextEditor++}${FILE}`, version: 1 };

	documents.set(view, document);
	send('textDocument/didOpen', {
		textDocument: {
			uri: document.uri,
			languageId: 'lua',
			version: document.version,
			text: view.state.doc.toString(),
		},
	});
}

function changed(view: EditorView): void {
	const document = documents.get(view);

	if (!document) {
		return;
	}

	document.version += 1;
	send('textDocument/didChange', {
		textDocument: { uri: document.uri, version: document.version },
		contentChanges: [{ text: view.state.doc.toString() }],
	});
}

function closed(view: EditorView): void {
	const uri = uriOf(view);

	documents.delete(view);
	send('textDocument/didClose', { textDocument: { uri } });
}

function at(view: EditorView, offset = view.state.selection.main.head): JsonObject {
	return { textDocument: { uri: uriOf(view) }, position: positionAt(view.state.doc, offset) };
}

function textOf(value: JsonValue | undefined): string {
	return typeof value === 'string' ? value : '';
}

/**
 * What the language server offers at a place in the text.
 * @param view The editor.
 * @param offset The place.
 * @returns The suggestions.
 */
export function completionsAt(view: EditorView, offset: number): Suggestion[] {
	const result = request('textDocument/completion', at(view, offset));

	return (Array.isArray(result) ? result : []).filter(isObject).map((item) => ({
		label: textOf(item.label),
		type: COMPLETION_TYPES[Number(item.kind)] ?? 'text',
		detail: textOf(item.detail),
		documentation: textOf(item.documentation),
	}));
}

/**
 * The function whose arguments are being written at a place in the text.
 * @param view The editor.
 * @param offset The place.
 * @returns Its parameters and which one is being written.
 */
export function signatureAt(view: EditorView, offset: number): Signature | undefined {
	const result = request('textDocument/signatureHelp', at(view, offset));

	if (!isObject(result) || !Array.isArray(result.signatures)) {
		return undefined;
	}

	const [found] = result.signatures;

	if (!isObject(found) || !Array.isArray(found.parameters)) {
		return undefined;
	}

	return {
		label: textOf(found.label),
		documentation: isObject(found.documentation) ? textOf(found.documentation.value) : '',
		parameters: found.parameters.filter(isObject).map((parameter) => textOf(parameter.label)),
		active: Number(result.activeParameter ?? 0),
	};
}

function locations(view: EditorView, result: JsonValue | undefined): Location[] {
	const listed = Array.isArray(result) ? result : [result];

	return listed.filter(isLocation).filter((location) => location.uri === uriOf(view));
}

function goToDefinition(view: EditorView, offset?: number): boolean {
	const [target] = locations(view, request('textDocument/definition', at(view, offset)));

	if (!target) {
		return false;
	}

	const anchor = offsetOf(view.state.doc, target.range.start);

	view.dispatch({ selection: { anchor }, scrollIntoView: true });
	view.focus();

	return true;
}

const showReferences = StateEffect.define<Range[]>();
const referenceMark = Decoration.mark({ class: 'cm-lsp-reference' });

const referencesField = StateField.define<DecorationSet>({
	create: () => Decoration.none,
	update(marks, transaction) {
		const shown = transaction.effects.find((effect) => effect.is(showReferences));

		if (shown) {
			return Decoration.set(
				shown.value
					.map((range) =>
						referenceMark.range(
							offsetOf(transaction.state.doc, range.start),
							offsetOf(transaction.state.doc, range.end),
						),
					)
					.filter((mark) => mark.from < mark.to),
				true,
			);
		}

		return transaction.docChanged || transaction.selection ? Decoration.none : marks;
	},
	provide: (field) => EditorView.decorations.from(field),
});

function findReferences(view: EditorView): boolean {
	const found = locations(
		view,
		request('textDocument/references', {
			...at(view),
			context: { includeDeclaration: true },
		}),
	);

	view.dispatch({ effects: showReferences.of(found.map((location) => location.range)) });

	return found.length > 0;
}

function rename(view: EditorView): boolean {
	const prepared = request('textDocument/prepareRename', at(view));

	if (!isRange(prepared)) {
		return false;
	}

	const doc = view.state.doc;
	const current = doc.sliceString(offsetOf(doc, prepared.start), offsetOf(doc, prepared.end));
	const name = window.prompt('Rename to', current)?.trim();

	if (!name || name === current) {
		return true;
	}

	const result = request('textDocument/rename', { ...at(view), newName: name });
	const changes =
		isObject(result) && isObject(result.changes) ? result.changes[uriOf(view)] : undefined;
	const edits = Array.isArray(changes) ? changes.filter(isTextEdit) : [];

	view.dispatch({
		changes: edits.map((edit) => ({
			from: offsetOf(doc, edit.range.start),
			to: offsetOf(doc, edit.range.end),
			insert: edit.newText,
		})),
	});

	return true;
}

class HintWidget extends WidgetType {
	constructor(private readonly hint: Hint) {
		super();
	}

	eq(other: HintWidget): boolean {
		return other.hint.label === this.hint.label;
	}

	toDOM(): HTMLElement {
		const label = document.createElement('span');

		label.className = 'cm-lsp-hint';
		label.textContent = `${this.hint.paddingLeft ? ' ' : ''}${this.hint.label}${this.hint.paddingRight ? ' ' : ''}`;

		return label;
	}
}

function hintsOf(view: EditorView): DecorationSet {
	const doc = view.state.doc;
	const result = request('textDocument/inlayHint', {
		textDocument: { uri: uriOf(view) },
		range: { start: positionAt(doc, 0), end: positionAt(doc, doc.length) },
	});
	const hints = Array.isArray(result) ? result.filter(isHint) : [];

	return Decoration.set(
		hints.map((hint) =>
			Decoration.widget({ widget: new HintWidget(hint), side: 1 }).range(
				offsetOf(doc, hint.position),
			),
		),
		true,
	);
}

const sync = ViewPlugin.fromClass(
	class {
		hints: DecorationSet;

		constructor(private readonly view: EditorView) {
			opened(view);
			this.hints = hintsOf(view);
		}

		update(update: ViewUpdate) {
			if (update.docChanged) {
				changed(update.view);
				this.hints = hintsOf(update.view);
			}
		}

		destroy() {
			closed(this.view);
		}
	},
	{ decorations: (plugin) => plugin.hints },
);

const definitionClick = EditorView.domEventHandlers({
	mousedown(event, view) {
		if (!(event.metaKey || event.ctrlKey)) {
			return false;
		}

		const offset = view.posAtCoords({ x: event.clientX, y: event.clientY });

		return offset !== null && goToDefinition(view, offset);
	},
});

/**
 * Go to definition (F12 or Mod-click), find references (Shift-F12), rename (F2) and inline hints, answered by astral's language server in the studio's wasm.
 * @returns The editor extensions.
 */
export function languageServerFeatures(): Extension[] {
	return [
		sync,
		referencesField,
		definitionClick,
		keymap.of([
			{ key: 'F12', run: (view) => goToDefinition(view) },
			{ key: 'Shift-F12', run: findReferences },
			{ key: 'F2', run: rename },
		]),
	];
}
