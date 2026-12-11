import { describe, expect, test } from 'bun:test';

import { parseGatewayFixture } from '~/playground/sim/gateway-fixture';

describe('gateway fixture', () => {
	test('reads a recording', () => {
		const text = JSON.stringify([
			{ after: 0, type: 'TYPING_START', data: { user_id: '1000000000000000001' } },
			{ after: 420, type: 'MESSAGE_CREATE', data: { content: 'content 5' } },
		]);

		expect(parseGatewayFixture(text)?.map((dispatch) => dispatch.type)).toEqual([
			'TYPING_START',
			'MESSAGE_CREATE',
		]);
	});

	test('refuses anything else', () => {
		expect(parseGatewayFixture('not json')).toBeUndefined();
		expect(parseGatewayFixture('[]')).toBeUndefined();
		expect(parseGatewayFixture('{"after":0}')).toBeUndefined();
		expect(parseGatewayFixture('[{"after":0,"type":"bad type","data":{}}]')).toBeUndefined();
		expect(parseGatewayFixture('[{"after":-1,"type":"READY","data":{}}]')).toBeUndefined();
	});
});
