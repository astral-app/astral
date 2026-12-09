import { stringifyToml } from "../engine/tools.ts";
import type { ZipFile } from "../export.ts";
import { slug } from "../theme.ts";

export type EmojiPack = { name: string; version: string; description: string; static: string; animated: string };

export const CODEPOINTS = "{codepoints}";

export const SAMPLE_EMOJI = [
	{ glyph: "😀", codepoints: "1f600" },
	{ glyph: "😂", codepoints: "1f602" },
	{ glyph: "🥹", codepoints: "1f979" },
	{ glyph: "😍", codepoints: "1f60d" },
	{ glyph: "🔥", codepoints: "1f525" },
	{ glyph: "👍", codepoints: "1f44d" },
	{ glyph: "🎉", codepoints: "1f389" },
	{ glyph: "❤️", codepoints: "2764-fe0f" },
	{ glyph: "🚀", codepoints: "1f680" },
	{ glyph: "🐱", codepoints: "1f431" },
	{ glyph: "🌈", codepoints: "1f308" },
	{ glyph: "✨", codepoints: "2728" },
];

export function emptyEmojiPack(): EmojiPack {
	return {
		name: "My Emoji",
		version: "0.0.1",
		description: "Made in the astral playground.",
		static: "https://raw.githubusercontent.com/bignutty/fluent-emoji/0afbb62a05537ddd5384d8fc440f01120b595e40/static/{codepoints}.png",
		animated: "",
	};
}

export function isTemplate(url: string): boolean {
	return url.startsWith("https://") && url.includes(CODEPOINTS);
}

export function emojiUrl(template: string, codepoints: string): string {
	return isTemplate(template) ? template.replaceAll(CODEPOINTS, codepoints) : "";
}

function emojiPackManifest(pack: EmojiPack): string {
	const table: Record<string, unknown> = { id: slug(pack.name, "my-emoji"), name: pack.name, description: pack.description, version: pack.version, static: pack.static };
	if (isTemplate(pack.animated)) table.animated = pack.animated;
	table.authors = [{ name: "you", id: "0" }];
	return stringifyToml(table);
}

export function emojiPackFiles(pack: EmojiPack): ZipFile[] {
	return [{ name: `${slug(pack.name, "my-emoji")}/manifest.toml`, text: emojiPackManifest(pack) }];
}
