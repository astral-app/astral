import type { JsonObject, JsonValue } from '~/json';
import type { PluginFiles } from '~/studio/workspace/plugin-files';

export type Position = { line: number; character: number };
export type Range = { start: Position; end: Position };
export type TextEdit = { range: Range; newText: string };

/** A change to the shape of the code that the language server offers for the selection. */
export type Reshape = {
	title: string;
	/** Why it can't be made here. */
	reason?: string;
	/** The files it changes or adds, by path, with their new text. */
	files: PluginFiles;
	/** Where the open file has a new name afterwards. */
	name?: Position;
};

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isPosition(value: JsonValue | undefined): value is Position {
	return isObject(value) && typeof value.line === 'number' && typeof value.character === 'number';
}

/**
 * Whether a value from the language server is a range.
 * @param value The value.
 * @returns Whether it is.
 */
export function isRange(value: JsonValue | undefined): value is Range {
	return isObject(value) && isPosition(value.start) && isPosition(value.end);
}

/**
 * Whether a value from the language server is a change to a text.
 * @param value The value.
 * @returns Whether it is.
 */
export function isTextEdit(value: JsonValue | undefined): value is TextEdit {
	return isObject(value) && isRange(value.range) && typeof value.newText === 'string';
}

function editsByFile(edit: JsonObject): Map<string, TextEdit[]> {
	const changes = isObject(edit.changes) ? Object.entries(edit.changes) : [];
	const steps = (Array.isArray(edit.documentChanges) ? edit.documentChanges : [])
		.filter(isObject)
		.flatMap((step): [string, JsonValue][] =>
			isObject(step.textDocument) && typeof step.textDocument.uri === 'string'
				? [[step.textDocument.uri, step.edits ?? []]]
				: [],
		);

	return new Map(
		[...changes, ...steps].map(([uri, edits]) => [
			uri,
			Array.isArray(edits) ? edits.filter(isTextEdit) : [],
		]),
	);
}

function changedText(text: string, edits: TextEdit[]): string {
	const starts = [0, ...[...text.matchAll(/\n/g)].map(({ index }) => index + 1)];
	const offsetOf = ({ line, character }: Position) => (starts[line] ?? text.length) + character;

	return edits
		.toSorted((left, right) => offsetOf(right.range.start) - offsetOf(left.range.start))
		.reduce(
			(changed, { range, newText }) =>
				changed.slice(0, offsetOf(range.start)) +
				newText +
				changed.slice(offsetOf(range.end)),
			text,
		);
}

function reshapeOf(action: JsonObject, folder: string, files: PluginFiles): Reshape {
	const { command, disabled, edit } = action;
	const place = isObject(command) && Array.isArray(command.arguments) ? command.arguments[1] : 0;
	const edits = isObject(edit) ? [...editsByFile(edit)] : [];

	return {
		title: String(action.title),
		...(isObject(disabled) ? { reason: String(disabled.reason) } : {}),
		...(isPosition(place) ? { name: place } : {}),
		files: Object.fromEntries(
			edits
				.filter(([uri]) => uri.startsWith(folder))
				.map(([uri, changes]) => {
					const path = decodeURIComponent(uri.slice(folder.length));

					return [path, changedText(files[path] ?? '', changes)];
				}),
		),
	};
}

/**
 * Reads the language server's answer about the shape of the code.
 * @param result The answer.
 * @param folder The address of the plugin's folder, with a slash at the end.
 * @param files Every file of the plugin with its text.
 * @returns What can be changed, and what can't with the reason.
 */
export function reshapesIn(
	result: JsonValue | undefined,
	folder: string,
	files: PluginFiles,
): Reshape[] {
	return (Array.isArray(result) ? result : [])
		.filter(isObject)
		.map((action) => reshapeOf(action, folder, files));
}
