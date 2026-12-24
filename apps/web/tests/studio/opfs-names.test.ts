import { expect, test } from 'bun:test';

import { isWhole, spareName } from '~/studio/workspace/opfs-names';

test('a file cut off in the middle is not whole', () => {
	expect(isWhole('{"collections":[]}')).toBe(true);
	expect(isWhole('{"collections":[')).toBe(false);
	expect(isWhole('')).toBe(false);
	expect(isWhole(undefined)).toBe(false);
	expect(spareName('a.json')).toBe('a.json.new');
});
