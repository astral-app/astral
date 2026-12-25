const AGE = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto', style: 'short' });
const MINUTE_MS = 60_000;
const HOUR_MS = 60 * MINUTE_MS;
const DAY_MS = 24 * HOUR_MS;

/**
 * How long ago a notification came, by the phone's clock.
 * @param at When it came.
 * @param now What the phone's clock shows.
 * @returns The age, as the system writes it.
 */
export function notificationAge(at: number, now: number): string {
	const age = Math.max(0, now - at);

	if (age < MINUTE_MS) {
		return 'now';
	}

	if (age < HOUR_MS) {
		return AGE.format(-Math.floor(age / MINUTE_MS), 'minute');
	}

	return age < DAY_MS
		? AGE.format(-Math.floor(age / HOUR_MS), 'hour')
		: AGE.format(-Math.floor(age / DAY_MS), 'day');
}
