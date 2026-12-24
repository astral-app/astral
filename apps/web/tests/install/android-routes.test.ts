import { expect, test } from 'bun:test';

import { androidRoutes } from '~/install/android-routes';

test('the patched app warns about signing out before Discord is removed', () => {
	const steps = androidRoutes.stock.steps.map(({ title, body }) => `${title} ${body}`);
	const warning = steps.findIndex((step) => step.includes('signs you out'));
	const removal = steps.findIndex((step) => step.startsWith('Uninstall Discord'));

	expect(warning).toBeGreaterThanOrEqual(0);
	expect(warning).toBeLessThan(removal);
});

test('both setups explain the signature conflict', () => {
	for (const { errors } of Object.values(androidRoutes)) {
		expect(errors.some(({ shown }) => shown.includes('conflicts with an existing'))).toBe(true);
	}
});
