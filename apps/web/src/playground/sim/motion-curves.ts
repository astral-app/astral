/** Measured on an iPhone running Discord Phoenix, 120 times a second. */
export type Spring = { stiffness: number; damping: number };
export type Timing = { duration: number; easing: string };

const CURVE_POINTS = 24;

export const PAGE_IN: Timing = { duration: 250, easing: 'cubic-bezier(0.4, 0, 0.2, 1)' };
export const PAGE_OUT: Timing = { ...PAGE_IN, duration: 200 };
/** Android's own page animation, as Discord uses it: `fast_out_extra_slow_in` over a tenth of the width. */
export const STEP_SHARE = 0.1;
export const STEP_SLIDE: Timing = { duration: 450, easing: emphasized() };
export const STEP_FADE_IN: Timing & { delay: number } = {
	duration: 83,
	delay: 50,
	easing: 'linear',
};
export const STEP_FADE_OUT: Timing & { delay: number } = { ...STEP_FADE_IN, delay: 35 };
export const REPLY_BACK: Timing = { duration: 300, easing: 'cubic-bezier(0.42, 0, 0.58, 1)' };
export const SHEET: Spring = { stiffness: 480, damping: 34 };
export const PANEL: Spring = { stiffness: 316, damping: 35.55 };

const STEP_MS = 1000 / 120;
const LONGEST_MS = 1500;
const SETTLED = 0.0005;

function bezier(at: number, points: readonly number[]): number {
	const [start, first, second, end] = points;
	const left = 1 - at;

	return (
		left ** 3 * start + 3 * left ** 2 * at * first + 3 * left * at ** 2 * second + at ** 3 * end
	);
}

function emphasized(): string {
	const halves = [
		{ x: [0, 0.05, 0.133333, 0.166666], y: [0, 0, 0.06, 0.4] },
		{ x: [0.166666, 0.208333, 0.25, 1], y: [0.4, 0.82, 1, 1] },
	];
	const stops = halves.flatMap(({ x, y }) =>
		Array.from({ length: CURVE_POINTS }, (_, index) => {
			const at = (index + 1) / CURVE_POINTS;

			return `${bezier(at, y).toFixed(4)} ${(bezier(at, x) * 100).toFixed(2)}%`;
		}),
	);

	return `linear(0 0%, ${stops.join(', ')})`;
}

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
