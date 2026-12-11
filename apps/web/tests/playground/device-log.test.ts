import { describe, expect, test } from 'bun:test';

import { appendPluginLines, belongsTo, sourceLine } from '~/playground/device-log';

const ID = 'adrian.greeting';

describe('device log', () => {
	test('keeps only the pushed plugin lines', () => {
		expect(belongsTo(`${ID}: hello`, ID)).toBe(true);
		expect(belongsTo(`${ID} error: ${ID}:12: boom`, ID)).toBe(true);
		expect(belongsTo('astral.other: hello', ID)).toBe(false);
	});

	test('links Lua errors to their main.lua line', () => {
		expect(sourceLine(`${ID} error: ${ID}:12: attempt to index nil`, ID)).toBe(12);
		expect(sourceLine(`${ID}: count 3`, ID)).toBeUndefined();
		expect(sourceLine('adrianXgreeting:4: boom', ID)).toBeUndefined();
	});

	test('appends new lines and drops the oldest past the limit', () => {
		const entries = Array.from({ length: 1200 }, (_, index) => ({
			id: index + 1,
			line: index % 2 === 0 ? `${ID}: line ${index}` : 'astral.other: noise',
		}));
		const kept = appendPluginLines([], entries, ID);

		expect(kept).toHaveLength(500);
		expect(kept.at(-1)?.text).toBe(`${ID}: line 1198`);
		expect(appendPluginLines(kept, [{ id: 1201, line: `${ID}: more` }], ID)).toHaveLength(500);
	});
});
