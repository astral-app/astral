const PKCS8_ED25519_PREFIX = Uint8Array.from([
	0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x04, 0x22, 0x04, 0x20,
]);
const KEY_INFO = new TextEncoder().encode('astral addon signing key v1');

export const PRF_SALT = new TextEncoder().encode('astral addon signing prf v1');

export type SigningKey = { privateKey: CryptoKey; publicKey: string };

/**
 * Standard base64 of bytes, as astral's keys and signatures are written.
 * @param bytes The bytes.
 * @returns The base64 text.
 */
export function toBase64(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) {
		binary += String.fromCharCode(byte);
	}

	return btoa(binary);
}

function fromBase64Url(text: string): Uint8Array<ArrayBuffer> {
	const standard = text.replaceAll('-', '+').replaceAll('_', '/');
	const padded = standard.padEnd(Math.ceil(standard.length / 4) * 4, '=');

	return Uint8Array.from(atob(padded), (character) => character.charCodeAt(0));
}

/**
 * The Ed25519 key a passkey's PRF output stands for; the same passkey always yields the same key.
 * @param prf The 32 bytes the passkey's PRF extension returned for PRF_SALT.
 * @returns The private key for signing and the public key as base64.
 */
export async function keyFromPrf(prf: BufferSource): Promise<SigningKey> {
	const material = await crypto.subtle.importKey('raw', prf, 'HKDF', false, ['deriveBits']);
	const seed = new Uint8Array(
		await crypto.subtle.deriveBits(
			{ name: 'HKDF', hash: 'SHA-256', salt: new Uint8Array(32), info: KEY_INFO },
			material,
			256,
		),
	);
	const pkcs8 = new Uint8Array(PKCS8_ED25519_PREFIX.length + seed.length);
	pkcs8.set(PKCS8_ED25519_PREFIX);
	pkcs8.set(seed, PKCS8_ED25519_PREFIX.length);
	const privateKey = await crypto.subtle.importKey('pkcs8', pkcs8, { name: 'Ed25519' }, true, [
		'sign',
	]);
	const { x } = await crypto.subtle.exportKey('jwk', privateKey);

	return { privateKey, publicKey: toBase64(fromBase64Url(x ?? '')) };
}

/**
 * Signs bytes with the passkey's key.
 * @param key The key from keyFromPrf.
 * @param message What to sign.
 * @returns The Ed25519 signature as base64.
 */
export async function signWith(key: SigningKey, message: Uint8Array<ArrayBuffer>): Promise<string> {
	return toBase64(new Uint8Array(await crypto.subtle.sign('Ed25519', key.privateKey, message)));
}

/**
 * The lowercase hex SHA-256 of bytes, as a signature lists each file.
 * @param bytes The file's contents.
 * @returns The digest.
 */
export async function sha256Hex(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
	const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', bytes));

	return [...digest].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}
