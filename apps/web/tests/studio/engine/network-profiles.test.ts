import { describe, expect, test } from 'bun:test';

import {
	NETWORK_PROFILES,
	dropped,
	isNetworkName,
	transferMs,
} from '~/studio/engine/network-profiles';

describe('network profiles', () => {
	test('a slow link takes longer to carry the same response', () => {
		const size = 100_000;

		expect(transferMs(NETWORK_PROFILES.online, size)).toBe(0);
		expect(transferMs(NETWORK_PROFILES['3g'], size)).toBe(1067);
		expect(transferMs(NETWORK_PROFILES.edge, size)).toBeGreaterThan(
			transferMs(NETWORK_PROFILES['3g'], size),
		);
	});

	test('only lossy and offline links drop requests', () => {
		expect(dropped(NETWORK_PROFILES.online, 0)).toBe(false);
		expect(dropped(NETWORK_PROFILES.lossy, 0.1)).toBe(true);
		expect(dropped(NETWORK_PROFILES.lossy, 0.5)).toBe(false);
		expect(dropped(NETWORK_PROFILES.offline, 0.999)).toBe(true);
	});

	test('the old modes are still profiles', () => {
		expect(['online', 'slow', 'offline'].every(isNetworkName)).toBe(true);
		expect(isNetworkName('toString')).toBe(false);
	});
});
