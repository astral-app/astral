import { expect, test } from 'bun:test';

import {
	type PinPhones,
	type PinTarget,
	Pins,
	readings,
	returnedText,
} from '~/studio/debugging/pins';
import type { Made } from '~/studio/engine/rust/phone-pinned.gen';
import type { CaughtCall } from '~/studio/engine/rust/studio-phone.gen';

const TARGET: PinTarget = {
	path: 'lib/text.lua',
	name: 'text.clean',
	which: 0,
	line: 3,
	parameters: ['value'],
	takes_more: false,
};
const CALL = {
	arguments: [{ name: 'value', code: '" a "', shared: '" a "' }],
	state: { calls: '1' },
};
const NOTHING: CaughtCall = { call: null, problem: null, is_waiting: true };

function madeWith(code: string): Made {
	return {
		returned: [{ code, problem: null, is_private: false }],
		values: [{ line: 4, values: [{ name: 'value', value: code }] }],
		error: null,
		state: { calls: '0' },
		calls: {},
		reached_by: 'require("lib.text").clean',
	};
}

function phones(answers: CaughtCall[], made: Made[]) {
	const asked: string[] = [];
	const fake: PinPhones = {
		wait: async () => void asked.push('wait'),
		caught: async () => answers.shift() ?? NOTHING,
		forget: async () => void asked.push('forget'),
		make: async () => {
			asked.push('make');
			return made.shift() ?? madeWith('nil');
		},
		test: async () => 'print("ok")',
	};

	return { fake, asked };
}

test('a call is pinned when it comes and made again after an edit', async () => {
	const { fake, asked } = phones(
		[NOTHING, { call: CALL, problem: null, is_waiting: false }],
		[madeWith('"a"'), madeWith('"A"')],
	);
	const pins = new Pins(fake);

	await pins.wait(TARGET);
	await pins.look();
	expect(pins.waiting).toEqual(TARGET);
	await pins.look();
	expect(pins.waiting).toBeNull();
	expect(pins.linesOf('lib/text.lua')?.get(4)?.values).toEqual([{ name: 'value', value: '"a"' }]);
	expect(pins.linesOf('main.lua')).toBeUndefined();

	await pins.edited();
	expect(returnedText(pins.made as Made)).toBe('"A"');
	expect(asked).toEqual(['wait', 'forget', 'make', 'make']);
});

test('a phone that started again is told once more what to wait for', async () => {
	const { fake, asked } = phones([{ ...NOTHING, is_waiting: false }], []);
	const pins = new Pins(fake);

	await pins.wait(TARGET);
	await pins.look();
	expect(asked).toEqual(['wait', 'wait']);
});

test('a call with something that is not plain data says why it is not pinned', async () => {
	const { fake } = phones(
		[
			{
				call: null,
				problem: "value holds a function, which can't be pinned",
				is_waiting: false,
			},
		],
		[],
	);
	const pins = new Pins(fake);

	await pins.wait(TARGET);
	await pins.look();
	expect(pins.pin).toBeNull();
	expect(pins.problem).toContain('a function');
});

test('values read besides the arguments are shown with what they were', () => {
	expect(readings({ target: TARGET, call: CALL }, madeWith('1'))).toEqual([
		{ name: 'calls', before: '1', now: '0' },
	]);
});
