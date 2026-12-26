import type { AddonKind } from '~/addons/types';
import { PART_KINDS, type PartKind } from '~/studio/builders/bundle-parts';

import type { Positions } from './flow/scene';
import type { PartContents } from './workspace/addon-files';
import { fromBase64, toBase64 } from './workspace/pack-store';
import { detailsFrom, type PluginDetails } from './workspace/plugin-details';
import { pluginFiles, type PluginFiles } from './workspace/plugin-files';

export type Shared = {
	title: string;
	source: string;
	/** A plugin's files beside its main.lua. */
	modules?: PluginFiles;
	/** What a plugin's manifest says beside its name, authors and code. */
	details?: PluginDetails;
	kind?: AddonKind;
	positions?: Positions;
	/** What a bundle's parts hold, their files in base64. */
	contents?: SharedParts;
};
export type SharedPart = { title: string; source: string; files: Record<string, string> };
export type SharedParts = Partial<Record<PartKind, SharedPart>>;

const PREFIX = '#p=';
const PHONE_PATH = '/studio/phone';
const LARGEST_ADDON = 64 * 1024 * 1024;

/**
 * Whether a URL hash holds a shared addon.
 * @param hash The hash to read, the page's own by default.
 * @returns True for a `#p=` link.
 */
export function isSharedLink(hash = location.hash): boolean {
	return hash.startsWith(PREFIX);
}

async function packed(bytes: Uint8Array): Promise<Uint8Array> {
	const stream = new Blob([bytes as BlobPart])
		.stream()
		.pipeThrough(new CompressionStream('deflate-raw'));

	return new Uint8Array(await new Response(stream).arrayBuffer());
}

/** Unpacks what a link carries, and gives up once that is larger than any addon. */
async function unpacked(bytes: Uint8Array): Promise<Uint8Array<ArrayBuffer>> {
	const stream = new Blob([bytes as BlobPart])
		.stream()
		.pipeThrough(new DecompressionStream('deflate-raw'));
	const parts: BlobPart[] = [];
	let size = 0;

	for await (const part of stream) {
		size += part.byteLength;

		if (size > LARGEST_ADDON) {
			throw new RangeError('The link holds more than an addon can.');
		}

		parts.push(part);
	}

	return new Uint8Array(await new Blob(parts).arrayBuffer());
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

function isShared<T extends { title: string; source: string }>(value: unknown): value is T {
	const candidate = value as Partial<Shared> | null | undefined;

	return typeof candidate?.source === 'string' && typeof candidate.title === 'string';
}

/**
 * A bundle's parts as a link carries them.
 * @param contents The parts.
 * @returns Each part's name, source and files as text.
 */
export function shareParts(contents: PartContents): SharedParts {
	return Object.fromEntries(
		Object.entries(contents).map(([kind, { name, source, files }]) => [
			kind,
			{
				title: name,
				source,
				files: Object.fromEntries(files.map((file) => [file.name, toBase64(file.bytes)])),
			},
		]),
	);
}

/**
 * Reads the parts of a bundle from a link.
 * @param shared The parts the link carries.
 * @returns The parts a bundle can hold; anything else is left out.
 */
export function sharedParts(shared: SharedParts = {}): PartContents {
	const contents: PartContents = {};

	for (const kind of PART_KINDS) {
		const part = shared[kind];

		if (isShared<SharedPart>(part)) {
			contents[kind] = {
				kind,
				name: part.title,
				source: part.source,
				files: Object.entries(part.files ?? {}).map(([name, bytes]) => ({
					name,
					bytes: fromBase64(bytes),
				})),
			};
		}
	}

	return contents;
}

/**
 * Names the storage of a shared addon's phone after everything in its link, so no other link can read it.
 * @param shared The addon the link carries.
 * @returns The key.
 */
export async function sharedDisk(shared: Shared): Promise<string> {
	const { kind = 'plugin', title, source, modules = {}, details } = shared;
	const text = JSON.stringify([
		kind,
		title,
		source,
		Object.entries(modules).sort(),
		...(details ? [details] : []),
	]);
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
	const bytes = await packed(new TextEncoder().encode(JSON.stringify(shared)));

	return `${location.origin}${path}${PREFIX}${toBase64Url(bytes)}`;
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
		const bytes = await unpacked(fromBase64Url(hash.slice(PREFIX.length)));
		const parsed: unknown = JSON.parse(new TextDecoder().decode(bytes));

		return isShared<Shared>(parsed)
			? {
					...parsed,
					modules: pluginFiles(parsed.modules),
					details: detailsFrom(parsed.details),
				}
			: undefined;
	} catch {
		return undefined;
	}
}
