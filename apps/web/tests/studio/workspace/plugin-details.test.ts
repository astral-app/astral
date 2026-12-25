import { expect, mock, test } from 'bun:test';

mock.module('~/studio/engine/tools', () => ({
	neededApi: () => '0.9.0',
	parseToml: (text: string) => Bun.TOML.parse(text),
	stringifyToml: (table: object) => JSON.stringify(table),
}));

const { addonsIn, buildAddon } = await import('~/studio/workspace/addon-files');
const { copiedDetails, creditedAuthors, detailsBeyond, detailsFrom, STUDIO_AUTHOR, withDetail } =
	await import('~/studio/workspace/plugin-details');

const encoder = new TextEncoder();
const AUTHOR = { name: 'ada', id: '7' };
const MANIFEST = `
id = "astral.p"
name = "P"
description = "Reads the news."
version = "1.4.2"
icon = "FileIcon"
main = "main.lua"
min_api_version = "0.30.0"
permissions = ["network", "storage"]
network_hosts = ["news.example.com"]
synced_storage = ["feeds"]
start = "idle"

[[authors]]
name = "ada"
id = "7"
`;

function imported() {
	const [addon] = addonsIn(
		[
			{ name: 'p/manifest.toml', bytes: encoder.encode(MANIFEST) },
			{ name: 'p/main.lua', bytes: encoder.encode('astral.net.request("x")') },
		],
		'file',
	);

	return addon;
}

function manifestOf(...[content, options]: Parameters<typeof buildAddon>) {
	return JSON.parse(buildAddon(content, options).files[0].text ?? '') as Record<string, unknown>;
}

test('an imported plugin leaves with everything its manifest said', () => {
	expect(manifestOf(imported(), { permissions: () => ['network'] })).toEqual({
		id: 'astral.p',
		name: 'P',
		description: 'Reads the news.',
		version: '1.4.2',
		icon: 'FileIcon',
		main: 'main.lua',
		min_api_version: '0.30.0',
		permissions: ['network', 'storage'],
		network_hosts: ['news.example.com'],
		synced_storage: ['feeds'],
		start: 'idle',
		authors: [AUTHOR],
	});
});

test('a copy gets an ID of its own and keeps the rest', () => {
	const { details, ...plugin } = imported();
	const copy = manifestOf(
		{ ...plugin, name: 'My P', details: copiedDetails(details) },
		{ permissions: () => [] },
	);

	expect(copy).toMatchObject({ id: 'studio.my-p', version: '1.4.2', icon: 'FileIcon' });
});

test('a permission the code asks for goes away with that code, any other stays', () => {
	const { details = {} } = imported();
	const kept = detailsBeyond(details, { min_api_version: '0.30.0', permissions: ['network'] });

	expect(kept.permissions).toEqual(['storage']);
	expect(kept).not.toHaveProperty('min_api_version');
	expect(detailsBeyond(details, { min_api_version: '0.9.0', permissions: [] })).toMatchObject({
		min_api_version: '0.30.0',
		permissions: ['network', 'storage'],
	});
});

test('a new plugin starts at the first version and credits a placeholder until someone signs in', () => {
	const plugin = { kind: 'plugin' as const, name: 'New', source: '', files: [] };

	expect(manifestOf(plugin, { permissions: () => [] })).toMatchObject({
		version: '0.0.1',
		authors: [STUDIO_AUTHOR],
	});
	expect(manifestOf(plugin, { author: AUTHOR, permissions: () => [] }).authors).toEqual([AUTHOR]);
});

test('whoever is signed in is credited once, after the original authors', () => {
	const me = { name: 'me', id: '9' };

	expect(creditedAuthors([AUTHOR], me)).toEqual([AUTHOR, me]);
	expect(creditedAuthors([AUTHOR, me], me)).toEqual([AUTHOR, me]);
	expect(creditedAuthors([AUTHOR])).toEqual([AUTHOR]);
});

test('a blank field takes its entry out, and a link cannot bring anything but a table', () => {
	expect(withDetail({ icon: 'FileIcon', version: '1.0.0' }, 'icon', '')).toEqual({
		version: '1.0.0',
	});
	expect(withDetail({}, 'network_hosts', ['a.example'])).toEqual({
		network_hosts: ['a.example'],
	});
	expect(detailsFrom('text')).toBeUndefined();
	expect(detailsFrom(['a'])).toBeUndefined();
});
