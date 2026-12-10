import { stringifyToml, type TomlTable } from '~/playground/engine/tools';
import { slug, type ZipFile } from '~/playground/export';

export type EmojiPack = {
	name: string;
	version: string;
	description: string;
	static: string;
	animated: string;
};

export type SampleEmoji = { glyph: string; codepoints: string };

export const CODEPOINTS = '{codepoints}';

export const SAMPLE_EMOJI: SampleEmoji[] = [
	{ glyph: '😀', codepoints: '1f600' },
	{ glyph: '😂', codepoints: '1f602' },
	{ glyph: '🥹', codepoints: '1f979' },
	{ glyph: '😍', codepoints: '1f60d' },
	{ glyph: '🔥', codepoints: '1f525' },
	{ glyph: '👍', codepoints: '1f44d' },
	{ glyph: '🎉', codepoints: '1f389' },
	{ glyph: '❤️', codepoints: '2764-fe0f' },
	{ glyph: '🚀', codepoints: '1f680' },
	{ glyph: '🐱', codepoints: '1f431' },
	{ glyph: '🌈', codepoints: '1f308' },
	{ glyph: '✨', codepoints: '2728' },
];

/**
 * A new emoji pack, pointed at Fluent Emoji so the phone shows something right away.
 * @returns The pack.
 */
export function emptyEmojiPack(): EmojiPack {
	return {
		name: 'My Emoji',
		version: '0.0.1',
		description: 'Made in the astral playground.',
		static: `https://raw.githubusercontent.com/bignutty/fluent-emoji/0afbb62a05537ddd5384d8fc440f01120b595e40/static/${CODEPOINTS}.png`,
		animated: '',
	};
}

/**
 * Whether a URL is a usable emoji template.
 * @param url The URL.
 * @returns True for an https URL with the codepoints placeholder.
 */
export function isTemplate(url: string): boolean {
	return url.startsWith('https://') && url.includes(CODEPOINTS);
}

/**
 * Fills a template with one emoji's codepoints.
 * @param template The pack's URL template.
 * @param codepoints The emoji's codepoints, lowercase and joined with dashes.
 * @returns The image URL, or an empty string for a template that cannot work.
 */
export function emojiUrl(template: string, codepoints: string): string {
	return isTemplate(template) ? template.replaceAll(CODEPOINTS, codepoints) : '';
}

function emojiPackManifest(pack: EmojiPack): string {
	const table: TomlTable = {
		id: slug(pack.name, 'my-emoji'),
		name: pack.name,
		description: pack.description,
		version: pack.version,
		static: pack.static,
	};

	if (isTemplate(pack.animated)) {
		table.animated = pack.animated;
	}

	table.authors = [{ name: 'you', id: '0' }];

	return stringifyToml(table);
}

/**
 * The files of an emoji pack's download.
 * @param pack The pack.
 * @returns Its manifest, in the pack's folder.
 */
export function emojiPackFiles(pack: EmojiPack): ZipFile[] {
	return [
		{ name: `${slug(pack.name, 'my-emoji')}/manifest.toml`, text: emojiPackManifest(pack) },
	];
}
