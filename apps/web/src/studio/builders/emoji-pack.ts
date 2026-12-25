import { parseToml, stringifyToml, type TomlTable } from '~/studio/engine/tools';
import { slug, type ZipFile } from '~/studio/export';
import type { AddonFile } from '~/studio/workspace/addon-files';
import type { Author } from '~/addons/types';
import { sourceAuthor, STUDIO_AUTHOR } from '~/studio/workspace/plugin-details';

import { packedFile, type PackedFile } from './icon-pack';

export type EmojiPack = {
	name: string;
	version: string;
	description: string;
	/** Who drew the pictures. */
	credit: string;
	emoji: Record<string, PackedFile>;
	animated: Record<string, PackedFile>;
};

export type SampleEmoji = { glyph: string; codepoints: string };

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
 * An emoji pack that replaces nothing yet.
 * @returns A fresh default pack.
 */
export function emptyEmojiPack(): EmojiPack {
	return {
		name: 'My Emoji',
		version: '0.0.1',
		description: 'Made in the astral addon studio.',
		credit: '',
		emoji: {},
		animated: {},
	};
}

/**
 * The emoji an image replaces, from its file name.
 * @param fileName A name like 1f600.png or 2764-FE0F.webp.
 * @returns The codepoints, lowercase and joined with dashes, or an empty string for any other name.
 */
export function emojiCodepoints(fileName: string): string {
	const codepoints = fileName.replace(/\.(png|webp|gif)$/i, '').toLowerCase();

	return /^[0-9a-f]{2,6}(-[0-9a-f]{2,6})*$/.test(codepoints) ? codepoints : '';
}

/**
 * The image URL the pack shows for each emoji, animated where it has one.
 * @param pack The emoji pack.
 * @returns Codepoints to blob URL.
 */
export function emojiImages(pack: EmojiPack): Record<string, string> {
	const images = Object.fromEntries(
		Object.entries(pack.emoji).map(([codepoints, file]) => [codepoints, file.url]),
	);

	for (const [codepoints, file] of Object.entries(pack.animated)) {
		if (images[codepoints]) {
			images[codepoints] = file.url;
		}
	}

	return images;
}

function imagesIn(folder: string, files: AddonFile[]): Record<string, PackedFile> {
	return Object.fromEntries(
		files
			.filter((file) => file.name.startsWith(folder))
			.map((file) => [
				emojiCodepoints(file.name.slice(folder.length)),
				packedFile(file.name, file.bytes),
			])
			.filter(([codepoints]) => codepoints),
	);
}

/**
 * Reads an emoji pack back from its manifest and images.
 * @param source The manifest.
 * @param files The images, by their path in the pack.
 * @returns The pack.
 */
export function emojiPackFrom(source: string, files: AddonFile[]): EmojiPack {
	const table = parseToml<
		Partial<Pick<EmojiPack, 'name' | 'version' | 'description'>> & { authors?: Author[] }
	>(source);
	const empty = emptyEmojiPack();

	return {
		name: table.name ?? empty.name,
		version: table.version ?? empty.version,
		description: table.description ?? empty.description,
		credit: sourceAuthor(table.authors)?.name ?? '',
		emoji: imagesIn('emoji/', files),
		animated: imagesIn('animated/', files),
	};
}

function emojiPackManifest(pack: EmojiPack): string {
	const table: TomlTable = {
		id: slug(pack.name, 'my-emoji'),
		name: pack.name,
		description: pack.description,
		version: pack.version,
		authors: [pack.credit ? { name: pack.credit, id: STUDIO_AUTHOR.id } : STUDIO_AUTHOR],
	};

	return stringifyToml(table);
}

function extension(file: PackedFile, fallback: string): string {
	return file.type?.split('/')[1] ?? fallback;
}

/**
 * The files of an emoji pack's download: its manifest and an image per emoji.
 * @param pack The pack.
 * @returns The zip entries, in the pack's folder.
 */
export function emojiPackFiles(pack: EmojiPack): ZipFile[] {
	const id = slug(pack.name, 'my-emoji');
	const still = Object.entries(pack.emoji).map(([codepoints, file]) => ({
		name: `${id}/emoji/${codepoints}.${extension(file, 'png')}`,
		bytes: file.bytes,
	}));
	const animated = Object.entries(pack.animated).map(([codepoints, file]) => ({
		name: `${id}/animated/${codepoints}.${extension(file, 'webp')}`,
		bytes: file.bytes,
	}));

	return [{ name: `${id}/manifest.toml`, text: emojiPackManifest(pack) }, ...still, ...animated];
}
