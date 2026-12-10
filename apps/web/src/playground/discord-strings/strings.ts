import { createSignal } from 'solid-js';

import type { DiscordLocale } from './locales';

/** The locale Discord ships its strings in by default, compiled into Phoenix rather than packed. */
export const DEFAULT_LOCALE = 'en-US';

function isStringTable(value: unknown): value is Record<string, string> {
	return (
		typeof value === 'object' &&
		value !== null &&
		!Array.isArray(value) &&
		Object.values(value).every((entry) => typeof entry === 'string')
	);
}

const [strings, setStrings] = createSignal<Record<string, string>>({});
const [locale, setLocale] = createSignal<string>(DEFAULT_LOCALE);

/**
 * The phone's language.
 * @returns A BCP 47 tag such as `de` or `pt-BR`.
 */
export function discordLocale(): string {
	return locale();
}

/**
 * Switches the phone's language and loads Discord's strings for it.
 * @param next `en-US` or one of the locales Phoenix packs.
 */
export async function setDiscordLocale(next: DiscordLocale | typeof DEFAULT_LOCALE) {
	setLocale(next);

	if (next === DEFAULT_LOCALE) {
		setStrings({});
		return;
	}

	try {
		const response = await fetch(`/discord-strings/${next}.json`);
		const loaded: unknown = await response.json();

		if (!isStringTable(loaded)) {
			throw new Error('not a table of strings');
		}

		if (locale() === next) {
			setStrings(loaded);
		}
	} catch (error) {
		console.error(`Failed to load Discord's strings for ${next}:`, error);
	}
}

/**
 * One of Discord's own strings in the phone's language.
 * @param key Discord's message key, such as `NOTIFICATION_REPLY`.
 * @param english What Discord shows in US English.
 * @returns The translation, or the English text when Phoenix packs none.
 */
export function discordString(key: string, english: string): string {
	return strings()[key] ?? english;
}
