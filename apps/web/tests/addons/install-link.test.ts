import { expect, test } from 'bun:test';

import { inForm } from '~/addons/astral-link';
import { installLink, isApplePhone } from '~/addons/install-link';

const link = installLink({ kind: 'plugin', id: 'astral.translate' });

test('a jailbroken iPhone gets a link its own Discord can open', () => {
	expect(inForm(link, 'astral')).toBe('astral://install/plugin/astral.translate');
	expect(inForm(link, 'discord')).toBe('discord://app/astral/install/plugin/astral.translate');
});

test('LiveContainer gets the whole address in Base64', () => {
	for (const address of [link, 'astral://repo/add?url=https%3A%2F%2Fa.test&key=x%2By']) {
		const url = new URL(inForm(address, 'livecontainer'));

		expect(url.protocol + url.host).toBe('livecontainer:open-url');
		expect(atob(url.search.replace('?url=', ''))).toBe(address);
	}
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
