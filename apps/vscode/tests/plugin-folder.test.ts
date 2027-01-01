import { expect, test } from 'bun:test';

import { pluginIn, possibleFolders } from '../src/plugin-folder';

test('a file belongs to the nearest folder above it that is a plugin', () => {
	expect(possibleFolders('/w/plugins/demo/lib/deep/util.lua')).toEqual([
		'/w/plugins/demo/lib/deep',
		'/w/plugins/demo/lib',
		'/w/plugins/demo',
		'/w/plugins',
	]);
	expect(possibleFolders('/main.lua')).toEqual([]);
});

test('a plugin carries every file of its folder', () => {
	const files = new Map([
		['main.lua', 'require("lib.util")'],
		['lib/util.lua', 'return 1'],
		['i18n/de.toml', 'hi = "Hallo"'],
		['media/icon.png', 'bmV3'],
	]);

	expect(pluginIn('/w/demo', files)).toEqual({
		title: 'demo',
		source: 'require("lib.util")',
		modules: { 'lib/util.lua': 'return 1', 'i18n/de.toml': 'hi = "Hallo"' },
		media: { 'media/icon.png': 'bmV3' },
	});
});
