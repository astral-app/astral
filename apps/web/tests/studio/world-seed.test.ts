import { expect, test } from 'bun:test';

import { seedFromSearch, withSeed } from '~/studio/world-seed';

test('a link carries the chaos seed the phone replays', () => {
	expect(seedFromSearch('?seed=4821')).toBe(4821);
	expect(seedFromSearch('?frames=9000&seed=0')).toBe(0);
	expect(seedFromSearch('')).toBeNull();
	expect(seedFromSearch('?seed=-3')).toBeNull();
	expect(seedFromSearch('?seed=1e3')).toBeNull();
	expect(seedFromSearch('?seed=1000000')).toBeNull();
});

test('the seed is put into and taken out of a URL without touching the rest', () => {
	const shown = withSeed('https://astral.llc/studio?frames=9000#log', 77);

	expect(shown).toBe('https://astral.llc/studio?frames=9000&seed=77#log');
	expect(withSeed(shown, null)).toBe('https://astral.llc/studio?frames=9000#log');
	expect(seedFromSearch(new URL(shown).search)).toBe(77);
});
