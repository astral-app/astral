let wallOffsetMs = 0;
let skippedMs = 0;

/**
 * The phone's monotonic time: the browser's, plus every skip forward.
 * @returns Milliseconds.
 */
export function monotonicMs(): number {
	return performance.timeOrigin + performance.now() + skippedMs;
}

/**
 * The phone's wall clock: monotonic time moved to the time the studio set.
 * @returns Milliseconds since the Unix epoch.
 */
export function wallMs(): number {
	return monotonicMs() + wallOffsetMs;
}

/**
 * Moves the phone's clocks; skips only go forward, so timers that fall due fire.
 * @param offset How far the wall clock is from the monotonic one, in milliseconds.
 * @param skipped How far both clocks have skipped ahead, in milliseconds.
 */
export function setPhoneClock(offset: number, skipped: number) {
	wallOffsetMs = offset;
	skippedMs = Math.max(skippedMs, skipped);
}

/**
 * Skips both clocks ahead while the engine works, so it can live through hours at once.
 * @param length How far, in milliseconds.
 */
export function skipPhoneClock(length: number) {
	skippedMs += length;
}
