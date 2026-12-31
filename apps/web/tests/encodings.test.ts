import { expect, test } from 'bun:test';

import { availableDictionary, takesBrotli } from '../worker/encodings';

const HASH = 'ab'.repeat(32);

test('Brotli is used only when it is listed and not refused', () => {
	expect(takesBrotli('gzip, br')).toBe(true);
	expect(takesBrotli('zstd;q=1, BR;q=0.5')).toBe(true);
	expect(takesBrotli('gzip, br;q=0')).toBe(false);
	expect(takesBrotli('brotli, gzip')).toBe(false);
	expect(takesBrotli(null)).toBe(false);
});

test('the older file is named by its hash', () => {
	expect(availableDictionary('dcz', `:${Buffer.from(HASH, 'hex').toString('base64')}:`)).toBe(
		HASH,
	);
	expect(availableDictionary('dcz', ':ab:')).toBeUndefined();
});
