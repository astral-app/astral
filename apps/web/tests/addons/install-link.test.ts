import { expect, test } from 'bun:test';

import { installLink, isApplePhone } from '~/addons/install-link';

test('a jailbroken iPhone gets a link its own Discord can open', () => {
	const addon = { kind: 'plugin', id: 'astral.translate' } as const;

	expect(installLink(addon, false)).toBe('astral://install/plugin/astral.translate');
	expect(installLink(addon, true)).toBe('discord://app/astral/install/plugin/astral.translate');
});

test('an iPad that calls itself a Mac still counts as an iPhone', () => {
	const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)';

	expect(isApplePhone({ userAgent: 'Mozilla/5.0 (iPhone)', maxTouchPoints: 5 })).toBe(true);
	expect(isApplePhone({ userAgent: mac, maxTouchPoints: 5 })).toBe(true);
	expect(isApplePhone({ userAgent: mac, maxTouchPoints: 0 })).toBe(false);
	expect(isApplePhone({ userAgent: 'Mozilla/5.0 (Linux; Android 16)', maxTouchPoints: 5 })).toBe(
		false,
	);
});
