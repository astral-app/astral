const SCROLL_FRICTION = 0.015;
const GRAVITY_EARTH = 9.80665;
const INCHES_PER_METER = 39.37;
const DENSITY_INDEPENDENT_PPI = 160;
const PHYSICAL_TUNING = 0.84;
const INFLEXION = 0.35;
const DECELERATION_RATE = Math.log(0.78) / Math.log(0.9);
const START_VELOCITY_SHARE = 3.065;
const MS_PER_SECOND = 1000;

export type Fling = { duration: number; distance: number };

const physicalDeceleration =
	SCROLL_FRICTION * GRAVITY_EARTH * INCHES_PER_METER * DENSITY_INDEPENDENT_PPI * PHYSICAL_TUNING;

/**
 * How long and how far Android's OverScroller carries a fling, in points and milliseconds.
 * @param velocity How fast the finger left, in points per millisecond.
 * @returns The fling's length in time and distance, signed as the velocity is.
 */
export function androidFling(velocity: number): Fling {
	const perSecond = Math.abs(velocity) * MS_PER_SECOND;

	if (perSecond === 0) {
		return { duration: 0, distance: 0 };
	}

	const deceleration = Math.log((INFLEXION * perSecond) / physicalDeceleration);
	const seconds = Math.exp(deceleration / (DECELERATION_RATE - 1));

	return {
		duration: seconds * MS_PER_SECOND,
		distance: (Math.sign(velocity) * perSecond * seconds) / START_VELOCITY_SHARE,
	};
}

/**
 * The share of a fling's distance travelled at a point in its time, along Android's spline.
 * @param progress The share of the fling's time gone, from 0 to 1.
 * @returns The share of its distance, from 0 to 1.
 */
export function flingTravel(progress: number): number {
	const t = Math.min(1, Math.max(0, progress));

	return (
		(1.2 * t * t * t - 3.27 * t * t + START_VELOCITY_SHARE * t) /
		(1.2 - 3.27 + START_VELOCITY_SHARE)
	);
}
