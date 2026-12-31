import type { JsonValue } from '~/json';
import type { ObjectField } from '~/studio/engine/rust/world-objects.gen';

const COLOR_DIGITS = 6;
const HEX = 16;

/**
 * Writes a colour number as the colour input wants it.
 * @param value The number Discord uses.
 * @returns The colour as #rrggbb.
 */
export function colorText(value: JsonValue): string {
	const number = typeof value === 'number' ? value : 0;

	return `#${number.toString(HEX).padStart(COLOR_DIGITS, '0')}`;
}

/**
 * Writes a field's value as its input shows it.
 * @param field The field.
 * @returns The text.
 */
export function fieldText({ holds, value }: ObjectField): string {
	if (value === null || value === undefined) {
		return '';
	}

	if (holds === 'object' || holds === 'list') {
		return JSON.stringify(value, null, 2);
	}

	return typeof value === 'string' ? value : JSON.stringify(value);
}

/**
 * Reads what was written into a field's input.
 * @param field The field.
 * @param text The input's text.
 * @returns The value for Discord.
 * @throws {Error} When the text is no JSON or no number.
 */
export function readField({ name, holds }: ObjectField, text: string): JsonValue {
	switch (holds) {
		case 'color':
			return Number.parseInt(text.replace('#', ''), HEX);
		case 'list':
		case 'object':
			try {
				return JSON.parse(text) as JsonValue;
			} catch (error) {
				throw new Error(`${name} is not valid JSON: ${(error as Error).message}`, {
					cause: error,
				});
			}
		case 'number': {
			const number = Number(text);

			if (text.trim() === '' || Number.isNaN(number)) {
				throw new Error(`${name} must be a number`);
			}

			return number;
		}
		case 'switch':
			return text === 'true';
		default:
			return text;
	}
}

/**
 * Turns one role of a member on or off.
 * @param value The member's roles.
 * @param role The role's ID.
 * @param on Whether the member wears it.
 * @returns The new roles.
 */
export function withRole(value: JsonValue, role: string, on: boolean): JsonValue {
	const others = (Array.isArray(value) ? value : []).filter((known) => known !== role);

	return on ? [...others, role] : others;
}
