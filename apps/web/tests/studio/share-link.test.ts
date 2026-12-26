import { expect, test } from 'bun:test';

Object.assign(globalThis, { location: new URL('https://astral.example/studio') });

const { phoneLink, readShared } = await import('~/studio/share');

const MEGABYTE = 1024 * 1024;

test('a link gives back the addon it was made from', async () => {
	const link = new URL(await phoneLink({ title: 'Hello', source: 'print("hello")' }));

	expect(await readShared(link.hash)).toMatchObject({ title: 'Hello', source: 'print("hello")' });
});

test('a link that unpacks to far more than an addon opens nothing', async () => {
	const link = new URL(await phoneLink({ title: 'Huge', source: ' '.repeat(80 * MEGABYTE) }));

	expect(link.hash.length).toBeLessThan(MEGABYTE);
	expect(await readShared(link.hash)).toBeUndefined();
});
