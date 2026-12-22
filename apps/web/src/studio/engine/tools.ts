import type { JsonValue } from '~/json';

import { engine, takePrinted } from './engine';

export type Severity = 'error' | 'warning' | 'info';

export type Problem = {
	line: number;
	column?: number;
	severity: Severity;
	message: string;
};

export type ApiEntry = {
	path: string;
	kind: 'function' | 'enum' | 'table' | 'value';
	detail: string;
	doc: string;
};

// Parsed TOML is open-ended: themes and manifests carry whatever keys their author wrote.
// oxlint-disable-next-line oxc-config/no-unsafe-dictionary-type
export type TomlTable = Record<string, unknown>;

export type LintOptions = {
	entries?: Map<string, ApiEntry>;
	literals?: EnumLiteral[];
	warnings?: string[];
	error?: string | null;
};

/**
 * Formats Pluto source the way astral's formatter does.
 * @param source The source.
 * @returns The formatted source.
 */
export function format(source: string): string {
	return engine.tool('format', source);
}

/**
 * The indent a new line takes after the given text.
 * @param textBefore Everything before the caret.
 * @returns The indent.
 */
export function indentAfter(textBefore: string): string {
	return engine.tool('indent_after', textBefore);
}

/**
 * The indent a closing line such as `end` should have.
 * @param textBefore Everything before the line.
 * @param line The line's text.
 * @returns The indent.
 */
export function indentOf(textBefore: string, line: string): string {
	return engine.tool('indent_of', JSON.stringify([textBefore, line]));
}

export type HighlightRun = [from: number, to: number, capture: string];

/**
 * Highlights Pluto source with astral's Rust Pluto parser.
 * @param source The source.
 * @returns Non-overlapping runs in UTF-16 offsets, each named by its highlight capture.
 */
export function highlight(source: string): HighlightRun[] {
	return engine.tool('highlight', source);
}

export type EnumLiteral = [value: string, member: string];

/**
 * Lists the SDK's enum members with their string values, so the linter can suggest `astral.X.Y` for a bare string.
 * @param sdk The SDK library's source.
 * @returns Each value with its member.
 */
export function enumLiterals(sdk: string): EnumLiteral[] {
	return engine.tool('enum_literals', sdk);
}

/**
 * Every `astral.*` path the SDK defines, as the language server reads them.
 * @param sdk The text of astral.lua.
 * @returns The entries by path.
 */
export function apiEntries(sdk: string): Map<string, ApiEntry> {
	const entries = engine.tool<ApiEntry[]>('api_entries', sdk);

	return new Map(entries.map((entry) => [entry.path, entry]));
}

export type OutlinePosition = { line: number; character: number };

export type OutlineSymbol = {
	name: string;
	kind: number;
	range: { start: OutlinePosition; end: OutlinePosition };
	selectionRange: { start: OutlinePosition; end: OutlinePosition };
	children: OutlineSymbol[];
};

/**
 * The document symbols of Pluto source, nested as the language server reports them.
 * @param source The source.
 * @returns The symbols with zero-based line positions.
 */
export function outline(source: string): OutlineSymbol[] {
	return engine.tool<OutlineSymbol[]>('outline', source);
}

/**
 * Lints Pluto source against the SDK.
 * @param source The source.
 * @param options Known API entries, Pluto warnings and the run's error.
 * @returns The problems found.
 */
export function lint(source: string, options: LintOptions): Problem[] {
	const known = options.entries
		? [...options.entries.values()].map((entry) => [entry.path, entry.kind])
		: null;

	return engine.tool(
		'lint',
		JSON.stringify({
			source,
			entries: known,
			literals: options.literals ?? [],
			warnings: options.warnings ?? [],
			error: options.error ?? null,
		}),
	);
}

export type SelectorCalls = { prefix: string; patch: string; insert: string };

/**
 * Writes the `ui.patch` and `ui.insert` calls that target a node, cut before the parts that change per item.
 * @param id The node's accessibility id.
 * @param kind The node's type.
 * @returns The prefix and both calls.
 */
export function selectorCalls(id: string, kind: string): SelectorCalls {
	return engine.tool('selector_calls', JSON.stringify({ id, kind }));
}

export type StageCost = { stage: string; runs: number; total_ms: number; worst_ms: number };

/**
 * Places what each hook cost in the phone on the line that registered it.
 * @param source The source.
 * @param costs Runs, total and worst milliseconds per stage.
 * @returns Info problems on the registering lines.
 */
export function costHints(source: string, costs: StageCost[]): Problem[] {
	return engine.tool('cost_hints', JSON.stringify({ source, costs }));
}

/**
 * Parses TOML.
 * @param text The TOML text.
 * @returns The table.
 */
export function parseToml<T = TomlTable>(text: string): T {
	return engine.tool<T>('toml_parse', text);
}

/**
 * Writes a table as TOML.
 * @param table The table.
 * @returns The TOML text.
 */
export function stringifyToml(table: TomlTable): string {
	return engine.tool('toml_stringify', JSON.stringify(table));
}

export type DiffLine = { change: 'same' | 'added' | 'removed'; text: string };

/**
 * A line diff between two sources, from astral's Rust differ.
 * @param before The older source.
 * @param after The newer source.
 * @returns Every line, marked kept, added or removed.
 */
export function diffLines(before: string, after: string): DiffLine[] {
	return engine.tool<DiffLine[]>('diff', JSON.stringify([before, after]));
}

/**
 * A QR code as an SVG image, drawn by the studio's Rust engine.
 * @param text What the code holds, such as a pairing link.
 * @returns The SVG markup.
 */
export function qrSvg(text: string): string {
	return engine.tool<string>('qr', text);
}

/**
 * The `astral.ui.insert` node that draws a Phoenix view of this kind with these props.
 * @param kind The Phoenix view type, such as `view`.
 * @param props The view's Phoenix properties by name.
 * @returns The Lua table source.
 */
export function nativeInsertLua(kind: string, props: Record<string, unknown>): string {
	return engine.tool<string>('native_insert', JSON.stringify([kind, props]));
}

/**
 * The id git gives a file with this text, as GitHub reports it for a file's `sha`.
 * @param text The file's text.
 * @returns The blob id in hex.
 */
export function gitBlobId(text: string): string {
	return engine.tool<string>('git_blob_id', text);
}

export type SyncStep = 'same' | 'pull' | 'push' | 'conflict';

/**
 * Which way a file syncs, from the blob id both sides last agreed on.
 * @param state The last synced blob id, the local text and the remote blob id.
 * @returns Whether the sides already match, which side moved, or that both did.
 */
export function syncPlan(state: { base?: string; local: string; remote?: string }): SyncStep {
	return engine.tool<SyncStep>('sync_plan', JSON.stringify(state));
}

export type RecordedTap = { identifier: string; seconds_before: number };

/**
 * A Lua skeleton that replays taps recorded on the paired phone through `astral.ui.press`.
 * @param taps The pressed accessibility ids, oldest first, with the seconds before each.
 * @returns The Lua source.
 */
export function tapMacro(taps: RecordedTap[]): string {
	return engine.tool<string>('tap_macro', JSON.stringify(taps));
}

export type BytecodeCost = { source: number; bytecode: number; loadMs: number };

type BytecodeSizes = { source: number; bytecode: number };

const BYTECODE_LOADS = 64;

export type Compiled = { cost?: BytecodeCost; warnings: string[]; error?: string };

const WARNING = 'Pluto warning:';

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
 * @param source The plugin's source.
 * @returns Its sizes and load time, the compiler's warnings, and why it does not compile when it does not.
 */
export function compile(source: string): Compiled {
	takePrinted();

	try {
		const started = performance.now();
		const sizes = engine.tool<BytecodeSizes>('bytecode', JSON.stringify({ source, loads: 0 }));
		const compiled = performance.now();
		const warnings = warningsIn(takePrinted());

		engine.tool<BytecodeSizes>('bytecode', JSON.stringify({ source, loads: BYTECODE_LOADS }));
		const loaded = performance.now();
		const loading = loaded - compiled - (compiled - started);

		takePrinted();

		return {
			cost: { ...sizes, loadMs: Math.max(0, loading) / BYTECODE_LOADS },
			warnings,
		};
	} catch (error) {
		return { warnings: warningsIn(takePrinted()), error: (error as Error).message };
	}
}

/**
 * The version of the addon API the studio's core has.
 * @returns The version.
 */
export function apiVersion(): string {
	return engine.tool<string>('api_version', '');
}

/**
 * The versions of the addon API that added something, newest first.
 * @returns The versions.
 */
export function apiVersions(): string[] {
	return engine.tool<string[]>('api_versions', '');
}

/**
 * The oldest addon API a plugin works with.
 * @param source The plugin.
 * @returns The version.
 */
export function neededApi(source: string): string {
	return engine.tool<string>('api_needed', source);
}

/**
 * The CLI's manifest rules (`cargo astral lint`) applied to a manifest in the studio.
 * @param kind The addon kind: plugin, theme or a pack.
 * @param folder The folder it is published in.
 * @param text The manifest's TOML.
 * @returns What the CLI would report, one line each.
 */
export function manifestProblems(kind: string, folder: string, text: string): string[] {
	try {
		return engine.tool<string[]>('manifest_lint', JSON.stringify({ kind, folder, text }));
	} catch {
		// Before the engine loads there is nothing to compare against yet.
		return [];
	}
}

/**
 * Starts a looping GIF of the given size in the engine.
 * @param width The width in pixels.
 * @param height The height in pixels.
 */
export function clipStart(width: number, height: number): void {
	engine.tool('clip_start', JSON.stringify({ width, height }));
}

/**
 * Adds one RGBA frame to the GIF being recorded.
 * @param rgba The frame's pixels, base64.
 * @param delayMs How long the frame shows.
 */
export function clipFrame(rgba: string, delayMs: number): void {
	engine.tool('clip_frame', JSON.stringify({ rgba, delay_ms: delayMs }));
}

/**
 * Finishes the GIF being recorded.
 * @returns The GIF's bytes, base64.
 */
export function clipFinish(): string {
	return engine.tool<{ gif: string }>('clip_finish', '{}').gif;
}

export type SignatureMessage = { message: string; files: Record<string, string> };

/**
 * The text an addon folder's signature covers, from the files' SHA-256 digests.
 * @param files Each path in the folder with its lowercase hex digest.
 * @returns The message and the files it lists.
 */
export function addonSignatureMessage(files: Record<string, string>): SignatureMessage {
	return engine.tool('addon_signature_message', JSON.stringify({ files }));
}

/**
 * The `signature` file astral verifies before installing an addon.
 * @param files The signed paths and digests.
 * @param signature The base64 Ed25519 signature of the message.
 * @returns The file's TOML.
 */
export function addonSignatureDocument(files: Record<string, string>, signature: string): string {
	return engine.tool('addon_signature_document', JSON.stringify({ files, signature }));
}

/**
 * A repository's index.toml with an addon added, or replaced when its id is already listed.
 * @param change The current index (empty for a new repository), the section, the addon's manifest and its base path.
 * @returns The new index.toml.
 */
export function catalogWithAddon(change: {
	index: string;
	section: string;
	manifest: string;
	base: string;
}): string {
	return engine.tool('catalog_with_addon', JSON.stringify(change));
}

export type LspMessage = {
	jsonrpc: '2.0';
	id?: number;
	method?: string;
	params?: JsonValue;
	result?: JsonValue;
};

/**
 * Sends one message to astral's language server, which runs in the studio's wasm.
 * @param message A JSON-RPC request or notification, as an editor would send over stdio.
 * @returns The replies and notifications the server wrote back, in order.
 */
export function languageServer(message: LspMessage): LspMessage[] {
	return engine.tool<LspMessage[]>('language_server', JSON.stringify(message));
}
