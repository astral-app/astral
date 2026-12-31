import type { Extension, Text } from '@codemirror/state';
import { foldService } from '@codemirror/language';
import { Facet, Prec, StateEffect, StateField } from '@codemirror/state';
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
import { marksOf } from '~/studio/engine/checker';
import { filesBeside, type Marks } from '~/studio/engine/checking';
import { onEngineReplaced } from '~/studio/engine/engine';
import { languageServer, type LspMessage } from '~/studio/engine/tools';
import { MAIN_FILE, type PluginFiles } from '~/studio/workspace/plugin-files';

import {
	isRange,
	isTextEdit,
	reshapesIn,
	type Position,
	type Range,
	type Reshape,
	type TextEdit,
} from './reshape';

const FOLDER = 'file:///studio/editor-';
const openFile = Facet.define<string, string>({ combine: ([path]) => path ?? MAIN_FILE });

type Location = { uri: string; range: Range };
type Hint = { position: Position; label: string; paddingLeft?: boolean; paddingRight?: boolean };
type Fold = { startLine: number; endLine: number };

export type Suggestion = { label: string; type: string; detail: string; documentation: string };
export type Signature = {
	label: string;
	documentation: string;
	parameters: string[];
	active: number;
};

/** Texts for a search pattern, each checked with the matcher that addons run on. */
export type PatternExamples = {
	from: number;
	to: number;
	catches: string[];
	misses: string[];
	note: string;
};

export type Found = { name: string; detail: string; range: Range };
export type FunctionCalls = { name: string; incoming: Found[]; outgoing: Found[] };

const HIGHLIGHT_DELAY = 120;
const MARKS_DELAY = 200;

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

type Document = {
	folder: string;
	uri: string;
	version: number;
	/** The plugin's other files. */
	files: PluginFiles;
};

let nextId = 1;
let nextEditor = 1;
let initialized = false;
const documents = new Map<EditorView, Document>();

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isPosition(value: JsonValue | undefined): value is Position {
	return isObject(value) && typeof value.line === 'number' && typeof value.character === 'number';
}

function isLocation(value: JsonValue | undefined): value is Location {
	return isObject(value) && typeof value.uri === 'string' && isRange(value.range);
}

function isHint(value: JsonValue | undefined): value is Hint {
	return isObject(value) && isPosition(value.position) && typeof value.label === 'string';
}

function isFold(value: JsonValue | undefined): value is Fold {
	return (
		isObject(value) && typeof value.startLine === 'number' && typeof value.endLine === 'number'
	);
}

function ask(message: Omit<LspMessage, 'jsonrpc'>): LspMessage[] {
	try {
		return languageServer({ jsonrpc: '2.0', ...message });
	} catch (error) {
		console.error(`Failed to ask the language server ${message.method}:`, error);

		return [];
	}
}

function send(method: string, params: JsonObject): void {
	ask({ method, params });
}

function request(method: string, params: JsonObject): JsonValue | undefined {
	const id = nextId++;

	return ask({ id, method, params }).find((reply) => reply.id === id)?.result;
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

function initialize(): void {
	initialized = true;
	request('initialize', {
		capabilities: {
			textDocument: { codeAction: { disabledSupport: true } },
			workspace: { workspaceEdit: { resourceOperations: ['create'] } },
		},
		initializationOptions: { publishDiagnostics: false, renamesNewNames: true },
	});
}

function openText(uri: string, version: number, text: string): void {
	send('textDocument/didOpen', { textDocument: { uri, languageId: 'lua', version, text } });
}

function closeText(uri: string): void {
	send('textDocument/didClose', { textDocument: { uri } });
}

function textsBeside({ folder, files }: Document): Map<string, string> {
	return filesBeside(folder, files);
}

function openDocument(view: EditorView, document: Document): void {
	for (const [uri, text] of textsBeside(document)) {
		openText(uri, 1, text);
	}

	openText(document.uri, document.version, view.state.doc.toString());
}

/**
 * Tells the language server about the other files of the plugin, so that it knows their types.
 * @param view The editor of one file.
 * @param files Every file of the plugin.
 */
export function openBeside(view: EditorView, files: PluginFiles): void {
	const document = documents.get(view);

	if (!document) {
		return;
	}

	const before = textsBeside(document);

	const { [view.state.facet(openFile)]: _open, ...others } = files;

	document.files = others;

	const after = textsBeside(document);

	for (const [uri, text] of after) {
		if (before.get(uri) !== text) {
			openText(uri, 1, text);
		}
	}

	for (const uri of before.keys()) {
		if (!after.has(uri)) {
			closeText(uri);
		}
	}
}

function reopenDocuments(): void {
	initialize();

	for (const [view, document] of documents) {
		openDocument(view, document);
	}
}

function opened(view: EditorView): void {
	if (!initialized) {
		initialize();
		onEngineReplaced(reopenDocuments);
	}

	const folder = `${FOLDER}${nextEditor++}/`;
	const document: Document = {
		folder,
		uri: `${folder}${view.state.facet(openFile)}`,
		version: 1,
		files: {},
	};

	documents.set(view, document);
	openDocument(view, document);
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
	const document = documents.get(view);

	documents.delete(view);

	if (document) {
		[...textsBeside(document).keys(), document.uri].forEach(closeText);
	}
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

function textsOf(value: JsonValue | undefined): string[] {
	return Array.isArray(value) ? value.map(textOf) : [];
}

/**
 * What the search pattern at a place in the text catches and what it just misses.
 * @param view The editor.
 * @param offset The place.
 * @returns The texts, if a pattern is there.
 */
export function patternAt(view: EditorView, offset: number): PatternExamples | undefined {
	const result = request('astral/pattern', at(view, offset));

	if (!isObject(result) || !isRange(result.range)) {
		return undefined;
	}

	const { doc } = view.state;

	return {
		from: offsetOf(doc, result.range.start),
		to: offsetOf(doc, result.range.end),
		catches: textsOf(result.catches),
		misses: textsOf(result.misses),
		note: textOf(result.note),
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

/**
 * Whether the editor holds Lua, which the language server reads.
 * @param view The editor.
 * @returns Whether it does.
 */
export function isLua(view: EditorView): boolean {
	return documents.has(view);
}

function applyEdits(view: EditorView, edits: TextEdit[]): void {
	const { doc } = view.state;

	view.dispatch({
		changes: edits.map((edit) => ({
			from: offsetOf(doc, edit.range.start),
			to: offsetOf(doc, edit.range.end),
			insert: edit.newText,
		})),
	});
}

function editsIn(view: EditorView, result: JsonValue | undefined): TextEdit[] {
	const changes =
		isObject(result) && isObject(result.changes) ? result.changes[uriOf(view)] : undefined;

	return Array.isArray(changes) ? changes.filter(isTextEdit) : [];
}

/**
 * Fixes a problem the way the language server suggests.
 * @param view The editor.
 * @param problem The marked text and its message.
 * @param title The fix's name.
 */
export function applyFix(
	view: EditorView,
	problem: { from: number; to: number; message: string },
	title: string,
): void {
	const { doc } = view.state;
	const result = request('textDocument/codeAction', {
		textDocument: { uri: uriOf(view) },
		range: { start: positionAt(doc, problem.from), end: positionAt(doc, problem.to) },
		context: { diagnostics: [] },
	});
	const isAbout = (found: JsonValue) => isObject(found) && found.message === problem.message;
	const fix = (Array.isArray(result) ? result : [])
		.filter(isObject)
		.find(
			({ title: name, diagnostics }) =>
				name === title && Array.isArray(diagnostics) && diagnostics.some(isAbout),
		);

	applyEdits(view, editsIn(view, fix?.edit));
}

/**
 * How the language server can change the shape of the selected code.
 * @param view The editor.
 * @returns Each change, with the reason when it can't be made here.
 */
export function reshapesAt(view: EditorView): Reshape[] {
	const document = documents.get(view);

	if (!document) {
		return [];
	}

	const { doc, selection } = view.state;
	const result = request('textDocument/codeAction', {
		textDocument: { uri: document.uri },
		range: {
			start: positionAt(doc, selection.main.from),
			end: positionAt(doc, selection.main.to),
		},
		context: { diagnostics: [], only: ['refactor'] },
	});

	return reshapesIn(result, document.folder, {
		...document.files,
		[view.state.facet(openFile)]: doc.toString(),
	});
}

/**
 * Changes the shape of the code, then asks for a better name when the change made one up.
 * @param view The editor.
 * @param reshape The change.
 * @param changeFiles Takes the new texts when more files than the open one change.
 */
export function applyReshape(
	view: EditorView,
	reshape: Reshape,
	changeFiles: (files: PluginFiles, label: string) => void,
): void {
	const { [view.state.facet(openFile)]: text, ...others } = reshape.files;

	if (Object.keys(others).length > 0) {
		changeFiles(reshape.files, reshape.title);

		return;
	}

	if (text === undefined) {
		return;
	}

	view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });

	if (reshape.name) {
		view.dispatch({
			selection: { anchor: offsetOf(view.state.doc, reshape.name) },
			scrollIntoView: true,
		});
		rename(view);
	}
}

/**
 * Moves the cursor to a place in the file.
 * @param view The editor.
 * @param range The place.
 */
export function revealRange(view: EditorView, range: Range): void {
	const anchor = offsetOf(view.state.doc, range.start);

	view.dispatch({
		selection: { anchor },
		effects: EditorView.scrollIntoView(anchor, { y: 'center' }),
	});
	view.focus();
}

/**
 * The functions, classes and locals of the open file whose name has the given letters in order.
 * @param view The editor.
 * @param query The letters.
 * @returns What was found, in the order of the file.
 */
export function symbolsNamed(view: EditorView, query: string): Found[] {
	const result = request('workspace/symbol', { query });

	return (Array.isArray(result) ? result : []).filter(isObject).flatMap((symbol) =>
		isLocation(symbol.location) && symbol.location.uri === uriOf(view)
			? [
					{
						name: textOf(symbol.name),
						detail: symbol.containerName ? `${textOf(symbol.containerName)}, ` : '',
						range: symbol.location.range,
					},
				]
			: [],
	);
}

function calls(direction: 'incoming' | 'outgoing', item: JsonObject): Found[] {
	const result = request(`callHierarchy/${direction}Calls`, { item });

	return (Array.isArray(result) ? result : []).filter(isObject).flatMap((call) => {
		const other = direction === 'incoming' ? call.from : call.to;
		const [first] = Array.isArray(call.fromRanges) ? call.fromRanges : [];

		return isObject(other) && isRange(first)
			? [{ name: textOf(other.name), detail: '', range: first }]
			: [];
	});
}

/**
 * Who calls the function at the cursor, and what it calls.
 * @param view The editor.
 * @returns The calls, each at the first place that makes it.
 */
export function callsAt(view: EditorView): FunctionCalls | undefined {
	const result = request('textDocument/prepareCallHierarchy', at(view));
	const [item] = Array.isArray(result) ? result : [];

	return isObject(item)
		? {
				name: textOf(item.name),
				incoming: calls('incoming', item),
				outgoing: calls('outgoing', item),
			}
		: undefined;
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

	applyEdits(view, editsIn(view, result));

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

type Shown = { hints: DecorationSet; folds: { from: number; to: number }[] };

const NOTHING: Shown = { hints: Decoration.none, folds: [] };
const showMarks = StateEffect.define<Shown>();

function shownIn(doc: Text, { hints, folds }: Marks): Shown {
	const lines = Array.isArray(folds) ? folds.filter(isFold) : [];
	const widgets = (Array.isArray(hints) ? hints : []).filter(isHint);

	return {
		hints: Decoration.set(
			widgets.map((hint) =>
				Decoration.widget({ widget: new HintWidget(hint), side: 1 }).range(
					offsetOf(doc, hint.position),
				),
			),
			true,
		),
		folds: lines
			.filter((fold) => fold.endLine < doc.lines)
			.map((fold) => ({
				from: doc.line(fold.startLine + 1).to,
				to: doc.line(fold.endLine + 1).to,
			})),
	};
}

const marksField = StateField.define<Shown>({
	create: () => NOTHING,
	update(shown, transaction) {
		const next = transaction.effects.find((effect) => effect.is(showMarks));

		if (next) {
			return next.value;
		}

		return transaction.docChanged
			? {
					hints: shown.hints.map(transaction.changes),
					folds: shown.folds.map(({ from, to }) => ({
						from: transaction.changes.mapPos(from),
						to: transaction.changes.mapPos(to),
					})),
				}
			: shown;
	},
	provide: (field) => EditorView.decorations.from(field, (shown) => shown.hints),
});

const folding = foldService.of((state, _, lineEnd) => {
	const fold = state.field(marksField).folds.find(({ from }) => from === lineEnd);

	return fold && fold.to > fold.from ? fold : null;
});

const highlightUses = ViewPlugin.fromClass(
	class {
		private pending: number | undefined;

		constructor(private readonly view: EditorView) {}

		update(update: ViewUpdate) {
			if (!update.docChanged && !update.selectionSet) {
				return;
			}

			window.clearTimeout(this.pending);
			this.pending = window.setTimeout(() => this.refresh(), HIGHLIGHT_DELAY);
		}

		destroy() {
			window.clearTimeout(this.pending);
		}

		private refresh() {
			const { view } = this;
			const result = view.state.selection.main.empty
				? request('textDocument/documentHighlight', at(view))
				: [];
			const ranges = (Array.isArray(result) ? result : [])
				.filter(isObject)
				.map((highlight) => highlight.range)
				.filter(isRange);

			if (ranges.length > 0) {
				view.dispatch({ effects: showReferences.of(ranges) });
			}
		}
	},
);

const sync = ViewPlugin.fromClass(
	class {
		private pending: number | undefined;

		constructor(private readonly view: EditorView) {
			opened(view);
			void this.readMarks();
		}

		update(update: ViewUpdate) {
			if (update.docChanged) {
				changed(update.view);
				window.clearTimeout(this.pending);
				this.pending = window.setTimeout(() => void this.readMarks(), MARKS_DELAY);
			}
		}

		destroy() {
			window.clearTimeout(this.pending);
			closed(this.view);
		}

		private async readMarks() {
			const { doc } = this.view.state;

			try {
				const marks = await marksOf(doc.toString(), documents.get(this.view)?.files ?? {});

				if (documents.has(this.view) && this.view.state.doc.eq(doc)) {
					this.view.dispatch({ effects: showMarks.of(shownIn(doc, marks)) });
				}
			} catch (error) {
				console.error('Failed to read the hints of the open file:', error);
			}
		}
	},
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
 * Go to definition (F12 or Mod-click), find references (Shift-F12), rename (F2), inline hints, folding and the other uses of the name at the cursor, answered by astral's language server in the studio's wasm. Hints and folding come from a worker a moment after the last key.
 * @param path The file's path in the plugin's folder.
 * @returns The editor extensions.
 */
export function languageServerFeatures(path: string): Extension[] {
	return [
		openFile.of(path),
		Prec.highest(sync),
		marksField,
		folding,
		highlightUses,
		referencesField,
		definitionClick,
		keymap.of([
			{ key: 'F12', run: (view) => goToDefinition(view) },
			{ key: 'Shift-F12', run: findReferences },
			{ key: 'F2', run: rename },
		]),
	];
}
