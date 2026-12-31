import { describe, expect, test } from 'bun:test';

import { type HuntReport, describeDeed, hunt } from '~/studio/testing/hunt';

const REPORT: HuntReport = {
	trials: 0,
	ways: 4,
	taken: 0,
	missed: [],
	crashes: [],
	unrepeated: 0,
};

describe('hunt', () => {
	test('goes on until it is told to stop', async () => {
		const asked: unknown[] = [];
		const seen: number[] = [];
		const phone = {
			tool<T>(_name: string, input: unknown): Promise<T> {
				asked.push(input);

				const answer: HuntReport = { ...REPORT, trials: asked.length };

				return Promise.resolve(answer as T);
			},
		};

		await hunt(phone, 'studio.addon', 7, (report) => {
			seen.push(report.trials);

			return report.trials < 3;
		});

		expect(seen).toEqual([1, 2, 3]);
		expect(asked[0]).toEqual({ command: 'begin', plugin: 'studio.addon', seed: 7 });
		expect(asked[1]).toEqual({ command: 'step', trials: 1 });
		expect(asked[2]).toEqual({ command: 'step', trials: 2 });
	});

	test('names a button in the settings of an addon', () => {
		expect(describeDeed({ kind: 'open', route: 'addon.settings' })).toBe(
			"Open the addon's settings",
		);
		expect(
			describeDeed({
				kind: 'press',
				label: 'astral.row.button.manage',
				after: 0,
				hold: false,
			}),
		).toBe('Tap the button manage in its settings');
	});

	test('says what each step does', () => {
		const event = { t: 'MESSAGE_CREATE', d: { content: 'a "b"' } };

		expect(describeDeed({ kind: 'gateway', event })).toBe(
			'Discord sends MESSAGE_CREATE with "a \\"b\\""',
		);
		expect(describeDeed({ kind: 'gateway', event: { t: 'TYPING_START', d: {} } })).toBe(
			'Discord sends TYPING_START',
		);
		expect(describeDeed({ kind: 'setting', key: 'strict', value: true, free: false })).toBe(
			'Set strict to true',
		);
		expect(describeDeed({ kind: 'timer', nth: 0 })).toBe('Timer 1 fires');
	});
});
