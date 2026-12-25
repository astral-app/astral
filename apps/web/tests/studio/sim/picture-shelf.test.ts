import { afterEach, beforeEach, expect, jest, test } from 'bun:test';

import { createPictureShelf } from '~/studio/sim/picture-shelf';

const MINUTE = 60_000;
const page = {};

function shelf(broken = new Set<string>()) {
	const loaded: string[] = [];
	const dropped: string[] = [];
	const asked = { again: 0 };
	const kept = createPictureShelf({
		load: async (source) => {
			loaded.push(source);

			if (broken.has(source)) {
				throw new Error('unreachable');
			}
		},
		drop: (source) => dropped.push(source),
		again: () => (asked.again += 1),
	});

	return { ...kept, loaded, dropped, asked };
}

beforeEach(() => {
	jest.useFakeTimers();
});

afterEach(() => {
	jest.useRealTimers();
});

test('a picture is loaded once, however many ask for it', async () => {
	const { want, loaded } = shelf();

	expect(await Promise.all([want('a'), want('a')])).toEqual([true, true]);
	expect(await want('a')).toBe(false);
	expect(loaded).toEqual(['a']);
});

test('a picture that failed is tried again after a pause', async () => {
	const broken = new Set(['a']);
	const { want, loaded, asked } = shelf(broken);

	expect(await want('a')).toBe(false);
	expect(await want('a')).toBe(false);
	expect(loaded).toHaveLength(1);

	broken.clear();
	jest.advanceTimersByTime(3000);
	expect(asked.again).toBe(1);
	expect(await want('a')).toBe(true);
});

test('failed pictures load at once after the connection is back', async () => {
	const { want, loaded, forgive } = shelf(new Set(['a']));

	await want('a');
	forgive();
	await want('a');

	expect(loaded).toHaveLength(2);
});

test('only pictures nobody has shown for a while are dropped', async () => {
	const { want, show, dropped, loaded } = shelf();

	await Promise.all([want('kept'), want('gone')]);
	show(page, ['kept', 'gone']);
	jest.advanceTimersByTime(10 * MINUTE);
	expect(dropped).toEqual([]);

	show(page, ['kept']);
	jest.advanceTimersByTime(MINUTE);
	expect(dropped).toEqual([]);

	jest.advanceTimersByTime(3 * MINUTE);
	expect(dropped).toEqual(['gone']);

	expect(await want('gone')).toBe(true);
	expect(loaded.filter((source) => source === 'gone')).toHaveLength(2);
});

test('what a closed page showed goes too', async () => {
	const { want, show, leave, dropped } = shelf();

	await want('a');
	show(page, ['a']);
	leave(page);
	jest.advanceTimersByTime(4 * MINUTE);

	expect(dropped).toEqual(['a']);
});
