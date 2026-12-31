import { createSignal } from 'solid-js';

/** How long a message moves a shader that waits for messages, as on a phone. */
export const WAVE_MS = 3000;
export const DEFAULT_LIVELINESS = 0.4;

const SLOWEST_GAP_MS = 20_000;
const FASTEST_GAP_MS = 1000;
const MOST_TYPING = 4;

const [chatLiveliness, setChatLiveliness] = createSignal(DEFAULT_LIVELINESS, { ownedWrite: true });

export {
	/** How lively the pretend chat behind a shader is, from 0 to 1. */
	chatLiveliness,
	/** Makes the pretend chat behind a shader livelier or quieter. */
	setChatLiveliness,
};

/**
 * How often a message arrives in the pretend chat.
 * @param liveliness How lively it is, from 0 to 1.
 * @returns The milliseconds between two messages.
 */
export function messageGap(liveliness: number): number {
	return liveliness > 0
		? SLOWEST_GAP_MS * (FASTEST_GAP_MS / SLOWEST_GAP_MS) ** liveliness
		: Infinity;
}

/**
 * The chat numbers a shader reads.
 * @param liveliness How lively the pretend chat is, from 0 to 1.
 * @param quiet The milliseconds since its last message.
 * @returns The liveliness, the seconds since the last message and how many people type.
 */
export function chatNumbers(liveliness: number, quiet: number): [number, number, number] {
	return [liveliness, quiet / 1000, Math.round(liveliness * MOST_TYPING)];
}

/**
 * How fast a shader that waits for messages moves.
 * @param quiet The milliseconds since the last message.
 * @returns 1 when a message arrives, then less until it is 0.
 */
export function wavePace(quiet: number): number {
	return Math.max(0, 1 - quiet / WAVE_MS) ** 2;
}
