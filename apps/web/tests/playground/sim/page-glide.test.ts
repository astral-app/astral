import { describe, expect, test } from 'bun:test';

import { progress } from '~/playground/sim/page-glide';

describe('page glide', () => {
	test('starts and ends at rest', () => {
		expect(progress(-5)).toBe(0);
		expect(progress(0)).toBe(0);
		expect(progress(150)).toBe(0.5);
		expect(progress(300)).toBe(1);
		expect(progress(900)).toBe(1);
	});
});
