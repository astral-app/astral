import type { JsonObject } from '~/server/sync';

import type { GatewayDispatch } from './gateway';

const MAX_DISPATCHES = 400;

function isObject(value: unknown): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isDispatch(value: unknown): value is GatewayDispatch {
	return (
		isObject(value) &&
		typeof value.after === 'number' &&
		value.after >= 0 &&
		typeof value.type === 'string' &&
		/^[A-Z0-9_]+$/.test(value.type) &&
		isObject(value.data)
	);
}

/**
 * Reads a gateway recording written by `cargo astral dev gateway record`.
 * @param text The fixture file's text.
 * @returns The dispatches in order, or undefined when the file is not a recording.
 */
export function parseGatewayFixture(text: string): GatewayDispatch[] | undefined {
	let parsed: unknown;

	try {
		parsed = JSON.parse(text);
	} catch {
		return undefined;
	}

	if (!Array.isArray(parsed) || parsed.length === 0 || parsed.length > MAX_DISPATCHES) {
		return undefined;
	}

	return parsed.every(isDispatch) ? parsed : undefined;
}
