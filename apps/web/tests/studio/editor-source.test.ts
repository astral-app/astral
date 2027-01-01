import { afterAll, beforeAll, expect, test } from 'bun:test';

import { editorSource } from '~/studio/editor-source';

const parent = {} as Window;
const realWindow = globalThis.window;

beforeAll(() => {
	globalThis.window = {} as typeof globalThis.window;
});

afterAll(() => {
	globalThis.window = realWindow;
});

function sent(data: unknown) {
	return editorSource({ source: parent, data } as MessageEvent<unknown>, parent);
}

test('an editor sends the code, the other files and the pictures of an addon', () => {
	const found = sent({
		kind: 'astral.source',
		title: 'demo',
		source: 'return 1',
		modules: { 'lib/util.lua': 'return 2' },
		media: { 'icon.png': 'bmV3', 'notes.pdf': 'bmV3', 'broken.png': '%' },
	});

	expect(found?.files).toEqual({ 'lib/util.lua': 'return 2' });
	expect(found?.media).toEqual([{ name: 'icon.png', bytes: new TextEncoder().encode('new') }]);
});

test('other messages are left alone', () => {
	expect(sent({ kind: 'other', source: 'return 1' })).toBeUndefined();
});
