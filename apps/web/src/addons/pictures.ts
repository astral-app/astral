import type { Addon } from './types';

const PAGES = 'https://astral.llc/catalog/pages';
const ORDER = /^\d+-/;

const TITLES: Record<string, string> = {
	off: 'Before',
	on: 'After',
	light: 'Light mode',
	home: 'Channels',
};

export type Picture = { src: string; title: string };

const pageOf = (addon: Addon) => `${PAGES}/${addon.kind}/${addon.id}`;

/**
 * Where the one picture of an addon for links is.
 * @param addon The addon.
 * @returns Its address, which changes with the addon's version.
 */
export function cardOf(addon: Addon): string {
	return `${pageOf(addon)}/card.png?v=${addon.version}`;
}

/**
 * Names a picture by its file: `1-chat.webp` becomes `Chat`.
 * @param source The picture's address.
 * @returns What it shows.
 */
export function titleOf(source: string): string {
	const file = source.split('/').at(-1)?.split('.')[0] ?? '';
	const name = file.replace(ORDER, '');

	return TITLES[name] ?? name.charAt(0).toUpperCase() + name.slice(1);
}

/**
 * Asks for the pictures of Discord with an addon.
 * @param addon The addon.
 * @returns The pictures, or none while the catalog has none.
 */
export async function picturesOf(addon: Addon): Promise<Picture[]> {
	try {
		const response = await fetch(`${pageOf(addon)}.json`);
		const { pictures = [] } = (await response.json()) as { pictures?: string[] };

		return pictures.map((src) => ({ src, title: titleOf(src) }));
	} catch {
		return [];
	}
}
