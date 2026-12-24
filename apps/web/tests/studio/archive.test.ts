import { expect, mock, test } from 'bun:test';

const manifests = new Map<string, object>();

mock.module('~/studio/engine/tools', () => ({
	neededApi: () => '0.1.0',
	parseToml: (text: string) => structuredClone(manifests.get(text) ?? Bun.TOML.parse(text)),
	stringifyToml: (table: object) => {
		const text = `# ${JSON.stringify(table)}`;

		manifests.set(text, table);

		return text;
	},
}));

const { buildAddon } = await import('~/studio/workspace/addon-files');
const { projectArchive, readArchive, readImport, unzip } =
	await import('~/studio/workspace/archive');

const encode = (text: string) => new TextEncoder().encode(text);
const CONTENTS = [
	{ kind: 'plugin', name: 'Toast', source: 'print()', files: [] },
	{ kind: 'theme', name: 'Night', source: 'id = "night"\nname = "Night"', files: [] },
	{
		kind: 'icon-pack',
		name: 'Icons',
		source: 'id = "icons"\nname = "Icons"',
		files: [{ name: 'icons/bell@3x.png', bytes: new Uint8Array([1, 2, 3]) }],
	},
	{
		kind: 'emoji-pack',
		name: 'Icons',
		source: 'id = "emoji"\nname = "Icons"',
		files: [{ name: 'emoji/1f600.png', bytes: new Uint8Array([255, 0]) }],
	},
	{
		kind: 'sound-pack',
		name: 'Bells',
		source: 'id = "bells"\nname = "Bells"',
		files: [{ name: 'sounds/message1.mp3', bytes: new Uint8Array([7, 7]) }],
	},
] as const;

test('a project of every kind survives export and import', async () => {
	const archive = projectArchive(
		'Mixed',
		CONTENTS.map((content) => ({
			kind: content.kind,
			name: content.name,
			built: buildAddon({ ...content, files: [...content.files] }, { permissions: () => [] }),
		})),
	);
	const imported = readArchive(await unzip(await archive.arrayBuffer()), 'file');

	expect(imported.project).toBe('Mixed');
	expect(imported.addons.map(({ kind, name, files }) => ({ kind, name, files }))).toEqual(
		CONTENTS.map(({ kind, name, files }) => ({ kind, name, files: [...files] })),
	);
	expect(imported.addons[0].source).toBe('print()');
});

test('one exported addon joins the open project', () => {
	const imported = readArchive(
		[
			{ name: 'pack/manifest.toml', bytes: encode('name = "Pack"\n[faces]\nbold = "a.ttf"') },
			{ name: 'pack/fonts/a.ttf', bytes: new Uint8Array([9]) },
		],
		'file',
	);

	expect(imported.project).toBeUndefined();
	expect(imported.addons.map(({ kind, name }) => [kind, name])).toEqual([['font-pack', 'Pack']]);
	expect(imported.addons[0].files.map((file) => file.name)).toEqual(['fonts/a.ttf']);
});

test('a lone file is a plugin or a theme by its extension', async () => {
	const plugin = await readImport(new File(['print()'], 'hello.lua'));
	const theme = await readImport(new File(['name = "Night"'], 'night.toml'));

	expect(plugin.addons.map(({ kind, name }) => [kind, name])).toEqual([['plugin', 'hello']]);
	expect(theme.addons.map(({ kind, name }) => [kind, name])).toEqual([['theme', 'Night']]);
});
