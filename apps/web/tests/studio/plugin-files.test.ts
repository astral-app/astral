import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	neededApi: (code: string) => (code.includes('astral.new') ? '0.9.0' : '0.1.0'),
	parseToml: (text: string) => Bun.TOML.parse(text),
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { addonsIn, buildAddon } = await import('~/studio/workspace/addon-files');
const { chunkOf, pathProblem, pathsOf, pluginFiles, shippedFiles } =
	await import('~/studio/workspace/plugin-files');
const { readShared, sharedLink } = await import('~/studio/share');

const FILES = {
	'lib/helper.lua': 'return { shout = fn(text) return astral.new(text) end }',
	'i18n/en-US.toml': 'HELLO = "Hello"',
	'tests/helper-test.lua': 'dofile(arg[1])',
};
const PLUGIN = {
	kind: 'plugin' as const,
	name: 'Shout',
	source: 'local helper = require("lib.helper")',
	files: [],
	modules: FILES,
};

test('only the files a plugin loads can be added', () => {
	expect(['lib/a.lua', 'i18n/de.toml', 'settings.toml'].map(pathProblem)).toEqual([
		undefined,
		undefined,
		undefined,
	]);

	for (const path of [
		'main.lua',
		'manifest.toml',
		'../a.lua',
		'/a.lua',
		'lib//a.lua',
		'lib/a.b.lua',
		'lib/a.png',
		'a/b/c/d/e.lua',
		'',
	]) {
		expect(pathProblem(path)).toBeString();
	}

	expect(pluginFiles({ 'lib/a.lua': 'x', '../b.lua': 'y', 'lib/c.lua': 3 })).toEqual({
		'lib/a.lua': 'x',
	});
	expect(pluginFiles(null)).toBeUndefined();
});

test('main.lua comes first, and tests stay off the phone', () => {
	expect(pathsOf(Object.keys(FILES))).toEqual([
		'main.lua',
		'i18n/en-US.toml',
		'lib/helper.lua',
		'tests/helper-test.lua',
	]);
	expect(Object.keys(shippedFiles(FILES))).toEqual(['lib/helper.lua', 'i18n/en-US.toml']);
	expect(chunkOf('astral.shout', 'lib/helper.lua')).toBe('astral.shout/lib.helper');
	expect(chunkOf('astral.shout', 'main.lua')).toBe('astral.shout');
});

test('an exported plugin comes back with every file, and its manifest counts what they use', () => {
	const read: string[] = [];
	const built = buildAddon(PLUGIN, {
		permissions: (code) => {
			read.push(code);

			return [];
		},
	});
	const encoder = new TextEncoder();
	const unpacked = built.files.map(({ name, text }) => ({
		name: `shout/${name}`,
		bytes: encoder.encode(text),
	}));

	expect(built.files[0]?.text).toContain('0.9.0');
	expect(read[0]).toContain('astral.new');
	expect(read[0]).not.toContain('dofile');

	const manifestless = unpacked.filter(({ name }) => name !== 'shout/manifest.toml');
	const [imported, ...others] = addonsIn(manifestless, 'shout');

	expect(others).toEqual([]);
	expect(imported?.source).toBe(PLUGIN.source);
	expect(imported?.modules).toEqual(FILES);
});

test('a share link carries every file and drops what a plugin cannot have', async () => {
	if (globalThis.location === undefined) {
		Object.defineProperty(globalThis, 'location', {
			value: new URL('https://example.com/studio'),
			configurable: true,
		});
	}

	const link = await sharedLink(
		{
			title: 'Shout',
			kind: 'plugin',
			source: PLUGIN.source,
			modules: { ...FILES, '../x.lua': '' },
		},
		'/studio',
	);
	const shared = await readShared(new URL(link).hash);

	expect(shared?.source).toBe(PLUGIN.source);
	expect(shared?.modules).toEqual(FILES);
});
