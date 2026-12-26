import { expect, test } from 'bun:test';

import { sameDisk } from '~/studio/engine/phone-disk';

test('disks compare by content', () => {
	const disk = (...bytes: number[]) => new Map([['a', new Uint8Array(bytes)]]);

	expect(sameDisk(disk(1, 2), disk(1, 2))).toBe(true);
	expect(sameDisk(disk(1, 2), disk(1, 3))).toBe(false);
	expect(sameDisk(disk(1, 2), new Map())).toBe(false);
});
