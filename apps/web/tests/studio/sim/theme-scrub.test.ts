import { expect, test } from 'bun:test';

import { versionAt } from '~/studio/sim/theme-scrub';

test('the scrubber runs from the oldest version to the theme being edited', () => {
	const versions = [
		{ at: 3, source: 'newest' },
		{ at: 2, source: 'middle' },
		{ at: 1, source: 'oldest' },
	];

	expect(versionAt(versions, 0)?.source).toBe('oldest');
	expect(versionAt(versions, 2)?.source).toBe('newest');
	expect(versionAt(versions, 3)).toBeUndefined();
	expect(versionAt([], 0)).toBeUndefined();
});
