import { engine } from './engine';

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
			warnings: options.warnings ?? [],
			error: options.error ?? null,
		}),
	);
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
