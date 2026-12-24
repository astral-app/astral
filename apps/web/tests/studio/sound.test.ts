import { expect, test } from 'bun:test';

import { BEATS_PER_BAR, writeBar } from '~/studio/sound/score';
import { isChristmas, parseSound } from '~/studio/sound/sound-mode';

test('the chimes ring from December to Epiphany', () => {
	expect(isChristmas(new Date(2026, 11, 1))).toBe(true);
	expect(isChristmas(new Date(2027, 0, 6))).toBe(true);
	expect(isChristmas(new Date(2027, 0, 7))).toBe(false);
	expect(isChristmas(new Date(2026, 10, 30))).toBe(false);
});

test('broken settings fall back to their defaults', () => {
	const fresh = parseSound(null);

	expect(fresh.music.on).toBe(true);
	expect(parseSound('not json')).toEqual(fresh);
	expect(parseSound('null')).toEqual(fresh);
	expect(parseSound('{"music":{"on":false,"volume":9}}')).toEqual({
		music: { on: false, volume: 1 },
		chimes: fresh.chimes,
	});
});

test('every bar stays inside its beats and its instruments keep their range', () => {
	for (let bar = 0; bar < 200; bar += 1) {
		for (const note of writeBar(bar, Math.random)) {
			expect(note.beat).toBeGreaterThanOrEqual(0);
			expect(note.beat).toBeLessThan(BEATS_PER_BAR);
			expect(note.force).toBeGreaterThan(0);
			expect(note.force).toBeLessThan(1);
		}
	}
});
