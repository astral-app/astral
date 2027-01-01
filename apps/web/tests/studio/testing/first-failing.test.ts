import { expect, test } from 'bun:test';

import { firstFailing, sameError, type Verdict } from '~/studio/testing/first-failing';

const LETTERS: Record<string, Verdict> = { p: 'passes', f: 'fails', u: 'unclear' };

async function search(versions: string) {
	let tried = 0;
	const range = await firstFailing(
		versions.length,
		async (index) => {
			tried += 1;

			return LETTERS[versions[index]!]!;
		},
		() => false,
	);

	return { range, tried };
}

test('finds ten planted mistakes, wherever they are', async () => {
	for (const place of [1, 2, 3, 17, 50, 99, 100, 150, 198, 199]) {
		const versions = 'p'.repeat(place) + 'f'.repeat(200 - place);
		const { range, tried } = await search(versions);

		expect(range).toEqual({ good: place - 1, bad: place });
		expect(tried).toBeLessThan(17);
	}
});

test('versions that fail in another way widen the answer instead of spoiling it', async () => {
	expect((await search('ppuuff')).range).toEqual({ good: 1, bad: 4 });
	expect((await search('uppufff')).range).toEqual({ good: 2, bad: 4 });
});

test('an older mistake that was mended is not blamed', async () => {
	const versions = `${'p'.repeat(20)}${'f'.repeat(30)}${'p'.repeat(20)}ffff`;

	expect((await search(versions)).range).toEqual({ good: 69, bad: 70 });
});

test('a test that always failed has no edit to blame', async () => {
	expect((await search('ffff')).range).toBe('always');
	expect((await search('f')).range).toBe('always');
	expect((await search('uuf')).range).toBe('always');
});

test('an error stays the same when its line moves', () => {
	expect(sameError('main.lua:12: no name\ntrace')).toBe(sameError('main.lua:40: no name'));
	expect(sameError('main.lua:12: no name')).not.toBe(sameError('main.lua:12: no id'));
});
