/** Measured on an iPhone running Discord Phoenix, 120 times a second. */
export type Spring = { stiffness: number; damping: number };
export type Timing = { duration: number; easing: string };

export const PAGE_IN: Timing = { duration: 250, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' };
export const PAGE_OUT: Timing = { ...PAGE_IN, duration: 200 };
export const REPLY_BACK: Timing = { duration: 300, easing: 'cubic-bezier(0.42, 0, 0.58, 1)' };
export const SHEET: Spring = { stiffness: 480, damping: 34 };
export const PANEL: Spring = { stiffness: 316, damping: 35.55 };

const STEP_MS = 1000 / 120;
const LONGEST_MS = 1500;
const SETTLED = 0.0005;

/**
 * How much of the way a spring still has to go.
 * @param spring The spring, with a mass of one.
 * @param elapsed Milliseconds since it was let go.
 * @param velocity How fast it already moves towards its end, in ways per second.
 * @returns The share of the way left; below zero when it swings past its end.
 */
export function remaining({ stiffness, damping }: Spring, elapsed: number, velocity = 0): number {
	const seconds = elapsed / 1000;
	const decay = damping / 2;
	const swing = stiffness - decay * decay;
	const fade = Math.exp(-decay * seconds);

	if (swing <= 1e-3) {
		return fade * (1 + (decay - velocity) * seconds);
	}

	const speed = Math.sqrt(swing);

	return (
		fade *
		(Math.cos(speed * seconds) + ((decay - velocity) / speed) * Math.sin(speed * seconds))
	);
}

/**
 * Writes a spring as a CSS easing.
 * @param spring The spring.
 * @param velocity How fast it already moves towards its end, in ways per second.
 * @param stops Whether it ends the moment it arrives, as what leaves the screen does.
 * @returns The easing and how long it runs.
 */
export function springTiming(spring: Spring, velocity = 0, stops = false): Timing {
	const shares = [0];
	let elapsed = 0;
	let rest = 0;

	while (elapsed < LONGEST_MS && rest < 3) {
		elapsed += STEP_MS;

		const left = remaining(spring, elapsed, velocity);

		if (stops && left <= 0) {
			break;
		}

		shares.push(1 - left);
		rest = Math.abs(left) < SETTLED ? rest + 1 : 0;
	}

	shares.push(1);

	return {
		duration: (shares.length - 1) * STEP_MS,
		easing: `linear(${shares.map((share) => share.toFixed(4)).join(', ')})`,
	};
}
