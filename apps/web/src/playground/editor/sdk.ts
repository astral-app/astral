import type { ApiEntry } from '~/playground/engine/tools';

function docBefore(lines: string[], index: number): string {
	const notes: string[] = [];

	for (let line = index - 1; line >= 0 && lines[line].startsWith('---'); line -= 1) {
		const text = lines[line].slice(3).trim();

		if (!text.startsWith('@')) {
			notes.unshift(text);
		}
	}

	return notes.join(' ');
}

function enumMembers(sdk: string): Map<string, string[]> {
	const enums = new Map<string, string[]>();

	for (const match of sdk.matchAll(/^local (\w+) = \{\n([\s\S]*?)\n\}/gm)) {
		enums.set(
			match[1],
			[...match[2].matchAll(/^\s*(\w+)\s*=/gm)].map((member) => member[1]),
		);
	}

	return enums;
}

function localMethods(sdk: string, name: string) {
	return [...sdk.matchAll(new RegExp(`^function ${name}[.:](\\w+)\\(([^)]*)\\)`, 'gm'))].map(
		(match) => ({ name: match[1], params: match[2] }),
	);
}

function localFields(sdk: string, name: string): string[] {
	const block = sdk.match(new RegExp(`((?:^---.*\\n)+)local ${name} = \\{\\}$`, 'm'));

	if (!block) {
		return [];
	}

	return [...block[1].matchAll(/^---@field (\w+)/gm)].map((match) => match[1]);
}

/**
 * Every `astral.*` path the SDK defines, for completions and lint.
 * @param sdk The text of astral.lua.
 * @returns The entries by path.
 */
export function completions(sdk: string): Map<string, ApiEntry> {
	const entries = new Map<string, ApiEntry>();
	const lines = sdk.split('\n');
	const enums = enumMembers(sdk);

	function add(path: string, kind: ApiEntry['kind'], detail = '', doc = '') {
		entries.set(path, { path, kind, detail, doc });
	}

	for (const [index, line] of lines.entries()) {
		const method = line.match(/^function (astral(?:\.\w+)*)[.:](\w+)\(([^)]*)\)/);

		if (method) {
			add(`${method[1]}.${method[2]}`, 'function', `(${method[3]})`, docBefore(lines, index));
		}

		const alias = line.match(/^(astral(?:\.\w+)+) = (\w+)$/);

		if (alias) {
			add(alias[1], enums.has(alias[2]) ? 'enum' : 'table');

			for (const member of enums.get(alias[2]) ?? []) add(`${alias[1]}.${member}`, 'value');

			for (const member of localMethods(sdk, alias[2]))
				add(`${alias[1]}.${member.name}`, 'function', `(${member.params})`);

			for (const member of localFields(sdk, alias[2])) add(`${alias[1]}.${member}`, 'value');
		}

		const table = line.match(/^(astral(?:\.\w+)+) = \{\}$/);

		if (table) {
			add(table[1], 'table');
		}

		const field = line.match(/^(astral(?:\.\w+)+) = (?!\{\}$)(?!\w+$)/);

		if (field) {
			add(field[1], 'value');
		}
	}

	add('astral', 'table');

	for (const path of Array.from(entries.keys())) {
		const parts = path.split('.');

		for (let size = 1; size < parts.length; size += 1) {
			const parent = parts.slice(0, size).join('.');

			if (!entries.has(parent)) {
				add(parent, 'table');
			}
		}
	}

	return entries;
}

/**
 * Each SDK function's parameter names, for the blueprint engine.
 * @param entries The SDK's API entries.
 * @returns Parameter names by function path.
 */
export function blueprintApi(entries: Map<string, ApiEntry>): Record<string, string[]> {
	const api: Record<string, string[]> = {};

	for (const entry of entries.values()) {
		if (entry.kind !== 'function') {
			continue;
		}

		const inner = entry.detail.replace(/^\(|\)$/g, '').trim();

		api[entry.path] = inner ? inner.split(',').map((name) => name.trim()) : [];
	}

	return api;
}

/**
 * Drops doc comments and blank lines from astral.lua, so the harness stays small.
 * @param text The SDK text.
 * @returns The stripped text.
 */
export function stripDocs(text: string): string {
	return text
		.split('\n')
		.filter((line) => !/^\s*(---.*)?$/.test(line))
		.join('\n');
}
