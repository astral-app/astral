import { expect, test } from 'bun:test';

import { type LiveChanges, LiveValues } from '~/studio/debugging/live-values';

const FIRST: LiveChanges = {
	watching: true,
	revision: 3,
	restarted: true,
	written: { me: { lines: [1, 2, 6], functions: [{ name: 'run', from: 5, to: 7 }] } },
	lines: [
		{ chunk: 'me', line: 1, runs: 1, values: [{ name: 'count', value: '1' }] },
		{ chunk: 'me/lib.a', line: 4, runs: 2, values: [] },
	],
};

const NEXT: LiveChanges = {
	watching: true,
	revision: 5,
	restarted: false,
	lines: [{ chunk: 'me', line: 2, runs: 1, values: [{ name: 'name', value: '"Sol"' }] }],
};

const RESTARTED: LiveChanges = {
	watching: true,
	revision: 9,
	restarted: true,
	lines: [{ chunk: 'me', line: 7, runs: 1, values: [] }],
};

test('new lines join the known ones until the addon starts again', async () => {
	const answers = [FIRST, NEXT, RESTARTED];
	const seen: unknown[] = [];
	const values = new LiveValues(<T>(_: string, about: Record<string, unknown>) => {
		seen.push(about.seen);

		return Promise.resolve(answers.shift() as T);
	});

	await values.read();
	expect(values.linesOf('me').size).toBe(0);
	expect(values.unranOf('me')).toEqual({ lines: [], functions: [] });
	values.shown = true;
	answers.unshift(FIRST);
	await values.read();
	expect([...values.linesOf('me').keys()]).toEqual([1]);
	expect(values.unranOf('me')).toEqual({
		lines: [2, 6],
		functions: [{ line: 5, missing: 1, all: 1 }],
	});
	expect(values.linesOf('me/lib.a').get(4)?.runs).toBe(2);

	await values.read();
	expect([...values.linesOf('me').keys()]).toEqual([1, 2]);

	await values.read();
	expect([...values.linesOf('me').keys()]).toEqual([7]);
	expect(values.linesOf('me/lib.a').size).toBe(0);
	expect(seen).toEqual([0, 0, 3, 5]);
});

test('a phone that keeps no values changes nothing', async () => {
	const idle: LiveChanges = { watching: false };
	const values = new LiveValues(<T>() => Promise.resolve(idle as T));

	await values.read();
	expect(values.linesOf('me').size).toBe(0);
});

test('a followed expression remembers what it was before', async () => {
	const values = new LiveValues(<T>(command: string, about: Record<string, unknown>) => {
		asked.push([command, about.expressions]);

		return Promise.resolve(answers.shift() as T);
	});
	const asked: unknown[] = [];
	const worth = (value: string): LiveChanges => ({
		watching: true,
		revision: 1,
		followed: [{ text: '#waiting', value }],
	});
	const answers: unknown[] = [{ watching: true, revision: 1, followed: [] }, {}];

	values.follow('#waiting');
	values.follow('#waiting');
	expect(values.wanted).toBe(true);
	await values.read();
	expect(asked.at(-1)).toEqual(['follow', ['#waiting']]);

	for (const value of ['0', '1', '1', '2']) {
		answers.push(worth(value));
		await values.read();
	}

	expect(values.followed).toEqual([{ text: '#waiting', value: '2', earlier: ['1', '0'] }]);
	values.unfollow('#waiting');
	expect(values.wanted).toBe(false);
});
