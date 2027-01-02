import { formatSize } from './describe';
import { OPEN_QUERY } from './open-in-app';
import type { Addon, AddonKind } from './types';

const SITE = 'https://astral.llc';
const CONTAINER = 17;
const SECTION = 9;
const TEXT = 10;
const THUMBNAIL = 11;
const GALLERY = 12;
const SEPARATOR = 14;
const ACTION_ROW = 1;
const BUTTON = 2;
const LINK = 5;
const MOST_BYTES = 3000;
const MOST_CHANGES = 3;
const MOST_SAMPLES = 4;
const LONGEST_TEXT = 280;
const LONGEST_CHANGE = 120;
const ACCENT = 0xa77bff;
const MARKDOWN = /[\\`*_{}[\]()<>#+\-.!|~]/g;

const KINDS: Record<AddonKind, string> = {
	plugin: 'Plugin',
	theme: 'Theme',
	'icon-pack': 'Icon pack',
	'emoji-pack': 'Emoji pack',
	'font-pack': 'Font pack',
	'sound-pack': 'Sound pack',
	shader: 'Shader',
	bundle: 'Bundle',
};

type Component = { type: number } & Record<string, unknown>;

function plain(text: string, longest: number): string {
	const short = text.length > longest ? `${text.slice(0, longest).trimEnd()}…` : text;

	return short.replace(MARKDOWN, String.raw`\$&`);
}

const text = (content: string): Component => ({ type: TEXT, content });
const picture = (url: string) => ({ media: { url } });
const button = (label: string, url: string): Component => ({
	type: BUTTON,
	style: LINK,
	label,
	url,
});

function facts(addon: Addon): string {
	const authors = addon.authors.map((author) => plain(author.name, LONGEST_CHANGE)).join(', ');

	return [
		KINDS[addon.kind],
		`v${addon.version}`,
		formatSize(addon.size),
		authors && `by ${authors}`,
	]
		.filter(Boolean)
		.join(' · ');
}

function gallery(addon: Addon): Component[] {
	const drawn = addon.kind === 'icon-pack' || (addon.theme && addon.kind !== 'plugin');
	const emoji = (addon.emojiPack?.samples ?? [])
		.slice(0, MOST_SAMPLES)
		.map((sample) => new URL(sample, SITE).href);
	const items = drawn ? [`${SITE}/og/${addon.id}-preview.png?v=${addon.version}`] : emoji;

	return items.length > 0 ? [{ type: GALLERY, items: items.map(picture) }] : [];
}

function news(addon: Addon): Component[] {
	const [newest] = addon.releases;
	const changes = (newest?.changes ?? [])
		.slice(0, MOST_CHANGES)
		.map((change) => `- ${plain(change.text, LONGEST_CHANGE)}`);

	return newest && changes.length > 0
		? [text([`**New in ${newest.version}**`, ...changes].join('\n'))]
		: [];
}

function accent(addon: Addon): number {
	const color = Number.parseInt(addon.theme?.accent.slice(1, 7) ?? '', 16);

	return Number.isNaN(color) ? ACCENT : color;
}

function embed(addon: Addon, details: Component[]): string {
	const components: Component[] = [
		{
			type: SECTION,
			components: [
				text(`### ${plain(addon.name, LONGEST_CHANGE)}`),
				text(plain(addon.description, LONGEST_TEXT)),
				text(`-# ${facts(addon)}`),
			],
			accessory: {
				type: THUMBNAIL,
				...picture(`${SITE}/og/${addon.id}-tile.png?v=${addon.version}`),
			},
		},
		...details,
		{ type: SEPARATOR, spacing: 1 },
		{
			type: ACTION_ROW,
			components: [
				button('Open in astral', `${SITE}/addons/${addon.id}${OPEN_QUERY}`),
				button('View on the web', `${SITE}/addons/${addon.id}`),
				button('Source', addon.source),
			],
		},
	];

	return JSON.stringify({
		component: { type: CONTAINER, accent_color: accent(addon), components },
	}).replaceAll('<', String.raw`\u003c`);
}

/**
 * What Discord shows for a link to an addon: its picture, what it does, what is new and buttons, one of them opening it in astral.
 * @param addon The addon.
 * @returns The JSON for the page's `discord:component-embed` script, without its extras when those would pass Discord's limit.
 */
export function addonEmbed(addon: Addon): string {
	const attempts = [[...gallery(addon), ...news(addon)], gallery(addon), []];

	return (
		attempts
			.map((details) => embed(addon, details))
			.find((written) => new TextEncoder().encode(written).length <= MOST_BYTES) ?? ''
	);
}
