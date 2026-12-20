import { describe, expect, test } from 'bun:test';

import { sweepCases } from '~/studio/sim/sweep';
import { withTextScale } from '~/studio/sim/text-scale';

describe('text size', () => {
	const tree = {
		kind: 'view',
		props: { padding: 8 },
		children: [
			{ kind: 'text', props: { fontSize: 16, lineHeight: 20, text: 'Hi' }, children: [] },
		],
	};

	test('scales every font size and line height and nothing else', () => {
		const scaled = withTextScale(tree, 2);

		expect(scaled.props).toEqual({ padding: 8 });
		expect(scaled.children[0]?.props).toEqual({ fontSize: 32, lineHeight: 40, text: 'Hi' });
	});

	test('leaves the tree alone at the default size', () => {
		expect(withTextScale(tree, 1)).toBe(tree);
	});
});

describe('sweep', () => {
	test('starts at the default and covers right to left, long languages and large text', () => {
		const cases = sweepCases();

		expect(cases[0]).toEqual({
			locale: 'en-US',
			rightToLeft: false,
			scale: 1,
			label: 'Default',
		});
		expect(cases.some((sweepCase) => sweepCase.rightToLeft)).toBe(true);
		expect(cases.some((sweepCase) => sweepCase.locale === 'de')).toBe(true);
		expect(Math.max(...cases.map((sweepCase) => sweepCase.scale))).toBeGreaterThanOrEqual(3);
	});
});
