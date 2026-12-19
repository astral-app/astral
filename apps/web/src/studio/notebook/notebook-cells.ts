export type NotebookTarget = 'sim' | 'phone';

export type ValueShape = {
	type: string;
	text: string;
	entries?: [string, ValueShape][];
	more?: number;
};

export type CellRun = {
	target: NotebookTarget;
	values: ValueShape[];
	error: string | null;
	ms: number;
	screen: string | null;
};

export type NotebookCell = { id: string; code: string; kept: boolean; run: CellRun | null };

type SavedCell = { code: string; kept: boolean };

const ERROR_PREFIX = 'error: ';

/**
 * A new, empty cell kept in the exported plugin.
 * @param code The cell's Lua.
 * @returns The cell.
 */
export function newCell(code = ''): NotebookCell {
	return { id: crypto.randomUUID(), code, kept: true, run: null };
}

function isShape(value: unknown): value is ValueShape {
	return (
		typeof value === 'object' &&
		value !== null &&
		typeof (value as ValueShape).type === 'string' &&
		typeof (value as ValueShape).text === 'string'
	);
}

/**
 * Reads what core's `/eval` answered in shapes mode: the returned values, or the error it raised.
 * @param result The answer's `result` text.
 * @returns The values, or the error.
 */
export function readAnswer(result: string): { values: ValueShape[]; error: string | null } {
	if (result.startsWith(ERROR_PREFIX)) {
		return { values: [], error: result.slice(ERROR_PREFIX.length) };
	}

	try {
		const parsed: unknown = JSON.parse(result);

		if (Array.isArray(parsed) && parsed.every(isShape)) {
			return { values: parsed, error: null };
		}
	} catch {
		return { values: [], error: `Unreadable answer: ${result.slice(0, 200)}` };
	}

	return { values: [], error: `Unreadable answer: ${result.slice(0, 200)}` };
}

/**
 * Whether a table's entries form a list of rows that share keys, so they read best as a table.
 * @param shape The value.
 * @returns The column names, or undefined when the value is not row-shaped.
 */
export function tableColumns(shape: ValueShape): string[] | undefined {
	const rows = shape.entries ?? [];

	if (rows.length < 2 || !rows.every(([, row]) => row.type === 'table' && row.entries)) {
		return undefined;
	}

	const columns = new Set<string>();

	for (const [, row] of rows) {
		for (const [key] of row.entries ?? []) {
			columns.add(key);
		}
	}

	return columns.size > 0 && columns.size <= 8 ? [...columns] : undefined;
}

/**
 * The cell's value in a row under a column, as text.
 * @param row The row.
 * @param column The column.
 * @returns The text, or an empty string when the row has no such key.
 */
export function cellText(row: ValueShape, column: string): string {
	return row.entries?.find(([key]) => key === column)?.[1].text ?? '';
}

/**
 * The plugin a notebook exports: its kept cells in order, as one main.lua.
 * @param cells The cells.
 * @returns The source.
 */
export function pluginSource(cells: NotebookCell[]): string {
	const kept = cells
		.map((cell) => cell.code.trim())
		.filter((code, index) => cells[index].kept && code);

	return kept.length > 0 ? `${kept.join('\n\n')}\n` : '';
}

/**
 * The cells as saved in the browser, without their runs.
 * @param cells The cells.
 * @returns The text.
 */
export function savedText(cells: NotebookCell[]): string {
	return JSON.stringify(cells.map(({ code, kept }) => ({ code, kept }) satisfies SavedCell));
}

function isSaved(value: unknown): value is SavedCell {
	return (
		typeof value === 'object' &&
		value !== null &&
		typeof (value as SavedCell).code === 'string' &&
		typeof (value as SavedCell).kept === 'boolean'
	);
}

/**
 * Cells saved with `savedText`.
 * @param text The saved text, or null when nothing was saved.
 * @returns The cells, or one empty cell when the text is missing or unreadable.
 */
export function savedCells(text: string | null): NotebookCell[] {
	try {
		const parsed: unknown = JSON.parse(text ?? '[]');

		if (Array.isArray(parsed) && parsed.length > 0 && parsed.every(isSaved)) {
			return parsed.map(({ code, kept }) => ({ ...newCell(code), kept }));
		}
	} catch {
		return [newCell()];
	}

	return [newCell()];
}
