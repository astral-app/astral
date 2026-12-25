import type { Axis } from './list-bounce';
import { androidFling } from './android-fling';
import { requestFrame } from './phone-window';

/** How far a list is stretched sideways and down as shares of its size, below zero before its start. */
export type Stretch = [number, number];

type Spring = { distance: number; velocity: number };

const NATURAL_FREQUENCY = 24.657;
const DAMPING_RATIO = 0.98;
const ABSORBED_VELOCITY = 13;
const EVEN_INTENSITY = 0.016;
const EASED_INTENSITY = 0.016;
const EASED_DISTANCE = 0.33;
const CLOSE = 8 / 3;
const LAST_SPEED = 200 / 3;
const AT_REST = 0.001;
const STILL_SPEED = 0.01;
const MS_PER_SECOND = 1000;

const dampedFrequency = NATURAL_FREQUENCY * Math.sqrt(1 - DAMPING_RATIO ** 2);
const stretches = new WeakMap<Element, Stretch>();

/**
 * How far a list is stretched past its ends.
 * @param element The list.
 * @returns The shares of its size it was pulled sideways and down, below zero before its start.
 */
export function stretchOf(element: Element): Stretch {
	return stretches.get(element) ?? [0, 0];
}

/**
 * How strongly Android draws a stretch, as its EdgeEffect does.
 * @param distance The share of the list it was pulled, below zero before its start.
 * @returns The strength, above zero at the list's start and below zero at its end.
 */
export function drawnStretch(distance: number): number {
	const far = Math.min(1, Math.abs(distance));
	const eased = EASED_INTENSITY * (1 - Math.exp((-far * Math.E) / EASED_DISTANCE));

	return -Math.sign(distance) * (EVEN_INTENSITY * far + eased);
}

function stretchTo(element: Element, axis: Axis, distance: number) {
	const [x, y] = stretchOf(element);
	const kept = Math.max(-1, Math.min(1, distance));

	if ((axis === 'x' ? x : y) === kept) {
		return;
	}

	stretches.set(element, axis === 'x' ? [kept, y] : [x, kept]);
	element.dispatchEvent(new Event('scroll'));
}

function lengthOf(element: HTMLElement, axis: Axis): number {
	return Math.max(1, axis === 'x' ? element.clientWidth : element.clientHeight);
}

function heldOf(element: Element, axis: Axis): number {
	return stretchOf(element)[axis === 'x' ? 0 : 1];
}

/**
 * Where a list stands, counting its stretch.
 * @param element The list.
 * @param axis The way it scrolls.
 * @returns Its offset in points, below zero before its start and beyond its room after its end.
 */
export function reachedBy(element: HTMLElement, axis: Axis): number {
	const at = axis === 'x' ? element.scrollLeft : element.scrollTop;

	return at + heldOf(element, axis) * lengthOf(element, axis);
}

/**
 * Scrolls a list to an offset and stretches it by what lies past its ends.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param wanted The offset in points.
 * @returns How far past an end it is, below zero before its start.
 */
export function reach(element: HTMLElement, axis: Axis, wanted: number): number {
	const length = lengthOf(element, axis);
	const room = (axis === 'x' ? element.scrollWidth : element.scrollHeight) - length;
	const kept = Math.max(0, Math.min(room, wanted));

	if (axis === 'x') {
		element.scrollLeft = kept;
	} else {
		element.scrollTop = kept;
	}

	stretchTo(element, axis, (wanted - kept) / length);

	return wanted - kept;
}

/**
 * Moves a list with a finger, stretching it when there is nothing left to scroll.
 * A stretched list first gives back its stretch.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param delta How far to scroll, in points.
 */
export function scrollOrStretch(element: HTMLElement, axis: Axis, delta: number) {
	reach(element, axis, reachedBy(element, axis) + delta);
}

/**
 * One step of the spring that Android's EdgeEffect returns to rest with.
 * @param spring How far the list is stretched in points and how fast that grows in points per second.
 * @param seconds The time since the last step.
 * @returns Where the spring is now; at rest both numbers are 0.
 */
export function sprung({ distance, velocity }: Spring, seconds: number): Spring {
	const rest = { distance: 0, velocity: 0 };

	if (distance < CLOSE && velocity < 0 && velocity >= -LAST_SPEED) {
		const next = distance - LAST_SPEED * seconds;

		return next > 0 ? { distance: next, velocity: -LAST_SPEED } : rest;
	}

	const decay = Math.exp(-DAMPING_RATIO * NATURAL_FREQUENCY * seconds);
	const turn = dampedFrequency * seconds;
	const push = (DAMPING_RATIO * NATURAL_FREQUENCY * distance + velocity) / dampedFrequency;
	const next = decay * (distance * Math.cos(turn) + push * Math.sin(turn));
	const speed =
		-NATURAL_FREQUENCY * DAMPING_RATIO * next +
		decay * dampedFrequency * (push * Math.cos(turn) - distance * Math.sin(turn));

	const still = next < AT_REST && Math.abs(speed) < STILL_SPEED;

	return next < 0 || still ? rest : { distance: next, velocity: speed };
}

/**
 * Whether a stretched list springs back when it is let go, instead of being thrown away from its end.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param velocity How fast the content moves with the finger, in points per millisecond.
 * @returns Whether the stretch takes the throw.
 */
export function takesThrow(element: HTMLElement, axis: Axis, velocity: number): boolean {
	const held = heldOf(element, axis);
	const outwards = -velocity * Math.sign(held);

	return (
		outwards >= 0 ||
		Math.abs(androidFling(velocity).distance) < Math.abs(held) * lengthOf(element, axis)
	);
}

/**
 * Lets a stretched list spring back, or stretches one that ran into its end.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param velocity How fast it scrolls in points per millisecond, above zero towards its end.
 * @param next Keeps the frame request, so a touch can stop it.
 */
export function springBack(
	element: HTMLElement,
	axis: Axis,
	velocity: number,
	next: (frame: number) => void,
) {
	const held = heldOf(element, axis);
	const side = Math.sign(held) || Math.sign(velocity);
	const length = lengthOf(element, axis);
	let spring: Spring = {
		distance: Math.abs(held) * length,
		velocity: side * velocity * MS_PER_SECOND * ABSORBED_VELOCITY,
	};
	let previous = performance.now();

	function step(now: number) {
		spring = sprung(spring, Math.max(0, now - previous) / MS_PER_SECOND);
		previous = now;

		if (spring.distance > length) {
			spring = { distance: length, velocity: 0 };
		}

		stretchTo(element, axis, (side * spring.distance) / length);

		if ((spring.distance > 0 || spring.velocity > 0) && element.isConnected) {
			next(requestFrame(step));
		}
	}

	next(requestFrame(step));
}
