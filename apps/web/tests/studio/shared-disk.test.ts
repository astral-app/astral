import { expect, test } from 'bun:test';

import { editorSource } from '~/studio/editor-source';
import { sharedDisk, type Shared } from '~/studio/share';

const SHARED: Shared = { title: 'Translate', source: 'return 1', modules: { 'a.lua': 'return 2' } };

function message(source: Window, data: object): MessageEvent<unknown> {
	const event = new MessageEvent<unknown>('message', { data });

	Object.defineProperty(event, 'source', { value: source });

	return event;
}

test('two links with the same title never share what their phones keep', async () => {
	const own = await sharedDisk(SHARED);

	expect(own).toStartWith('shared:');
	expect(await sharedDisk({ ...SHARED })).toBe(own);
	expect(await sharedDisk({ ...SHARED, source: 'return 3' })).not.toBe(own);
	expect(await sharedDisk({ ...SHARED, modules: { 'a.lua': 'return 4' } })).not.toBe(own);
	expect(await sharedDisk({ ...SHARED, title: 'Other' })).not.toBe(own);
});

test('an editor names the addon whose source it sends', () => {
	Object.assign(globalThis, { window: new EventTarget() });

	const parent = new EventTarget() as Window;
	const sent = (data: object) => editorSource(message(parent, data), parent);

	const modules = { 'lib/util.lua': 'return 1', '../x.lua': '', 'a.lua': 1 };

	expect(sent({ kind: 'astral.source', source: 'a', title: 'mine', modules })).toEqual({
		source: 'a',
		title: 'mine',
		media: [],
		files: { 'lib/util.lua': 'return 1' },
	});
	expect(sent({ kind: 'astral.source', source: 'a' })?.files).toEqual({});
	expect(sent({ kind: 'astral.source', source: 'a' })?.title).toBe('');
	expect(sent({ kind: 'other', source: 'a' })).toBeUndefined();
});
