import { expect, test } from 'bun:test';

import { Pressure } from '~/studio/testing/pressure';

test('waits while the computer is busy and goes on once it is not, or once it stops', async () => {
	let tell: (records: { state: string }[]) => void = () => undefined;

	class Observer {
		constructor(told: (records: never[]) => void) {
			tell = told as typeof tell;
		}
		observe() {
			return Promise.resolve();
		}
		disconnect() {}
	}

	const pressure = new Pressure(Observer);
	const passed: string[] = [];

	await pressure.eased();
	tell([{ state: 'serious' }]);
	void pressure.eased().then(() => passed.push('first'));
	await Promise.resolve();
	expect(passed).toEqual([]);

	tell([{ state: 'fair' }]);
	await Promise.resolve();
	expect(passed).toEqual(['first']);

	tell([{ state: 'critical' }]);
	void pressure.eased().then(() => passed.push('second'));
	pressure.stop();
	await Promise.resolve();
	expect(passed).toEqual(['first', 'second']);
});

test('a browser that does not tell never waits', async () => {
	await new Pressure(undefined).eased();
});
