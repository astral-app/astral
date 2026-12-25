import type { Author } from '~/addons/types';
import type { TomlTable } from '~/studio/engine/tools';

/** What a plugin's manifest says that its name, authors and code don't tell. */
export type PluginDetails = TomlTable;

/** What a plugin's code needs its manifest to say. */
export type PluginNeeds = { min_api_version: string; permissions: string[] };

export const STUDIO_AUTHOR: Author = { name: 'you', id: '0' };
export const DEFAULT_DESCRIPTION = 'Made in the astral addon studio.';
export const FIRST_VERSION = '0.0.1';

const KEPT_ELSEWHERE = ['name', 'authors', 'main'];
const ON_THE_PHONE = ['network_hosts', 'storage_kb', 'synced_storage'];

function without(details: PluginDetails, keys: string[]): PluginDetails {
	return Object.fromEntries(Object.entries(details).filter(([key]) => !keys.includes(key)));
}

function isEmpty(value: unknown): boolean {
	return value === '' || value === undefined || (Array.isArray(value) && value.length === 0);
}

function strings(value: unknown): string[] {
	return Array.isArray(value) ? value.filter((entry) => typeof entry === 'string') : [];
}

function newerVersion(first: string, second: string): string {
	return first.localeCompare(second, 'en', { numeric: true }) < 0 ? second : first;
}

/**
 * Reads the details out of a manifest.
 * @param manifest The manifest's table.
 * @returns The details, or nothing when it has none.
 */
export function detailsIn(manifest: TomlTable): PluginDetails | undefined {
	const details = without(manifest, KEPT_ELSEWHERE);

	return Object.keys(details).length > 0 ? details : undefined;
}

/**
 * Reads details that come from outside, such as a link.
 * @param value What was read.
 * @returns The details, or nothing when it holds none.
 */
export function detailsFrom(value: unknown): PluginDetails | undefined {
	return typeof value === 'object' && value !== null && !Array.isArray(value)
		? detailsIn(value as TomlTable)
		: undefined;
}

/**
 * The details of a copy, which is published under an ID of its own.
 * @param details The original's details.
 * @returns The copy's.
 */
export function copiedDetails(details: PluginDetails = {}): PluginDetails {
	return without(details, ['id']);
}

/**
 * Drops what the plugin's code already says it needs, so a permission goes away with the code that used it.
 * @param details The details of an addon that comes in.
 * @param needs What its code needs.
 * @returns The details to keep.
 */
export function detailsBeyond(details: PluginDetails, needs: PluginNeeds): PluginDetails {
	const kept = without(details, ['permissions', 'min_api_version']);
	const permissions = strings(details.permissions).filter(
		(permission) => !needs.permissions.includes(permission),
	);
	const api = details.min_api_version;

	if (permissions.length > 0) {
		kept.permissions = permissions;
	}

	if (
		typeof api === 'string' &&
		newerVersion(needs.min_api_version, api) !== needs.min_api_version
	) {
		kept.min_api_version = api;
	}

	return kept;
}

/**
 * What a plugin's manifest says beside its ID, name and authors.
 * @param details The plugin's details.
 * @param needs What its code needs.
 * @returns The manifest's entries.
 */
export function manifestEntries(details: PluginDetails, needs: PluginNeeds): TomlTable {
	const { version, description, min_api_version: api, permissions, ...others } = details;
	const listed = [...new Set([...needs.permissions, ...strings(permissions)])].toSorted();

	return {
		description: isEmpty(description) ? DEFAULT_DESCRIPTION : description,
		version: isEmpty(version) ? FIRST_VERSION : version,
		min_api_version:
			typeof api === 'string'
				? newerVersion(needs.min_api_version, api)
				: needs.min_api_version,
		main: 'main.lua',
		permissions: listed,
		...Object.fromEntries(Object.entries(others).filter(([, value]) => !isEmpty(value))),
	};
}

/**
 * Sets one detail.
 * @param details The plugin's details.
 * @param key The manifest entry.
 * @param value What it says; blank takes it out.
 * @returns The new details.
 */
export function withDetail(
	details: PluginDetails,
	key: string,
	value: string | string[],
): PluginDetails {
	const others = without(details, [key]);

	return isEmpty(value) ? others : { ...others, [key]: value };
}

/**
 * The details that change how the simulated phone runs a plugin.
 * @param details The plugin's details.
 * @returns Those details.
 */
export function phoneDetails(details: PluginDetails): PluginDetails {
	return Object.fromEntries(
		Object.entries(details).filter(([key]) => ON_THE_PHONE.includes(key)),
	);
}

/**
 * Says whether an author stands for nobody, as in an addon made while signed out.
 * @param author The author.
 * @returns True for the studio's placeholder.
 */
export function isPlaceholder({ name, id }: Author): boolean {
	return name === STUDIO_AUTHOR.name && id === STUDIO_AUTHOR.id;
}

/**
 * Finds who an addon's pictures come from: an author without a Discord account.
 * @param authors The addon's authors.
 * @returns That author, if there is one.
 */
export function sourceAuthor(authors: Author[] = []): Author | undefined {
	return authors.find((author) => author.id === STUDIO_AUTHOR.id && !isPlaceholder(author));
}

/**
 * Puts two lists of authors together, each author once.
 * @param first The authors that come first.
 * @param second The others.
 * @returns The authors.
 */
export function mergedAuthors(first: Author[], second: Author[]): Author[] {
	const same = (one: Author, other: Author) =>
		one.id === other.id && (one.id !== STUDIO_AUTHOR.id || one.name === other.name);

	return [...first, ...second.filter((author) => !first.some((known) => same(known, author)))];
}

/**
 * The authors an addon credits: those it came with, then whoever is signed in.
 * @param authors The authors it came with.
 * @param signedIn The signed-in account.
 * @returns The authors, a placeholder when there is nobody to credit.
 */
export function creditedAuthors(authors: Author[] = [], signedIn?: Author): Author[] {
	if (!signedIn) {
		return authors.length > 0 ? authors : [STUDIO_AUTHOR];
	}

	return authors.some(({ id }) => id === signedIn.id)
		? authors
		: [...authors, { name: signedIn.name, id: signedIn.id }];
}

/**
 * Reads a list as it's typed into a field.
 * @param text The entries, with commas or spaces between them.
 * @returns The entries.
 */
export function listedIn(text: string): string[] {
	return text.split(/[\s,]+/).filter(Boolean);
}
