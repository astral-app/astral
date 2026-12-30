import type { JsonObject, JsonValue } from '~/json';

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function keptList(before: JsonValue[], after: JsonValue[]): JsonValue[] {
	const items = after.map((item, index) => kept(before[index], item));

	return before.length === after.length && items.every((item, index) => item === before[index])
		? before
		: items;
}

function keptFields(before: JsonObject, after: JsonObject): JsonObject {
	const names = Object.keys(after);
	const fields: JsonObject = {};
	let isSame = names.length === Object.keys(before).length;

	for (const name of names) {
		fields[name] = kept(before[name], after[name]);
		isSame &&= name in before && fields[name] === before[name];
	}

	return isSame ? before : fields;
}

function kept(before: JsonValue | undefined, after: JsonValue): JsonValue {
	if (Array.isArray(before) && Array.isArray(after)) {
		return keptList(before, after);
	}

	return isObject(before) && isObject(after) ? keptFields(before, after) : after;
}

/**
 * Takes over the parts of a value that did not change, so whoever draws them can tell by looking at the object.
 * @param before The value drawn last, if any.
 * @param after The new value, which is plain JSON.
 * @returns A value equal to the new one, made of the old one's objects wherever those are equal.
 */
export function keepSame<T extends object>(before: T | undefined, after: T): T {
	return kept(before as JsonValue | undefined, after as JsonValue) as T;
}
