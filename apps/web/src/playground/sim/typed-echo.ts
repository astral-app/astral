import type { Field } from './field';

const typing = new WeakMap<Field, string[]>();

/**
 * Remembers what was typed into a field until the phone has drawn it.
 * @param field The field.
 */
export function noteTyped(field: Field) {
	typing.set(field, [...(typing.get(field) ?? []), field.value]);
}

/**
 * Puts the phone's text into a field, unless it only repeats what was typed there a moment ago.
 * @param field The field.
 * @param text The text the phone drew.
 */
export function echoInto(field: Field, text: string) {
	const waiting = typing.get(field) ?? [];
	const seen = waiting.indexOf(text);

	if (seen >= 0) {
		typing.set(field, waiting.slice(seen + 1));

		return;
	}

	typing.delete(field);

	if (field.value !== text) {
		field.value = text;
	}
}
