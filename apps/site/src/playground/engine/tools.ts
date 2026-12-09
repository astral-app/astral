import { engine } from "./engine.ts";

export type Severity = "error" | "warning" | "info";

export type Problem = {
	line: number;
	column?: number;
	severity: Severity;
	message: string;
};

export type ApiEntry = {
	path: string;
	kind: "function" | "enum" | "table" | "value";
	detail: string;
	doc: string;
};

export type TomlTable = Record<string, unknown>;

export function format(source: string): string {
	return engine.tool("format", source);
}

export function indentAfter(textBefore: string): string {
	return engine.tool("indent_after", textBefore);
}

export function indentOf(textBefore: string, line: string): string {
	return engine.tool("indent_of", JSON.stringify([textBefore, line]));
}

export type EnumLiteral = [value: string, member: string];

export function enumLiterals(sdk: string): EnumLiteral[] {
	return engine.tool("enum_literals", sdk);
}

export function lint(source: string, options: { entries?: Map<string, ApiEntry>; literals?: EnumLiteral[]; warnings?: string[]; error?: string | null }): Problem[] {
	const known = options.entries ? [...options.entries.values()].map((entry) => [entry.path, entry.kind]) : null;
	return engine.tool("lint", JSON.stringify({ source, entries: known, literals: options.literals ?? [], warnings: options.warnings ?? [], error: options.error ?? null }));
}

export function parseToml<T = TomlTable>(text: string): T {
	return engine.tool<T>("toml_parse", text);
}

export function stringifyToml(table: TomlTable): string {
	return engine.tool("toml_stringify", JSON.stringify(table));
}
