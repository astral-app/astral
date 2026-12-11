import { createSignal } from 'solid-js';

import type { DiscordLocale } from './locales';

const CONTINUES = 0x80;
const PAYLOAD = 0x7f;
const BITS_PER_BYTE = 7;

function readPackedStrings(bytes: Uint8Array): Record<string, string> {
	const decoder = new TextDecoder();
	let offset = 0;

	function length() {
		let value = 0;
		let shift = 0;

		for (;;) {
			if (offset >= bytes.length) {
				throw new Error('the strings end early');
			}

			const byte = bytes[offset];

			offset += 1;
			value += (byte & PAYLOAD) * 2 ** shift;
			shift += BITS_PER_BYTE;

			if ((byte & CONTINUES) === 0) {
				return value;
			}
		}
	}

	function text() {
		const size = length();
		const end = offset + size;

		if (end > bytes.length) {
			throw new Error('a string runs past the end');
		}

		const value = decoder.decode(bytes.subarray(offset, end));

		offset = end;

		return value;
	}

	const strings: Record<string, string> = {};
	const count = length();

	for (let index = 0; index < count; index += 1) {
		const key = text();

		strings[key] = text();
	}

	return strings;
}

/** The locale Discord ships its strings in by default, compiled into Phoenix rather than packed. */
export const DEFAULT_LOCALE = 'en-US';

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
		const response = await fetch(`/discord-strings/${next}.bin`);

		if (!response.ok) {
			throw new Error(`HTTP ${response.status}`);
		}

		const loaded = readPackedStrings(new Uint8Array(await response.arrayBuffer()));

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
