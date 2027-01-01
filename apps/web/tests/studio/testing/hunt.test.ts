import { describe, expect, test } from 'bun:test';

import { type HuntReport, describeAttempt, describeDeed, hunt } from '~/studio/testing/hunt';

const REPORT: HuntReport = {
	trials: 0,
	ways: 4,
	taken: 0,
	missed: [],
	crashes: [],
	unrepeated: [],
};

describe('hunt', () => {
	test('starts with what earlier hunts learned', async () => {
		const asked: unknown[] = [];
		const known = [{ seed: 3, deeds: [] }];
		const phone = {
			tool<T>(_name: string, input: unknown): Promise<T> {
				asked.push(input);

				return Promise.resolve(REPORT as T);
			},
		};

		await hunt(phone, 'studio.addon', 7, () => false, { known });

		expect(asked).toEqual([
			{ command: 'begin', plugin: 'studio.addon', seed: 7, known, tests: [] },
		]);
	});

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
		expect(asked[0]).toEqual({
			command: 'begin',
			plugin: 'studio.addon',
			seed: 7,
			known: [],
			tests: [],
		});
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

		const answer = { kind: 'answer', url: 'https://example.com', status: 200 } as const;

		expect(describeDeed({ ...answer, body: { items: [] } })).toBe(
			'https://example.com answers 200 with {"items":[]}',
		);
		expect(describeDeed({ ...answer, body: '' })).toBe(
			'https://example.com answers 200 with an empty text',
		);
		expect(describeDeed({ ...answer, status: 0, body: '' })).toBe(
			'https://example.com answers nothing, as if it cannot be reached',
		);
	});

	test('says where random numbers start when that matters', () => {
		const deeds = [{ kind: 'restart' } as const];

		expect(describeAttempt({ seed: 0, deeds })).toEqual(['The addon restarts']);
		expect(describeAttempt({ seed: 7, deeds })).toEqual([
			'Random numbers start from 7',
			'The addon restarts',
		]);
	});
});
