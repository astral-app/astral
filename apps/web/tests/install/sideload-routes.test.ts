import { expect, test } from 'bun:test';

import { type Answers, sideloadRoute } from '~/install/sideload-routes';

const usual: Answers = { ios: 'supported', computer: 'desktop', certificate: 'no' };
const everyAnswer = (['newest', 'supported', 'older'] as const).flatMap((ios) =>
	(['desktop', 'linux', 'none'] as const).flatMap((computer) =>
		(['yes', 'no'] as const).map((certificate) => ({ ios, computer, certificate })),
	),
);

test('an old iOS version comes before every other answer', () => {
	for (const answers of everyAnswer.filter(({ ios }) => ios === 'older')) {
		const route = sideloadRoute(answers);

		expect(route.tool).toBeUndefined();
		expect(route.title).toBe('Update iOS first');
	}
});

test('a certificate needs Feather, whatever the computer', () => {
	for (const computer of ['desktop', 'linux', 'none'] as const) {
		expect(sideloadRoute({ ...usual, computer, certificate: 'yes' }).tool).toBe('feather');
	}
});

test('without a certificate the computer decides', () => {
	expect(sideloadRoute(usual).tool).toBe('altstore');
	expect(sideloadRoute({ ...usual, computer: 'linux' }).tool).toBe('iloader');
	expect(sideloadRoute({ ...usual, computer: 'none' }).title).toContain('Remote AltServer');
	expect(sideloadRoute({ ...usual, ios: 'newest', computer: 'none' }).tool).toBe('sideinstaller');
});

test('every route with a free account explains the account block', () => {
	for (const answers of everyAnswer.filter(
		(each) => each.ios !== 'older' && each.certificate === 'no',
	)) {
		const { errors } = sideloadRoute(answers);

		expect(errors.some(({ shown }) => shown.includes('0xe8008024'))).toBe(true);
	}
});
