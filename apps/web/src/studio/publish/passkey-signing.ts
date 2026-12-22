import {
	addonSignatureDocument,
	addonSignatureMessage,
	catalogWithAddon,
} from '~/studio/engine/tools';

import { client, GithubError, type PublishFile } from './pull-request';
import {
	keyFromPrf,
	PRF_SALT,
	sha256Hex,
	type SigningKey,
	signWith,
	toBase64,
} from './signing-key';

const STORAGE_KEY = 'astral.studio.signing-passkey';
const INDEX = 'index.toml';
const CHALLENGE_BYTES = 32;
const PRF_EXTENSIONS: AuthenticationExtensionsClientInputs & {
	prf: { eval: { first: Uint8Array<ArrayBuffer> } };
} = { prf: { eval: { first: PRF_SALT } } };

export type SigningPasskey = { credential: string; publicKey: string };

type PrfResults = { prf?: { enabled?: boolean; results?: { first?: ArrayBuffer } } };

type Contents = { content?: string };

function random(length: number): Uint8Array<ArrayBuffer> {
	return crypto.getRandomValues(new Uint8Array(length));
}

function bytesOf(file: PublishFile): Uint8Array<ArrayBuffer> {
	return file.bytes ?? new TextEncoder().encode(file.text ?? '');
}

function credentialBytes(credential: string): Uint8Array<ArrayBuffer> {
	return Uint8Array.from(atob(credential), (character) => character.charCodeAt(0));
}

/**
 * The passkey this browser signs addons with, once one was made.
 * @returns Its credential and public key, or undefined.
 */
export function signingPasskey(): SigningPasskey | undefined {
	const stored = localStorage.getItem(STORAGE_KEY);

	return stored ? (JSON.parse(stored) as SigningPasskey) : undefined;
}

async function prfOf(credential: string): Promise<ArrayBuffer> {
	const assertion = (await navigator.credentials.get({
		publicKey: {
			challenge: random(CHALLENGE_BYTES),
			rpId: location.hostname,
			allowCredentials: [{ type: 'public-key', id: credentialBytes(credential) }],
			userVerification: 'required',
			extensions: PRF_EXTENSIONS,
		},
	})) as PublicKeyCredential | null;
	const first = (assertion?.getClientExtensionResults() as PrfResults | undefined)?.prf?.results
		?.first;

	if (!first) {
		throw new Error(
			'This passkey cannot derive a signing key; use one from iCloud Keychain, Google Password Manager or a security key with PRF.',
		);
	}

	return first;
}

/**
 * Makes the passkey that holds the author's signing key; the key itself is derived from it on every unlock and never stored.
 * @param author The name the passkey is listed under.
 * @returns The new passkey's credential and public key.
 */
export async function createSigningPasskey(author: string): Promise<SigningPasskey> {
	const created = (await navigator.credentials.create({
		publicKey: {
			rp: { name: 'astral addon studio', id: location.hostname },
			user: { id: random(16), name: `${author} (addon signing)`, displayName: author },
			challenge: random(CHALLENGE_BYTES),
			pubKeyCredParams: [
				{ type: 'public-key', alg: -8 },
				{ type: 'public-key', alg: -7 },
				{ type: 'public-key', alg: -257 },
			],
			authenticatorSelection: { residentKey: 'required', userVerification: 'required' },
			extensions: PRF_EXTENSIONS,
		},
	})) as PublicKeyCredential | null;

	if (!created) {
		throw new Error('No passkey was made.');
	}

	const credential = toBase64(new Uint8Array(created.rawId));
	const results = (created.getClientExtensionResults() as PrfResults).prf;
	const prf = results?.results?.first ?? (await prfOf(credential));
	const { publicKey } = await keyFromPrf(prf);
	const passkey = { credential, publicKey };
	localStorage.setItem(STORAGE_KEY, JSON.stringify(passkey));

	return passkey;
}

/**
 * Unlocks the signing key with the passkey, asking for Face ID, Touch ID or the security key.
 * @param passkey The stored passkey.
 * @returns The key, checked against the public key the repository was shared with.
 */
export async function unlockSigningKey(passkey: SigningPasskey): Promise<SigningKey> {
	const key = await keyFromPrf(await prfOf(passkey.credential));

	if (key.publicKey !== passkey.publicKey) {
		throw new Error('This passkey derives a different key than the one the repository uses.');
	}

	return key;
}

/**
 * Signs an addon folder the way `astral-dev sign` does, so astral installs it as signed.
 * @param files The folder's files, with paths starting at the folder.
 * @param folder The folder's path in the repository.
 * @param key The unlocked signing key.
 * @returns The folder's `signature` file.
 */
export async function signFolder(
	files: PublishFile[],
	folder: string,
	key: SigningKey,
): Promise<PublishFile> {
	const digests: Record<string, string> = {};

	for (const file of files) {
		digests[file.path.slice(folder.length + 1)] = await sha256Hex(bytesOf(file));
	}

	const { message, files: signed } = addonSignatureMessage(digests);
	const signature = await signWith(key, new TextEncoder().encode(message));

	return { path: `${folder}/signature`, text: addonSignatureDocument(signed, signature) };
}

async function currentIndex(token: string, repository: string): Promise<string> {
	try {
		const { content } = await client(token)<Contents>(
			'GET',
			`/repos/${repository}/contents/${INDEX}`,
		);
		const bytes = Uint8Array.from(atob((content ?? '').replaceAll('\n', '')), (character) =>
			character.charCodeAt(0),
		);

		return new TextDecoder().decode(bytes);
	} catch (error) {
		if (error instanceof GithubError && error.status === 404) {
			return '';
		}

		throw error;
	}
}

/**
 * The repository's index.toml with the addon listed, and its signature.
 * @param options Where the repository is, how to reach it, the addon's manifest and where it lives.
 * @returns index.toml and index.toml.sig.
 */
export async function signIndex(options: {
	token: string;
	repository: string;
	section: string;
	manifest: string;
	base: string;
	key: SigningKey;
}): Promise<PublishFile[]> {
	const index = catalogWithAddon({
		index: await currentIndex(options.token, options.repository),
		section: options.section,
		manifest: options.manifest,
		base: options.base,
	});
	const signature = await signWith(options.key, new TextEncoder().encode(index));

	return [
		{ path: INDEX, text: index },
		{ path: `${INDEX}.sig`, text: `${signature}\n` },
	];
}

/**
 * The link that adds the repository to astral, trusting the passkey's key.
 * @param repository The GitHub repository, owner/name.
 * @param publicKey The passkey's public key.
 * @returns The astral:// link.
 */
export function repositoryLink(repository: string, publicKey: string): string {
	const url = `https://raw.githubusercontent.com/${repository}/HEAD/${INDEX}`;
	const query = new URLSearchParams({ url, key: publicKey, name: repository });

	return `astral://repo/add?${query.toString()}`;
}
