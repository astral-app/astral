import { describe, expect, test } from 'bun:test';

import { readMirrorMessage } from '../../src/studio/phone-mirror';

function configMessage(): Uint8Array {
	const codec = new TextEncoder().encode('avc1.42c01f');

	return new Uint8Array([0, 1, 0xba, 3, 0xc0, codec.length, ...codec, 9, 9]);
}

describe('readMirrorMessage', () => {
	test('reads the decoder configuration', () => {
		const read = readMirrorMessage(configMessage());

		expect(read && 'config' in read ? read.config : undefined).toEqual({
			width: 442,
			height: 960,
			codec: 'avc1.42c01f',
			description: new Uint8Array([9, 9]),
		});
	});

	test('reads an encoded frame', () => {
		const read = readMirrorMessage(new Uint8Array([1, 1, 0, 0, 0, 0, 0, 0, 1, 2, 7]));

		expect(read && 'frame' in read ? read.frame : undefined).toEqual({
			key: true,
			timestamp: 0x0102,
			data: new Uint8Array([7]),
		});
	});

	test('ignores anything else', () => {
		expect(readMirrorMessage(new Uint8Array([2, 0, 0]))).toBeUndefined();
		expect(readMirrorMessage(new Uint8Array([1]))).toBeUndefined();
	});
});
