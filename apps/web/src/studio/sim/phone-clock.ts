import { createSignal } from 'solid-js';

export type PhoneClock = { offset: number; skipped: number };

const [moved, setMoved] = createSignal<PhoneClock>({ offset: 0, skipped: 0 });

/**
 * How far the phone's clocks are moved from the browser's.
 * @returns The wall offset and the time skipped ahead, in milliseconds.
 */
export function phoneClock() {
	return moved();
}

/**
 * The phone's current time, as its status bar and pickers show it.
 * @returns Milliseconds since the Unix epoch.
 */
export function phoneNow(): number {
	const { offset, skipped } = moved();

	return Date.now() + offset + skipped;
}

/**
 * Records a new setting for the phone's clocks.
 * @param offset How far the wall clock is from the skipped-ahead time, in milliseconds.
 * @param skipped How far both clocks have skipped ahead, in milliseconds.
 * @returns The setting now in force.
 */
export function movePhoneClock(offset: number, skipped: number): PhoneClock {
	const next = { offset, skipped: Math.max(moved().skipped, skipped) };

	setMoved(next);

	return next;
}
