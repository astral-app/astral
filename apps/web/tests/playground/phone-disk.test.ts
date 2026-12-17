import { expect, test } from 'bun:test';

import { isKept, sameDisk } from '~/playground/engine/phone-disk';

test('only what people and addons saved is kept', () => {
	expect(
		['settings.toml', 'plugin-storage.sqlite', 'plugin-storage.sqlite-wal'].every(isKept),
	).toBe(true);
	expect(
		[
			'plugins/studio.mine/main.lua',
			'internal/astral.debug/main.lua',
			'bytecode/a.luac',
			'discord/store/1/cache.sqlite',
			'launch-guard.toml',
			'plugin-storage.sqlite-shm',
		].some(isKept),
	).toBe(false);
});

test('disks compare by content', () => {
	const disk = (...bytes: number[]) => new Map([['a', new Uint8Array(bytes)]]);

	expect(sameDisk(disk(1, 2), disk(1, 2))).toBe(true);
	expect(sameDisk(disk(1, 2), disk(1, 3))).toBe(false);
	expect(sameDisk(disk(1, 2), new Map())).toBe(false);
});
