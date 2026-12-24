import { expect, mock, test } from 'bun:test';

import type { AddonContent } from '~/studio/workspace/addon-files';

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

const { addonsIn, buildAddon } = await import('~/studio/workspace/addon-files');
const { shareParts, sharedParts } = await import('~/studio/share');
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

const BUNDLE: AddonContent = {
	kind: 'bundle',
	name: 'Evening',
	source: 'id = "evening"\nname = "Evening"',
	files: [],
	contents: {
		theme: { kind: 'theme', name: 'Night', source: 'id = "night"\nname = "Night"', files: [] },
		'sound-pack': {
			kind: 'sound-pack',
			name: 'Bells',
			source: 'id = "bells"\nname = "Bells"',
			files: [{ name: 'sounds/mute.m4a', bytes: new Uint8Array([7]) }],
		},
	},
};

function builtBundle(content = BUNDLE) {
	return buildAddon(content, { permissions: () => [] });
}

function unpacked(folder: string, built = builtBundle()) {
	return built.files.map(({ name, text, bytes }) => ({
		name: `${folder}${name}`,
		bytes: bytes ?? encode(text ?? ''),
	}));
}

test('a bundle ships every part in its own place under one id', () => {
	const { id, files } = builtBundle();
	const manifest = (name: string) =>
		manifests.get(files.find((file) => file.name === name)?.text ?? '');

	expect(id).toBe('evening');
	expect(files.map((file) => file.name)).toEqual([
		'manifest.toml',
		'theme.toml',
		'sound-pack/manifest.toml',
		'sound-pack/sounds/mute.m4a',
	]);
	expect(manifest('manifest.toml')).toMatchObject({ id: 'evening', name: 'Evening' });
	expect(manifest('theme.toml')).toMatchObject({ id: 'evening', name: 'Night', colors: {} });
	expect(manifest('sound-pack/manifest.toml')).toMatchObject({ id: 'evening', name: 'Bells' });
});

test('publishing under another id gives it to every part', () => {
	const { files } = buildAddon(BUNDLE, { id: 'dusk', permissions: () => [] });
	const ids = files.flatMap(({ text }) => (text ? [manifests.get(text)] : []));

	expect(ids).toMatchObject([{ id: 'dusk' }, { id: 'dusk' }, { id: 'dusk' }]);
});

test('an exported bundle comes back as one addon with its parts', () => {
	const [bundle, ...others] = addonsIn(unpacked('evening/'), 'file');

	expect(others).toEqual([]);
	expect([bundle.kind, bundle.name]).toEqual(['bundle', 'Evening']);
	expect(Object.values(bundle.contents ?? {}).map(({ kind, name }) => [kind, name])).toEqual([
		['theme', 'Night'],
		['sound-pack', 'Bells'],
	]);
	expect(bundle.contents?.['sound-pack']?.files).toEqual([
		{ name: 'sounds/mute.m4a', bytes: new Uint8Array([7]) },
	]);
});

test('a plugin beside packs is never read as a bundle', () => {
	const files = [...unpacked(''), { name: 'main.lua', bytes: encode('print()') }];

	expect(addonsIn(files, 'file').some(({ kind }) => kind === 'bundle')).toBe(false);
});

test('a project remembers which of its addons a bundle is made of, and keeps empty addons', async () => {
	const theme = BUNDLE.contents?.theme;
	const empty: AddonContent = {
		kind: 'bundle',
		name: 'Empty',
		source: 'name = "Empty"',
		files: [],
	};
	const icons: AddonContent = {
		kind: 'icon-pack',
		name: 'None',
		source: 'name = "None"',
		files: [],
	};
	const archive = projectArchive('Mixed', [
		{ id: 't', kind: 'theme', name: 'Night', built: builtBundle(theme) },
		{
			id: 'b',
			kind: 'bundle',
			name: 'Evening',
			parts: { theme: { id: 't', name: 'Night' }, 'sound-pack': { id: 'x', name: 'Bells' } },
			built: builtBundle(),
		},
		{ id: 'e', kind: 'bundle', name: 'Empty', parts: {}, built: builtBundle(empty) },
		{ id: 'i', kind: 'icon-pack', name: 'None', built: builtBundle(icons) },
	]);
	const { addons } = readArchive(await unzip(await archive.arrayBuffer()), 'file');

	expect(addons.map(({ kind, name }) => [kind, name])).toEqual([
		['theme', 'Night'],
		['bundle', 'Evening'],
		['bundle', 'Empty'],
		['icon-pack', 'None'],
	]);
	expect(addons[1].contents?.theme?.folder).toBe(addons[0].folder);
	expect(addons[1].contents?.['sound-pack']?.folder).toBeUndefined();
});

test('a share link carries the files of a bundle and nothing a bundle cannot hold', () => {
	const shared = shareParts(BUNDLE.contents ?? {});
	const plugin = { title: 'Code', source: 'print()', files: {} };
	const read = sharedParts({ ...JSON.parse(JSON.stringify(shared)), plugin });

	expect(Object.keys(read)).toEqual(['theme', 'sound-pack']);
	expect(read['sound-pack']).toEqual(BUNDLE.contents?.['sound-pack']);
});

test('the companion files a Mac puts in its zips are no addons', () => {
	const files = [
		{ name: 'p/manifest.toml', bytes: encode('id = "p"\nname = "P"') },
		{ name: 'p/main.lua', bytes: encode('print()') },
		{ name: '__MACOSX/p/._manifest.toml', bytes: encode('') },
		{ name: '__MACOSX/p/._main.lua', bytes: encode('') },
		{ name: 'icons/manifest.toml', bytes: encode('id = "i"\nname = "I"') },
		{ name: 'icons/icons/bell@3x.png', bytes: new Uint8Array([1]) },
		{ name: 'icons/icons/._bell@3x.png', bytes: new Uint8Array([0]) },
	];
	const { addons } = readArchive(files, 'zip');

	expect(addons.map(({ kind, name }) => [kind, name])).toEqual([
		['icon-pack', 'I'],
		['plugin', 'P'],
	]);
	expect(addons[0]?.files.map(({ name }) => name)).toEqual(['icons/bell@3x.png']);
});
