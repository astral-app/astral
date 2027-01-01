import { remaining } from '~/studio/sim/motion-curves';

/** A spring as `astral.ui.animate` takes it. */
export type FullSpring = { mass: number; stiffness: number; damping: number };
/** A place on the curve: how long after the start, and how much of the way is done. */
export type CurvePoint = { seconds: number; share: number };
export type Pose = {
	translate_x: number;
	translate_y: number;
	scale: number;
	rotation: number;
	opacity: number;
};

/** What a spring is when the code doesn't say, which is how Discord's switches move. */
export const DEFAULT_SPRING: FullSpring = { mass: 1, stiffness: 300, damping: 27 };
export const REST: Pose = { translate_x: 0, translate_y: 0, scale: 1, rotation: 0, opacity: 1 };
/** Where a view arrives from when `astral.ui.entrance` names no start. */
export const ARRIVAL: Partial<Pose> = { opacity: 0, scale: 0.92 };

const STEP_SECONDS = 1 / 120;
const LONGEST_SECONDS = 4;
const SETTLED = 0.002;
const SMALLEST_OVERSHOOT = 0.005;
const LARGEST_OVERSHOOT = 0.9;
const SHORTEST_SECONDS = 0.03;
/** How many natural periods a spring that never swings past takes to come within a twentieth of its end. */
const CALM_ARRIVAL = 4.744;
const ARRIVED = 0.95;

/**
 * How much of the way a spring has gone.
 * @param spring The spring.
 * @param seconds Seconds since it was let go.
 * @returns The share; above one while it swings past its end.
 */
export function shareAt({ mass, stiffness, damping }: FullSpring, seconds: number): number {
	const decay = damping / mass / 2;
	const swing = decay * decay - stiffness / mass;

	if (swing <= 1e-3) {
		return (
			1 - remaining({ stiffness: stiffness / mass, damping: damping / mass }, seconds * 1000)
		);
	}

	const spread = Math.sqrt(swing);
	const slow = decay - spread;
	const fast = decay + spread;

	return (
		1 - (fast * Math.exp(-slow * seconds) - slow * Math.exp(-fast * seconds)) / (fast - slow)
	);
}

/**
 * The curve of a spring until it rests.
 * @param spring The spring.
 * @returns Its places, 120 a second.
 */
export function curveOf(spring: FullSpring): CurvePoint[] {
	const points: CurvePoint[] = [];
	let rested = 0;

	for (let seconds = 0; seconds < LONGEST_SECONDS && rested < 12; seconds += STEP_SECONDS) {
		const share = shareAt(spring, seconds);

		points.push({ seconds, share });
		rested = Math.abs(1 - share) < SETTLED ? rested + 1 : 0;
	}

	return points;
}

/**
 * The place a finger holds a curve by: its highest point, or where it arrives when it never swings past.
 * @param spring The spring.
 * @returns The place.
 */
export function handleOf(spring: FullSpring): CurvePoint {
	const natural = Math.sqrt(spring.stiffness / spring.mass);
	const ratio = spring.damping / (2 * Math.sqrt(spring.stiffness * spring.mass));

	if (ratio < 1) {
		const overshoot = Math.exp((-Math.PI * ratio) / Math.sqrt(1 - ratio * ratio));

		if (overshoot >= SMALLEST_OVERSHOOT) {
			return {
				seconds: Math.PI / (natural * Math.sqrt(1 - ratio * ratio)),
				share: 1 + overshoot,
			};
		}
	}

	const arrival = curveOf(spring).find(({ share }) => share >= ARRIVED);

	return { seconds: arrival?.seconds ?? LONGEST_SECONDS, share: 1 };
}

/**
 * The spring whose curve goes through a dragged handle.
 * @param handle Where the handle was dropped.
 * @param mass The mass it keeps.
 * @returns The spring, in round numbers.
 */
export function springThrough(handle: CurvePoint, mass: number): FullSpring {
	const seconds = Math.max(handle.seconds, SHORTEST_SECONDS);
	const overshoot = Math.min(handle.share - 1, LARGEST_OVERSHOOT);
	let natural = CALM_ARRIVAL / seconds;
	let ratio = 1;

	if (overshoot >= SMALLEST_OVERSHOOT) {
		const swing = -Math.log(overshoot);

		ratio = swing / Math.hypot(Math.PI, swing);
		natural = Math.PI / seconds / Math.sqrt(1 - ratio * ratio);
	}

	return {
		mass,
		stiffness: Math.round(mass * natural ** 2),
		damping: Number((2 * ratio * natural * mass).toFixed(1)),
	};
}

/**
 * The same movement, slower or faster.
 * @param spring The spring.
 * @param speed How fast it plays, where one is as written.
 * @returns The spring to play.
 */
export function atSpeed({ mass, stiffness, damping }: FullSpring, speed: number): FullSpring {
	return { mass, stiffness: stiffness * speed ** 2, damping: damping * speed };
}

/**
 * Where a view is between two poses.
 * @param from Where it starts.
 * @param to Where it ends.
 * @param share How much of the way is done.
 * @returns The pose.
 */
export function between(from: Pose, to: Pose, share: number): Pose {
	const mix = (name: keyof Pose) => from[name] + (to[name] - from[name]) * share;

	return {
		translate_x: mix('translate_x'),
		translate_y: mix('translate_y'),
		scale: mix('scale'),
		rotation: mix('rotation'),
		opacity: Math.min(1, Math.max(0, mix('opacity'))),
	};
}
