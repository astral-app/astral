import { expect, test } from 'bun:test';

import { encodedBlob, fitted } from '../src/studio/sim/captures';

test('a photo shrinks to the longest side and is never enlarged', () => {
	expect(fitted(4032, 3024, 2048)).toEqual([2048, 1536]);
	expect(fitted(640, 480, 2048)).toEqual([640, 480]);
	expect(fitted(5000, 1, 64)).toEqual([64, 1]);
});

test('bytes above 127 survive the encoding', async () => {
	expect(await encodedBlob(new Blob([new Uint8Array([0, 255, 128])]))).toBe('AP+A');
});
