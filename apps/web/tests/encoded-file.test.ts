import { expect, test } from 'bun:test';

import { encodedFile, takesBrotli } from '../scripts/encoded-file';

const file = Bun.file('screen.bin');
const compressed = Bun.file('screen.bin.br');

function answer(accepted: string): Response {
	const request = new Request('https://astral.test/', {
		headers: { 'accept-encoding': accepted },
	});

	return encodedFile(request, file, compressed, { 'cache-control': 'immutable' });
}

test('Brotli is used only when it is listed and not refused', () => {
	expect(takesBrotli('gzip, br')).toBe(true);
	expect(takesBrotli('zstd;q=1, BR;q=0.5')).toBe(true);
	expect(takesBrotli('gzip, br;q=0')).toBe(false);
	expect(takesBrotli('brotli, gzip')).toBe(false);
	expect(takesBrotli(null)).toBe(false);
});

test('both answers carry the original type, the shared headers and vary', () => {
	for (const [accepted, encoding] of [
		['br', 'br'],
		['gzip', null],
	] as const) {
		const { headers } = answer(accepted);

		expect(headers.get('content-encoding')).toBe(encoding);
		expect(headers.get('content-type')).toBe('application/octet-stream');
		expect(headers.get('cache-control')).toBe('immutable');
		expect(headers.get('vary')).toBe('accept-encoding');
	}
});
