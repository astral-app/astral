import type { AddonKind } from '~/addons/types';

/** The kinds of addon a bundle can hold, one of each. */
export type PartKind = Exclude<AddonKind, 'plugin' | 'bundle'>;

/** A bundle's part: the saved addon it is, or no id while the bundle is a draft that carries the part itself. */
export type BundlePart = { id: string; name: string };
export type BundleParts = Partial<Record<PartKind, BundlePart>>;

export const PART_KINDS: PartKind[] = [
	'theme',
	'icon-pack',
	'emoji-pack',
	'font-pack',
	'sound-pack',
	'shader',
];

const PART_TITLES: Record<PartKind, string> = {
	theme: 'Theme',
	'icon-pack': 'Icons',
	'emoji-pack': 'Emoji',
	'font-pack': 'Font',
	'sound-pack': 'Sounds',
	shader: 'Shader',
};

/**
 * Whether an addon can be a part of a bundle.
 * @param kind The addon's kind.
 * @returns True for a theme or a pack.
 */
export function isPartKind(kind: AddonKind): kind is PartKind {
	return kind !== 'plugin' && kind !== 'bundle';
}

/**
 * What a part made for a bundle is called.
 * @param bundle The bundle's name.
 * @param kind The part's kind.
 * @returns The name.
 */
export function partName(bundle: string, kind: PartKind): string {
	return `${bundle} ${PART_TITLES[kind]}`;
}

/**
 * Whether an addon is a draft bundle that carries a part itself. Changing its parts can't be undone, as the
 * part exists nowhere else.
 * @param addon The addon.
 * @returns True for such a bundle.
 */
export function carriesParts(addon: object): boolean {
	const { parts = {} } = addon as { parts?: BundleParts };

	return Object.values(parts).some((part) => part.id === '');
}

/**
 * Copies a bundle's parts, so writing to the copy leaves the original alone.
 * @param parts The parts.
 * @returns The copy.
 */
export function copiedParts(parts: BundleParts): BundleParts {
	return Object.fromEntries(
		Object.entries(parts).map(([kind, { id, name }]) => [kind, { id, name }]),
	);
}

/**
 * Writes a bundle's parts as text, to compare versions.
 * @param parts The parts.
 * @returns A line per part, or nothing for any other addon.
 */
export function partsListing(parts: BundleParts = {}): string {
	return PART_KINDS.flatMap((kind) => {
		const part = parts[kind];

		return part ? [`${kind}: ${part.name}`] : [];
	}).join('\n');
}
