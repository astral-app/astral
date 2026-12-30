import { expect, test } from 'bun:test';

import { placed } from '~/studio/sim/video-place';

test('a video in sight follows the scroll', () => {
	expect(placed([68, 9, 309, 200], true)).toBe(
		'width:309px;height:200px;transform:translate(68px,9px)',
	);
	expect(placed([68, 57, 309, 200], true)).not.toBe(placed([68, 9, 309, 200], true));
});

test('a video out of sight keeps one style wherever the list scrolls', () => {
	expect(placed([68, -900, 309, 200], false)).toBe(placed([68, -948, 309, 200], false));
	expect(placed([68, -900, 309, 200], false)).toContain('visibility:hidden');
});
