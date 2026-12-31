import type { Change } from '~/studio/edit-history';

import type { PackedFile } from './icon-pack';

type Fields = Record<string, unknown>;
type Noun = { one: string; many?: string };

const NOUNS: Record<string, Noun> = {
	name: { one: 'the name' },
	version: { one: 'the version' },
	description: { one: 'the description' },
	credit: { one: 'the credit' },
	colors: { one: 'a colour', many: 'colours' },
	elements: { one: 'an element', many: 'elements' },
	gradient: { one: 'a gradient stop', many: 'gradient stops' },
	image: { one: 'the background image' },
	animation: { one: 'the background animation' },
	tint: { one: 'the tint' },
	surfaces: { one: 'the tint of a surface' },
	radius: { one: 'the corner radius' },
	font: { one: 'the font size' },
	icons: { one: 'an icon', many: 'icons' },
	aliases: { one: 'an alias', many: 'aliases' },
	faces: { one: 'a font', many: 'fonts' },
	emoji: { one: 'an emoji', many: 'emoji' },
	animated: { one: 'an animated emoji', many: 'animated emoji' },
	sounds: { one: 'a sound', many: 'sounds' },
	volume: { one: 'the volume' },
	speed: { one: 'the speed' },
	opacity: { one: 'the opacity' },
	wakesOnMessages: { one: 'when it moves' },
	code: { one: 'the code' },
	parts: { one: 'a part', many: 'parts' },
};

function isFields(value: unknown): value is Fields {
	return typeof value === 'object' && value !== null;
}

function isPackedFile(value: Fields): boolean {
	return value.bytes instanceof Uint8Array;
}

/**
 * Copies an addon, sharing the bytes of its files with it.
 * @param value The addon, or a part of one.
 * @returns The copy, free of any store.
 */
export function copied<T>(value: T): T {
	if (Array.isArray(value)) {
		return value.map((item: unknown) => copied(item)) as T;
	}

	if (!isFields(value)) {
		return value;
	}

	return (
		isPackedFile(value)
			? { ...value }
			: Object.fromEntries(Object.entries(value).map(([key, item]) => [key, copied(item)]))
	) as T;
}

/**
 * Reuses every part of an earlier copy that is still the same, so equal copies are one object.
 * @param value The copy.
 * @param earlier The earlier copy.
 * @returns The earlier copy when nothing changed, or one that shares what didn't.
 */
export function sharing<T>(value: T, earlier: unknown): T {
	if (!isFields(value) || !isFields(earlier) || Array.isArray(value) !== Array.isArray(earlier)) {
		return value;
	}

	if (isPackedFile(value)) {
		return value.url === earlier.url ? (earlier as T) : value;
	}

	const keys = Object.keys(value);
	const known = Object.keys(earlier);
	const shared = keys.map((key) => sharing(value[key], earlier[key]));

	if (
		keys.length === known.length &&
		keys.every((key, index) => key === known[index] && Object.is(shared[index], earlier[key]))
	) {
		return earlier as T;
	}

	return (
		Array.isArray(value)
			? shared
			: Object.fromEntries(keys.map((key, index) => [key, shared[index]]))
	) as T;
}

function changedKeys(before: unknown, after: unknown): string[] {
	const first = isFields(before) ? before : {};
	const second = isFields(after) ? after : {};

	return [...new Set([...Object.keys(first), ...Object.keys(second)])].filter(
		(key) => !Object.is(first[key], second[key]),
	);
}

function isTyped(value: unknown): boolean {
	return typeof value === 'string' || typeof value === 'number';
}

function burstOf(before: unknown, after: unknown): string | undefined {
	const path: string[] = [];
	let first = before;
	let second = after;

	while (isFields(second) && !isPackedFile(second)) {
		const [key, ...others] = changedKeys(first, second);

		if (key === undefined || others.length > 0) {
			return undefined;
		}

		path.push(key);
		first = isFields(first) ? first[key] : undefined;
		second = second[key];
	}

	return isTyped(second) && (first === undefined || isTyped(first)) ? path.join('.') : undefined;
}

function countIn(value: unknown): number {
	return isFields(value) ? Object.keys(value).length : 0;
}

function labelOf(before: unknown, after: unknown, { one, many }: Noun): string {
	const grown = many ? countIn(after) - countIn(before) : 0;
	const count = Math.abs(grown) || changedKeys(before, after).length;
	const verb = grown > 0 ? 'Added' : grown < 0 ? 'Removed' : 'Changed';

	return `${verb} ${many && count > 1 ? `${count} ${many}` : one}`;
}

/**
 * What the history calls the difference between two copies of an addon.
 * @param before The addon before the change.
 * @param after The addon after it, sharing what stayed the same.
 * @returns The label, and for typing and sliders the burst that joins quick changes of one field.
 */
export function stepBetween(before: object, after: object): Change {
	const [root] = changedKeys(before, after);
	const noun = NOUNS[root ?? ''] ?? { one: 'the addon' };

	return {
		label: labelOf((before as Fields)[root], (after as Fields)[root], noun),
		burst: burstOf(before, after),
	};
}

/**
 * The files some copies hold, each once.
 * @param copies Copies of an addon that share what they have in common.
 * @returns The files by their address.
 */
export function filesHeld(copies: object[]): Map<string, PackedFile> {
	const files = new Map<string, PackedFile>();
	const seen = new Set<unknown>();

	function look(value: unknown) {
		if (!isFields(value) || seen.has(value)) {
			return;
		}

		seen.add(value);

		if (isPackedFile(value)) {
			const file = value as unknown as PackedFile;

			files.set(file.url, file);

			return;
		}

		for (const item of Object.values(value)) {
			look(item);
		}
	}

	for (const copy of copies) {
		look(copy);
	}

	return files;
}
