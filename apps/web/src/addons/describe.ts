// An addon's tags, tint, links and dates. Kept apart from the catalog, whose data only the marketplace loads.
import { kindLabel } from './tabs';
import type { Addon } from './types';

// What a plugin works with, read from the permissions its manifest declares.
const areas: [string, string[]][] = [
	[
		'Messages',
		[
			'discord.messages',
			'discord.messages.content',
			'discord.messages.send',
			'messages.local',
			'messages.display',
			'ui.message_actions',
			'ui.message_background',
			'events.messages',
			'events.messages.filter',
			'ui.text',
		],
	],
	['Composer', ['ui.composer', 'commands']],
	['Media', ['media.save', 'media.picker', 'media.offer', 'ui.images', 'files.read', 'audio']],
	['People', ['discord.users', 'discord.members', 'discord.relationships']],
	['Servers', ['discord.guilds', 'discord.permissions']],
	['Web', ['network', 'web.inject', 'ui.web_auth']],
	['Alerts', ['ui.notifications', 'background']],
];

export const areaNames = areas.map(([name]) => name);
/**
 * The area a permission belongs to, which colours it on an addon's page.
 * @param permission The permission key.
 * @returns The area's name, or undefined for a permission outside every area.
 */
export const areaOf = (permission: string) =>
	areas.find(([, keys]) => keys.includes(permission))?.[0];

/**
 * An addon's tags: a plugin's areas, what a bundle holds, or the kind for anything else.
 * @param addon The addon.
 * @returns The tag names, in area order.
 */
export function tagsOf(addon: Addon): string[] {
	if (addon.kind === 'bundle') {
		return (addon.parts ?? []).map((kind) => kindLabel[kind]);
	}

	if (addon.kind !== 'plugin') {
		return [kindLabel[addon.kind]];
	}

	const keys = new Set(addon.permissions.map((permission) => permission.key));

	return areas
		.filter(([, permissions]) => permissions.some((key) => keys.has(key)))
		.map(([name]) => name);
}

// One slot per planet; addons.css gives each its pastel.
const tints = [
	'mercury',
	'venus',
	'earth',
	'mars',
	'jupiter',
	'saturn',
	'uranus',
	'neptune',
] as const;

export type Tint = (typeof tints)[number];

/**
 * A stable hue for an id, so a plugin keeps its colour everywhere.
 * @param text The text to hash.
 * @returns An unsigned 32-bit hash.
 */
export function hash(text: string) {
	let value = 0;

	for (const char of text) value = (value * 31 + char.charCodeAt(0)) >>> 0;

	return value;
}
/**
 * The planet tint an addon id always gets.
 * @param id The addon's id.
 * @returns The tint.
 */
export const tintOf = (id: string): Tint => tints[hash(id) % tints.length];

/**
 * The deep link that installs an addon in the app.
 * @param addon The addon.
 * @returns The `astral://install` URL.
 */
export const installUrl = (addon: Addon) => `astral://install/${addon.kind}/${addon.id}`;
/**
 * Links a release to its commit.
 * @param sha The commit hash.
 * @returns The commit's GitHub URL.
 */
export const commitUrl = (sha: string) => `https://github.com/astral-app/astral/commit/${sha}`;
/**
 * Links a change to its pull request.
 * @param pr The pull request number.
 * @returns The pull request's GitHub URL.
 */
export const pullUrl = (pr: number) => `https://github.com/astral-app/astral/pull/${pr}`;
/**
 * Links an author to their Discord profile.
 * @param id The author's Discord user id.
 * @returns The Discord profile URL, or undefined for the placeholder id `0`.
 */
export const profileUrl = (id: string) =>
	id === '0' ? undefined : `https://discord.com/users/${id}`;

// Fixed locale and zone, so the prerendered page and the browser print the same date.
const dateFormat = new Intl.DateTimeFormat('en-US', {
	month: 'short',
	day: 'numeric',
	year: 'numeric',
	timeZone: 'UTC',
});

/**
 * Formats a date the same on the server and in the browser.
 * @param iso An ISO 8601 date.
 * @returns The date as `Jan 2, 2025`, in UTC.
 */
export const formatDate = (iso: string) => dateFormat.format(new Date(iso));

/**
 * Formats a file size for people.
 * @param bytes A size in bytes.
 * @returns The size in B, KB or MB.
 */
export function formatSize(bytes: number) {
	if (bytes < 1024) {
		return `${bytes} B`;
	}

	if (bytes < 1024 * 1024) {
		return `${(bytes / 1024).toFixed(1)} KB`;
	}

	return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

/**
 * Author names for a card, capped at three with a count of the rest.
 * @param names The author names.
 * @returns The joined names.
 */
export function byline(names: string[]) {
	return names.length > 3
		? `${names.slice(0, 3).join(', ')} +${names.length - 3}`
		: names.join(', ');
}
