import { describe, expect, test } from 'bun:test';

import { joinCalls, matchingCalls, type BridgeCall } from '~/studio/debugging/bridge-calls';

const call = (id: number, method: string, detail = method): BridgeCall => ({
	id,
	method,
	detail,
	reply: 'done',
});

describe('bridge calls', () => {
	test('adds only calls newer than the last one shown', () => {
		const joined = joinCalls([call(1, 'A'), call(2, 'B')], [call(2, 'B'), call(3, 'C')]);

		expect(joined.map((entry) => entry.id)).toEqual([1, 2, 3]);
	});

	test('filters by method or argument, case ignored', () => {
		const calls = [call(1, 'SendGateway', 'SendGateway { frame }'), call(2, 'Notify', 'Notify { title: "Hi" }')];

		expect(matchingCalls(calls, 'gateway').map((entry) => entry.id)).toEqual([1]);
		expect(matchingCalls(calls, 'hi').map((entry) => entry.id)).toEqual([2]);
		expect(matchingCalls(calls, ' ')).toHaveLength(2);
	});
});
