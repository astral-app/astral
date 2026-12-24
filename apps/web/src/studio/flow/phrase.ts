import type { TextPart } from '~/studio/engine/rust/lint-flow-text.gen';

/** Where the cursor is in a phrase: the part it is in, and how far into that part's text. */
export type Caret = { part: number; offset: number };

/**
 * Joins neighbouring words and drops empty ones.
 * @param parts The parts.
 * @returns The same text in as few parts as it takes.
 */
export function tidied(parts: TextPart[]): TextPart[] {
	const kept: TextPart[] = [];

	for (const part of parts) {
		const last = kept.at(-1);

		if (part.part === 'text' && last?.part === 'text') {
			last.text += part.text;
		} else if (part.part === 'value' || part.text) {
			kept.push({ ...part });
		}
	}

	return kept;
}

/**
 * Puts a value into a phrase at the cursor, or at its end when the cursor was never in it.
 * @param parts The phrase.
 * @param caret The cursor.
 * @param code The value's Lua.
 * @returns The new phrase.
 */
export function withValue(parts: TextPart[], caret: Caret | undefined, code: string): TextPart[] {
	const value: TextPart = { part: 'value', code };
	const at = caret?.part ?? parts.length;
	const split = parts[at];

	if (split?.part !== 'text') {
		return tidied([...parts.slice(0, at), value, ...parts.slice(at)]);
	}

	return tidied([
		...parts.slice(0, at),
		{ part: 'text', text: split.text.slice(0, caret?.offset) },
		value,
		{ part: 'text', text: split.text.slice(caret?.offset) },
		...parts.slice(at + 1),
	]);
}

/**
 * Whether two phrases say the same.
 * @param left A phrase.
 * @param right Another.
 * @returns True when every part matches.
 */
export function samePhrase(left: TextPart[], right: TextPart[]): boolean {
	return JSON.stringify(tidied(left)) === JSON.stringify(tidied(right));
}
