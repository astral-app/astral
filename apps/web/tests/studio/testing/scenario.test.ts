import { describe, expect, mock, test } from 'bun:test';

import type { ScreenNode, StepOutcome } from '~/studio/testing/scenario';

mock.module('~/studio/engine/engine', () => ({ engine: { test: () => '{"steps":[]}' } }));
mock.module('~/studio/engine/tools', () => ({
	stringifyToml: (table: object) => JSON.stringify(table),
}));
mock.module('~/studio/sim/phone-canvas', () => ({ phoneSnapshot: () => 'data:image/png;base64,' }));

const { playScenario, pressTarget, scenarioToml, shownIn } =
	await import('~/studio/testing/scenario');

type Answer = { status: number; body: unknown };

function fakePhone(answers: Record<string, (body: unknown) => unknown>) {
	const calls: string[] = [];

	return {
		calls,
		phone: {
			dev(_method: string, route: string, body: unknown = null): Promise<Answer> {
				calls.push(route);
				return Promise.resolve({ status: 200, body: answers[route]?.(body) ?? {} });
			},
		},
	};
}

const screen: ScreenNode = {
	props: {},
	children: [
		{ props: { accessibilityId: 'astral.row.open-settings' }, children: [] },
		{ props: { spans: [{ text: 'Loud' }, { text: ' mode' }] }, children: [] },
	],
};

describe('scenario', () => {
	test('finds nodes by id, id prefix, text spans and label', () => {
		expect(shownIn(screen, 'id:astral.row.open-settings')).toBe(true);
		expect(shownIn(screen, 'id:astral.row.*')).toBe(true);
		expect(shownIn(screen, 'id:astral.row')).toBe(false);
		expect(shownIn(screen, 'text:Loud mode')).toBe(true);
		expect(shownIn(screen, 'text:Quiet')).toBe(false);
	});

	test('plays steps in order and stops at the first failure', async () => {
		const { calls, phone } = fakePhone({
			'/open': () => ({ opened: true }),
			'/screen': () => screen,
			'/press': (body) => ({
				pressed: (body as { identifier: string }).identifier !== 'missing',
			}),
		});
		const outcomes: StepOutcome[] = [];

		await playScenario(
			phone as never,
			[
				{ open: 'settings plugins' },
				{ wait: 'text:Loud' },
				{ press: 'missing' },
				{ press: 'never reached' },
			],
			'astral.probe',
			(outcome) => outcomes.push(outcome),
		);

		expect(outcomes.map((outcome) => outcome.passed)).toEqual([true, true, false]);
		expect(calls).toEqual(['/open', '/screen', '/press']);
	});

	test('presses the control around a text', () => {
		const buttons: ScreenNode = {
			props: { accessibilityId: 'page' },
			children: [
				{
					props: { accessibilityId: 'one' },
					children: [{ props: { text: 'Add a Server' } }],
				},
				{ props: { accessibilityId: 'two' }, children: [{ props: { text: 'Add' } }] },
			],
		};

		expect(pressTarget(buttons, 'text:Add')).toBe('two');
		expect(pressTarget(buttons, 'text:Server')).toBe('one');
		expect(pressTarget(buttons, 'text:Remove')).toBeUndefined();
		expect(pressTarget(buttons, 'two')).toBe('two');
	});

	test('checks an eval against what it expects', async () => {
		const { phone } = fakePhone({ '/eval': () => ({ result: 'true' }) });
		const outcomes: StepOutcome[] = [];

		await playScenario(
			phone as never,
			[{ eval: 'return true', expect: 'true' }],
			'astral.probe',
			(outcome) => outcomes.push(outcome),
		);

		expect(outcomes).toEqual([{ step: 'eval return true', passed: true, detail: 'true' }]);
	});

	test('exports eval steps with the addon they run in', () => {
		const text = scenarioToml(
			'Probe',
			[{ eval: 'return 1' }, { open: 'settings plugins' }],
			'astral.probe',
		);

		expect(JSON.parse(text)).toEqual({
			name: 'Probe',
			steps: [{ plugin: 'astral.probe', eval: 'return 1' }, { open: 'settings plugins' }],
		});
	});
});
