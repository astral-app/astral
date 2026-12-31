import { addonsIn, type AddonContent, type AddonFile } from './addon-files';
import { copiedDetails, detailsIn } from './plugin-details';
import { pluginFiles } from './plugin-files';
import { pluginMedia } from './plugin-media';

const CATALOG = import.meta.env.DEV ? 'https://astral.llc/catalog/' : '/catalog/';
const AT_ONCE = 16;

async function catalogFile(base: string, name: string): Promise<AddonFile> {
	const response = await fetch(`${CATALOG}${base}${name}`);

	if (!response.ok) {
		throw new Error(`The catalog didn't send ${name} (${response.status}).`);
	}

	return { name, bytes: new Uint8Array(await response.arrayBuffer()) };
}

async function catalogFiles(base: string, names: string[]): Promise<AddonFile[]> {
	const files: AddonFile[] = [];

	for (let start = 0; start < names.length; start += AT_ONCE) {
		const batch = names.slice(start, start + AT_ONCE);

		files.push(...(await Promise.all(batch.map((name) => catalogFile(base, name)))));
	}

	return files;
}

/**
 * Reads an addon from the marketplace so the studio can make a copy of it.
 * @param id The addon's id.
 * @returns The addon with its authors, or nothing when it can't be copied.
 */
export async function loadRemix(id: string): Promise<AddonContent | undefined> {
	const { remixes } = await import('virtual:astral-addons/remix');
	const remix = Object.hasOwn(remixes, id) ? (await remixes[id]?.())?.remix : undefined;

	if (!remix) {
		return undefined;
	}

	if (!('source' in remix)) {
		return addonsIn(await catalogFiles(remix.base, remix.files), remix.name)[0];
	}

	const { manifest, base = '', files = [], ...text } = remix;

	return {
		...text,
		files: pluginMedia(await catalogFiles(base, files)),
		modules: pluginFiles(remix.modules),
		...(manifest ? { details: copiedDetails(detailsIn(manifest)) } : {}),
	};
}

/**
 * Takes the marketplace addon named by `?remix=<id>` out of the address, so a reload doesn't copy it again.
 * @returns The addon's id, or nothing.
 */
export function takeRemixId(): string | undefined {
	const url = new URL(location.href);
	const id = url.searchParams.get('remix');

	if (!id) {
		return undefined;
	}

	url.searchParams.delete('remix');
	history.replaceState(history.state, '', url);

	return id;
}
