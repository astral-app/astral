export type EmojiEntry = {
	surrogates: string;
	names: string[];
	category: string;
	skin_tones: boolean;
};

export const EMOJI_CATEGORIES = [
	'people',
	'nature',
	'food',
	'activity',
	'travel',
	'objects',
	'symbols',
	'flags',
] as const;

const SHORTCODE = /:([\w+-]+):/g;

let pending: Promise<EmojiEntry[]> | undefined;

/**
 * Discord's unicode emoji, decoded from Phoenix's emoji-data.bin, loaded on first use.
 * @returns The emoji in picker order.
 */
export function loadEmoji(): Promise<EmojiEntry[]> {
	pending ??= import('./emoji.toml').then(({ default: table }) => table.emoji as EmojiEntry[]);

	return pending;
}

/**
 * The emoji whose names contain the query, those starting with it first.
 * @param entries The emoji.
 * @param query What was typed.
 * @returns The matches.
 */
export function searchEmoji(entries: EmojiEntry[], query: string): EmojiEntry[] {
	const needle = query.trim().toLowerCase().replaceAll(':', '');

	if (!needle) {
		return entries;
	}

	const matches = entries.filter((entry) => entry.names.some((name) => name.includes(needle)));
	const starts = (entry: EmojiEntry) => entry.names.some((name) => name.startsWith(needle));

	return [...matches.filter(starts), ...matches.filter((entry) => !starts(entry))];
}

/**
 * Replaces `:name:` shortcodes with their emoji, the way Discord does on send.
 * @param text The message text.
 * @param entries The emoji.
 * @returns The text with known shortcodes replaced.
 */
export function replaceShortcodes(text: string, entries: EmojiEntry[]): string {
	const byName = new Map(
		entries.flatMap((entry) => entry.names.map((name) => [name, entry.surrogates])),
	);

	return text.replace(SHORTCODE, (whole, name: string) => byName.get(name) ?? whole);
}
