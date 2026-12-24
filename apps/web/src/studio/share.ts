import type { AddonKind } from '~/addons/types';

import type { Positions } from './flow/scene';
import { pluginFiles, type PluginFiles } from './workspace/plugin-files';

export type Shared = {
	title: string;
	source: string;
	/** A plugin's files beside its main.lua. */
	modules?: PluginFiles;
	kind?: AddonKind;
	positions?: Positions;
};

const PREFIX = '#p=';
const PHONE_PATH = '/studio/phone';

/**
 * Whether a URL hash holds a shared addon.
 * @param hash The hash to read, the page's own by default.
 * @returns True for a `#p=` link.
 */
export function isSharedLink(hash = location.hash): boolean {
	return hash.startsWith(PREFIX);
}

async function through(
	bytes: Uint8Array,
	stream: CompressionStream | DecompressionStream,
): Promise<Uint8Array> {
	return new Uint8Array(
		await new Response(
			new Blob([bytes as BlobPart]).stream().pipeThrough(stream),
		).arrayBuffer(),
	);
}

function toBase64Url(bytes: Uint8Array): string {
	let binary = '';

	for (const byte of bytes) binary += String.fromCharCode(byte);

	return btoa(binary).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

function fromBase64Url(text: string): Uint8Array {
	return Uint8Array.from(atob(text.replaceAll('-', '+').replaceAll('_', '/')), (character) =>
		character.charCodeAt(0),
	);
}

function isShared(value: unknown): value is Shared {
	const candidate = value as Partial<Shared> | null;

	return typeof candidate?.source === 'string' && typeof candidate.title === 'string';
}

/**
 * Names the storage of a shared addon's phone after everything in its link, so no other link can read it.
 * @param shared The addon the link carries.
 * @returns The key.
 */
export async function sharedDisk(shared: Shared): Promise<string> {
	const { kind = 'plugin', title, source, modules = {} } = shared;
	const text = JSON.stringify([kind, title, source, Object.entries(modules).sort()]);
	const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));

	return `shared:${toBase64Url(new Uint8Array(digest))}`;
}

/**
 * Packs a plugin or theme into a link that opens it in the studio.
 * @param shared The addon's title, kind, source and flow positions.
 * @param path The page the link opens, this one by default.
 * @returns The link.
 */
export async function sharedLink(shared: Shared, path = location.pathname): Promise<string> {
	const packed = await through(
		new TextEncoder().encode(JSON.stringify(shared)),
		new CompressionStream('deflate-raw'),
	);

	return `${location.origin}${path}${PREFIX}${toBase64Url(packed)}`;
}

/**
 * A link that opens an addon on a phone's browser, in the simulator alone.
 * @param shared The addon.
 * @returns The link, on this page's own origin.
 */
export function phoneLink(shared: Shared): Promise<string> {
	return sharedLink(shared, PHONE_PATH);
}

/**
 * Reads the addon a shared link carries.
 * @param hash The hash to read, the page's own by default.
 * @returns The addon, or undefined when the hash holds none.
 */
export async function readShared(hash = location.hash): Promise<Shared | undefined> {
	if (!isSharedLink(hash)) {
		return undefined;
	}

	try {
		const bytes = await through(
			fromBase64Url(hash.slice(PREFIX.length)),
			new DecompressionStream('deflate-raw'),
		);
		const parsed: unknown = JSON.parse(new TextDecoder().decode(bytes));

		return isShared(parsed) ? { ...parsed, modules: pluginFiles(parsed.modules) } : undefined;
	} catch {
		return undefined;
	}
}
