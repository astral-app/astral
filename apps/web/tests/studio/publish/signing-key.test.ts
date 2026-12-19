import { expect, test } from 'bun:test';

import { keyFromPrf, sha256Hex, signWith } from '~/studio/publish/signing-key';

const PRF = new Uint8Array(32).fill(7);

test('the same PRF output always gives the same key, and its signatures verify', async () => {
	const first = await keyFromPrf(PRF);
	const second = await keyFromPrf(PRF);
	const other = await keyFromPrf(new Uint8Array(32).fill(8));

	expect(first.publicKey).toBe(second.publicKey);
	expect(first.publicKey).not.toBe(other.publicKey);
	expect(atob(first.publicKey)).toHaveLength(32);

	const message = new TextEncoder().encode('astral-plugin-v2\n');
	const signature = await signWith(first, message);
	const raw = Uint8Array.from(atob(first.publicKey), (character) => character.charCodeAt(0));
	const verifier = await crypto.subtle.importKey('raw', raw, { name: 'Ed25519' }, false, [
		'verify',
	]);
	const bytes = Uint8Array.from(atob(signature), (character) => character.charCodeAt(0));

	expect(bytes).toHaveLength(64);
	expect(await crypto.subtle.verify('Ed25519', verifier, bytes, message)).toBe(true);
});

test('file digests are lowercase hex SHA-256', async () => {
	expect(await sha256Hex(new TextEncoder().encode('abc'))).toBe(
		'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
	);
});

test('the key matches the one core verifies the passkey-signed fixture with', async () => {
	const key = await keyFromPrf(new Uint8Array(32).fill(7));
	const expected = await Bun.file('../../crates/core/tests/data/passkey-signed.pub').text();

	expect(key.publicKey).toBe(expected.trim());
});
