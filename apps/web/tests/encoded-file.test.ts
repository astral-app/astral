import { expect, test } from 'bun:test';

import {
	availableDictionary,
	changedFile,
	encodedFile,
	takesBrotli,
} from '../scripts/encoded-file';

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

const HASH = 'ab'.repeat(32);
const KNOWN = `:${Buffer.from(HASH, 'hex').toString('base64')}:`;
const MATCH = '/assets/preview-*.wasm';

function changed(accepted: string, dictionary?: string): Response {
	const request = new Request('https://astral.test/', {
		headers: {
			'accept-encoding': accepted,
			...(dictionary ? { 'available-dictionary': dictionary } : {}),
		},
	});
	const whole = encodedFile(request, file, compressed, { 'cache-control': 'immutable' });

	return changedFile(request, new Map([[HASH, Bun.file('screen.dcz')]]), MATCH, whole);
}

test('a browser that still has an older file gets only the difference', () => {
	const { headers } = changed('br, dcz', KNOWN);

	expect(headers.get('content-encoding')).toBe('dcz');
	expect(headers.get('content-type')).toBe('application/octet-stream');
	expect(headers.get('cache-control')).toBe('immutable');
});

test.each([
	['no older file', 'br, dcz', undefined],
	['an unknown older file', 'br, dcz', `:${Buffer.alloc(32).toString('base64')}:`],
	['no support for differences', 'br', KNOWN],
	['a broken header', 'br, dcz', ':ab:'],
])('a browser with %s gets the whole file', (_name, accepted, dictionary) => {
	const { headers } = changed(accepted, dictionary);

	expect(headers.get('content-encoding')).toBe('br');
	expect(headers.get('use-as-dictionary')).toBe(`match="${MATCH}"`);
	expect(headers.get('vary')).toBe('accept-encoding, available-dictionary');
});

test('the older file is named by its hash', () => {
	const headers = { 'accept-encoding': 'dcz', 'available-dictionary': KNOWN };

	expect(availableDictionary(new Request('https://astral.test/', { headers }))).toBe(HASH);
});
