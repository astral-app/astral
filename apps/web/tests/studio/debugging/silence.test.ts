import { describe, expect, test } from 'bun:test';

import { type Stop, silenceText } from '~/studio/debugging/silence';

const STOP: Stop = {
	times: 1,
	line: 14,
	text: 'channel.type ~= 0',
	side: true,
	compared: [{ text: 'channel.type ~= 0', left: '5', right: '0' }],
	returned: 15,
};

function sentences(silence: Parameters<typeof silenceText>[0]): string[] {
	return silenceText(silence).map(({ text }) => text);
}

describe('silenceText', () => {
	test('names the line that returned and the values it compared', () => {
		const told = silenceText({ kind: 'ran', times: 1, stops: [STOP], calls: {}, error: null });

		expect(told.map(({ text }) => text)).toEqual([
			'It ran once.',
			'On line 14, channel.type ~= 0 was true (it compared 5 and 0), and it returned on line 15.',
			'The addon called nothing in astral.',
		]);
		expect(told[1]?.line).toBe(14);
	});

	test('says how many runs ended at each place', () => {
		const ended: Stop = { ...STOP, times: 2, side: false, returned: null };

		expect(
			sentences({
				kind: 'ran',
				times: 3,
				stops: [ended, STOP],
				calls: { 'ui.toast': 2, log: 1 },
				error: null,
			}).slice(1),
		).toEqual([
			'2 of 3 times: On line 14, channel.type ~= 0 was false (it compared 5 and 0), and it went on to its end.',
			'1 of 3 times: On line 14, channel.type ~= 0 was true (it compared 5 and 0), and it returned on line 15.',
			'The addon called ui.toast (2 times), log.',
		]);
	});

	test('puts the error of a failed run first, with its line', () => {
		const told = silenceText({
			kind: 'ran',
			times: 1,
			stops: [{ ...STOP, line: null, returned: null }],
			calls: {},
			error: "studio.probe:2: attempt to index a nil value (field 'd')",
		});

		expect(told[1]).toEqual({
			text: "It failed: studio.probe:2: attempt to index a nil value (field 'd')",
			line: 2,
		});
		expect(told[2]?.text).toBe('It stopped without checking a condition.');
	});

	test('says why a callback was never registered', () => {
		expect(sentences({ kind: 'unregistered', function: 3, stop: null })[1]).toBe(
			'Nothing called the function on line 3 around it.',
		);
		expect(
			sentences({ kind: 'unregistered', function: null, stop: { ...STOP, returned: null } }),
		).toEqual([
			'The line that registers it was never reached.',
			'On line 14, channel.type ~= 0 was true (it compared 5 and 0).',
		]);
	});

	test('compares what a callback waits for with what came', () => {
		expect(
			sentences({
				kind: 'unheard',
				event: 'gateway',
				types: ['MESSAGE_CREATE'],
				heard: ['TYPING_START'],
				before: 2,
			}),
		).toEqual([
			'It waits for MESSAGE_CREATE, which did not reach it.',
			'Discord sent TYPING_START.',
			'Before this moment it ran 2 times.',
		]);
		expect(
			sentences({
				kind: 'unmatched',
				prefix: 'compsoer',
				wanted: '',
				found: [],
				nearest: 'composer',
			}),
		).toEqual([
			'Nothing on screen has an id that starts with compsoer.',
			'The closest id on screen is composer.',
		]);
	});
});
