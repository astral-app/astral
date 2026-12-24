import { expect, test } from 'bun:test';

import { PictureCutter, type Picture } from '../../../src/studio/usb/h264';

const SETTINGS = [0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x29, 0x8d];
const PARAMETERS = [0, 0, 0, 1, 0x68, 0xce];
const KEY = [0, 0, 0, 1, 0x65, 0x88, 0x10, 0, 0, 3, 1];
const KEY_SECOND_SLICE = [0, 0, 1, 0x65, 0x10, 0x22];
const DELTA = [0, 0, 0, 1, 0x41, 0x9a, 0x33];
const STREAM = Uint8Array.from([
	...SETTINGS,
	...PARAMETERS,
	...KEY,
	...KEY_SECOND_SLICE,
	...DELTA,
	...DELTA,
]);

function cut(size: number): Picture[] {
	const cutter = new PictureCutter();
	const pictures: Picture[] = [];

	for (let at = 0; at < STREAM.length; at += size) {
		pictures.push(...cutter.push(STREAM.subarray(at, at + size)));
	}

	return [...pictures, ...cutter.flush()];
}

test('the stream is cut into pictures wherever its chunks end', () => {
	for (const size of [1, 3, 7, STREAM.length]) {
		const pictures = cut(size);

		expect(pictures.map(({ key, codec }) => [key, codec])).toEqual([
			[true, 'avc1.42c029'],
			[false, undefined],
			[false, undefined],
		]);
		expect([...pictures[0]!.data]).toEqual([
			...SETTINGS,
			...PARAMETERS,
			...KEY,
			0,
			...KEY_SECOND_SLICE,
		]);
		expect([...pictures[2]!.data]).toEqual(DELTA);
	}
});

test('a quiet stream gives up the picture it holds once', () => {
	const cutter = new PictureCutter();

	expect(cutter.push(Uint8Array.from([...SETTINGS, ...KEY]))).toEqual([]);
	expect(cutter.flush()).toHaveLength(1);
	expect(cutter.flush()).toEqual([]);
	expect(cutter.push(Uint8Array.from([...DELTA, ...DELTA]))).toHaveLength(1);
});
