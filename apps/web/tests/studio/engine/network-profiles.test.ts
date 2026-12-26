import { expect, test } from 'bun:test';

import { isNetworkName } from '~/studio/engine/network-profiles';

test('only known connections are connections', () => {
	expect(['online', 'slow', 'offline'].every(isNetworkName)).toBe(true);
	expect(isNetworkName('toString')).toBe(false);
});
