import type { JsonObject, JsonValue } from '~/json';

import type { Pluto } from './pluto';
import type { Problem } from './tools';
import type { PluginFiles } from '~/studio/workspace/plugin-files';

/** The part of an engine that checks source, on the page or in a worker. */
export type CheckingEngine = Pick<Pluto, 'tool'> & { takePrinted: () => string[] };

export type BytecodeCost = { source: number; bytecode: number; loadMs: number };

export type Compiled = { cost?: BytecodeCost; warnings: string[]; error?: string };

/** What the linter knows of the API: each path with its kind, and the enums' strings with their members. */
export type KnownApi = { entries: [path: string, kind: string][]; literals: [string, string][] };

export type Checked = Pick<Compiled, 'cost' | 'warnings'> & { problems: Problem[] };

export type LspMessage = {
	jsonrpc: '2.0';
	id?: number;
	method?: string;
	params?: JsonObject;
	result?: JsonValue;
	error?: JsonObject;
};

/** The language server's inlay hints and foldable ranges for a file. */
export type Marks = { hints: JsonValue; folds: JsonValue };

const BYTECODE_LOADS = 64;
const WARNING = 'Pluto warning:';
const CHECKED_FOLDER = 'file:///studio/checked/';
const CHECKED_FILE = `${CHECKED_FOLDER}main.lua`;
const MANIFEST = 'manifest.toml';
const WHOLE_FILE = {
	start: { line: 0, character: 0 },
	end: { line: 1_000_000, character: 0 },
};

function warningsIn(lines: string[]): string[] {
	const blocks: string[][] = [];

	for (const line of lines) {
		if (line.startsWith(WARNING)) {
			blocks.push([line]);
		} else {
			blocks.at(-1)?.push(line);
		}
	}

	return blocks.map((block) => block.join('\n'));
}

/**
 * Compiles the source to stripped Pluto bytecode, as `astral sign` ships it, and times loading it here.
 * @param engine The engine.
 * @param source The plugin's source.
 * @returns Its sizes and load time, the compiler's warnings, and why it does not compile when it does not.
 */
export function compileIn(engine: CheckingEngine, source: string): Compiled {
	engine.takePrinted();

	try {
		const started = performance.now();
		const sizes = engine.tool('bytecode', { source, loads: 0 });
		const compiled = performance.now();
		const warnings = warningsIn(engine.takePrinted());

		engine.tool('bytecode', { source, loads: BYTECODE_LOADS });
		const loaded = performance.now();
		const loading = loaded - compiled - (compiled - started);

		engine.takePrinted();

		return {
			cost: { ...sizes, loadMs: Math.max(0, loading) / BYTECODE_LOADS },
			warnings,
		};
	} catch (error) {
		return { warnings: warningsIn(engine.takePrinted()), error: (error as Error).message };
	}
}

type Ask = (method: string, params: JsonObject) => JsonValue;

/**
 * The files that the language server has to know beside the open one, which stands for main.lua.
 * @param folder The folder's address, with a slash at the end.
 * @param files The plugin's files beside its main.lua.
 * @returns Each address with its text; the manifest marks the folder as a plugin.
 */
export function filesBeside(folder: string, files: PluginFiles): Map<string, string> {
	return new Map(
		Object.entries({ [MANIFEST]: '', ...files }).map(([path, text]) => [
			`${folder}${path}`,
			text,
		]),
	);
}

function withOpenFile<T>(
	engine: CheckingEngine,
	text: string,
	files: PluginFiles,
	use: (ask: Ask) => T,
): T {
	const textDocument = { uri: CHECKED_FILE };
	const send = (message: Omit<LspMessage, 'jsonrpc'>) =>
		engine.tool('language_server', { jsonrpc: '2.0', ...message }) as LspMessage[];
	const ask: Ask = (method, params) =>
		send({ id: 1, method, params: { textDocument, ...params } }).find((reply) => reply.id === 1)
			?.result ?? null;

	ask('initialize', { capabilities: {}, initializationOptions: { publishDiagnostics: false } });
	const open = filesBeside(CHECKED_FOLDER, files).set(CHECKED_FILE, text);

	for (const [uri, text] of open) {
		send({
			method: 'textDocument/didOpen',
			params: { textDocument: { uri, languageId: 'lua', version: 1, text } },
		});
	}

	const result = use(ask);

	for (const uri of open.keys()) {
		send({ method: 'textDocument/didClose', params: { textDocument: { uri } } });
	}

	return result;
}

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function objectsIn(value: JsonValue | undefined): JsonObject[] {
	return Array.isArray(value) ? value.filter(isObject) : [];
}

function fixesByProblem(
	engine: CheckingEngine,
	source: string,
	files: PluginFiles,
): Map<string, string[]> {
	const fixes = new Map<string, string[]>();
	const offered = withOpenFile(engine, source, files, (ask) =>
		ask('textDocument/codeAction', { range: WHOLE_FILE, context: { diagnostics: [] } }),
	);

	for (const fix of objectsIn(offered)) {
		for (const { message } of objectsIn(fix.diagnostics)) {
			const titles = fixes.get(String(message)) ?? [];

			fixes.set(String(message), [...new Set([...titles, String(fix.title)])]);
		}
	}

	return fixes;
}

/**
 * Compiles and lints a file.
 * @param engine The engine.
 * @param source The file's text.
 * @param known The API it may use.
 * @param failure Why the last run failed, for a file that compiles.
 * @param files The plugin's other files.
 * @returns Its problems with the names of their fixes, its warnings and its cost.
 */
export function checkIn(
	engine: CheckingEngine,
	source: string,
	known: KnownApi,
	failure: string | null,
	files: PluginFiles = {},
): Checked {
	const { cost, warnings, error } = compileIn(engine, source);
	const problems = engine.tool('lint', {
		source,
		entries: known.entries,
		literals: known.literals,
		warnings,
		error: error ?? failure,
		files,
	});
	const fixes = problems.length > 0 ? fixesByProblem(engine, source, files) : new Map();

	return {
		cost,
		warnings,
		problems: problems.map((problem) => ({ ...problem, fixes: fixes.get(problem.message) })),
	};
}

/**
 * Asks the language server for what it draws in a file.
 * @param engine The engine.
 * @param text The file's text.
 * @param files The plugin's other files.
 * @returns The hints and folds.
 */
export function marksIn(engine: CheckingEngine, text: string, files: PluginFiles = {}): Marks {
	return withOpenFile(engine, text, files, (ask) => ({
		hints: ask('textDocument/inlayHint', { range: WHOLE_FILE }),
		folds: ask('textDocument/foldingRange', {}),
	}));
}
