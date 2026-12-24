import { expect, test } from 'bun:test';

import { snowsOn } from '~/studio/snow/snow-mode';

test('it snows from December to February until the visitor decides', () => {
	const snowy = Array.from({ length: 12 }, (_, month) => month).filter((month) =>
		snowsOn(null, new Date(2026, month, 15)),
	);

	expect(snowy).toEqual([0, 1, 11]);
	expect(snowsOn('off', new Date(2026, 11, 24))).toBe(false);
	expect(snowsOn('on', new Date(2026, 6, 1))).toBe(true);
});
