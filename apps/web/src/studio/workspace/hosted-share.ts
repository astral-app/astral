import { PART_KINDS, type PartKind } from '~/studio/builders/bundle-parts';
import type { JsonObject } from '~/json';
import type { Positions } from '~/studio/flow/scene';

import type { AddonContent, AddonFile, PartContents } from './addon-files';
import { fetchSharedAddon, fetchSharedFiles } from './pack-cloud';
import { packedFiles, type StoredFile } from './packed-files';
import { detailsFrom, type PluginDetails } from './plugin-details';
import { pluginFiles, type PluginFiles } from './plugin-files';
import { pluginMedia } from './plugin-media';

type PluginParts = { modules?: PluginFiles; details?: PluginDetails; positions?: Positions };
type HostedPart = { title: string; source: string; stored: string[] };
type Hosted = HostedPart &
	PluginParts & {
		kind: AddonContent['kind'];
		contents: Partial<Record<PartKind, HostedPart>>;
	};

export type HostedAddon = PluginParts & {
	title: string;
	kind: AddonContent['kind'];
	source: string;
	files: AddonFile[];
	contents: PartContents;
};

const PREFIX = '#s=';
const KINDS = new Set<string>([...PART_KINDS, 'bundle', 'plugin']);

/**
 * Whether a URL hash names an addon the service shares.
 * @param hash The hash to read, the page's own by default.
 * @returns True for a `#s=` link.
 */
export function isHostedLink(hash = location.hash): boolean {
	return hash.startsWith(PREFIX);
}

/**
 * Names the storage of a hosted plugin's phone after its share, so no other link can read it.
 * @param hash The page's hash.
 * @returns The key.
 */
export function hostedDisk(hash = location.hash): string {
	return `shared:${hash.slice(PREFIX.length)}`;
}

/**
 * The link that opens a shared addon.
 * @param id The share's ID.
 * @returns The link, on this page's own origin.
 */
export function hostedLink(id: string): string {
	return `${location.origin}${location.pathname}${PREFIX}${id}`;
}

/**
 * What the service is given to share an addon.
 * @param content The addon with its files and parts.
 * @returns The addon without its files, and every stored file it needs.
 */
export async function hostedAddon(
	content: Pick<AddonContent, 'kind' | 'name' | 'source' | 'files' | 'contents'> & PluginParts,
): Promise<{ document: JsonObject; packed: StoredFile[] }> {
	const packed = await packedFiles(content.files);
	const contents: Partial<Record<PartKind, HostedPart>> = {};
	const all = [...packed];

	for (const kind of PART_KINDS) {
		const part = content.contents?.[kind];

		if (part) {
			const files = await packedFiles(part.files);

			contents[kind] = {
				title: part.name,
				source: part.source,
				stored: files.map(({ hash }) => hash),
			};
			all.push(...files);
		}
	}

	const document: JsonObject = {
		title: content.name,
		kind: content.kind,
		source: content.source,
		stored: packed.map(({ hash }) => hash),
		contents,
		...(content.kind === 'plugin'
			? {
					modules: content.modules ?? {},
					details: (content.details ?? {}) as JsonObject,
					positions: (content.positions ?? {}) as JsonObject,
				}
			: {}),
	};

	return { document, packed: all };
}

function isPart(value: unknown): value is HostedPart {
	const part = value as Partial<HostedPart> | null | undefined;

	return (
		typeof part?.title === 'string' &&
		typeof part.source === 'string' &&
		Array.isArray(part.stored)
	);
}

function isHosted(value: unknown): value is Hosted {
	return isPart(value) && KINDS.has((value as Partial<Hosted>).kind ?? '');
}

/**
 * Opens an addon from its share link.
 * @param hash The page's hash.
 * @returns The addon with its files, or nothing when the link has ended.
 */
export async function readHosted(hash = location.hash): Promise<HostedAddon | undefined> {
	const id = hash.slice(PREFIX.length);
	const shared = await fetchSharedAddon(id);

	if (!isHosted(shared)) {
		return undefined;
	}

	const files = await fetchSharedFiles(id, shared.stored);
	const contents: PartContents = {};

	for (const kind of PART_KINDS) {
		const part = shared.contents?.[kind];

		if (isPart(part)) {
			contents[kind] = {
				kind,
				name: part.title,
				source: part.source,
				files: (await fetchSharedFiles(id, part.stored)) ?? [],
			};
		}
	}

	if (!files) {
		return undefined;
	}

	return shared.kind === 'plugin'
		? {
				...shared,
				files: pluginMedia(files),
				modules: pluginFiles(shared.modules),
				details: detailsFrom(shared.details),
				contents,
			}
		: { ...shared, files, contents };
}
