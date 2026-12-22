import { describe, expect, test } from 'bun:test';

import { Debugger } from '~/studio/debugging/trace';
import type { Session } from '~/studio/session';

const recording = {
	texts: ['main', 'add', 'left', '2', 'total', '5', 'count', '0', '1'],
	frames: [
		[[0, 4]],
		[
			[1, 2],
			[0, 4],
		],
	],
	locals: [
		[[6, 7]],
		[[2, 3]],
		[
			[2, 3],
			[4, 5],
		],
		[[6, 8]],
	],
	steps: [
		[3, 0, 0, 0, 0],
		[1, 0, 0, 1, 1],
		[2, 0, 0, 1, 2],
		[4, 0, 0, 0, 3],
		[5, 0, 0, 0, 3],
	],
	runs: ['main.lua'],
	storage: [],
};

function session(): Session {
	return {
		control: { debug: async () => recording },
	} as unknown as Session;
}

async function recorded(breakpoints: number[] = []): Promise<Debugger> {
	const debug = new Debugger();

	for (const line of breakpoints) {
		debug.toggle(line);
	}

	await debug.stop(session());

	return debug;
}

describe('trace', () => {
	test('expands a compact step into locals and frames', async () => {
		const debug = await recorded();

		expect(debug.count).toBe(5);
		expect(debug.stepAt(2)).toEqual({
			line: 2,
			run: 0,
			storage: 0,
			locals: [
				{ name: 'left', value: '2' },
				{ name: 'total', value: '5' },
			],
			stack: [
				{ name: 'add', line: 2 },
				{ name: 'main', line: 4 },
			],
		});
		expect(debug.stepAt(9)).toBeUndefined();
	});

	test('starts at the first breakpoint and continues both ways', async () => {
		const debug = await recorded([2, 5]);

		expect(debug.index).toBe(2);
		debug.continue();
		expect(debug.index).toBe(4);
		debug.reverseContinue();
		expect(debug.index).toBe(2);
		debug.reverseContinue();
		expect(debug.index).toBe(0);
	});

	test('steps over calls backwards', async () => {
		const debug = await recorded();

		debug.go(3);
		debug.stepOverBack();
		expect(debug.index).toBe(0);
		debug.stepOver();
		expect(debug.index).toBe(3);
	});

	test('goes back to the line that set a local', async () => {
		const debug = await recorded();

		debug.go(4);
		debug.lastChange('count');
		expect(debug.index).toBe(0);
		debug.go(2);
		debug.lastChange('total');
		expect(debug.index).toBe(1);
	});
});
