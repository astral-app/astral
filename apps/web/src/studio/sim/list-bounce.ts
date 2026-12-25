import { requestFrame } from './phone-window';

export type Axis = 'x' | 'y';

type Offset = [number, number];

const STIFFNESS = 0.55;
const RATE = 10.7 / 1000;
const RELEASE = 8 / 1000;
const AT_REST = 0.3;
const pulls = new WeakMap<Element, Offset>();

/**
 * How far a list has been pulled past its ends.
 * @param element The list.
 * @returns The distances sideways and down, below zero before its start.
 */
export function pullOf(element: Element): Offset {
	return pulls.get(element) ?? [0, 0];
}

/**
 * How far a list gives when a finger pulls it past its end, as UIScrollView does.
 * @param distance How far the finger went past the end.
 * @param size The list's length on screen.
 * @returns How far the list follows.
 */
export function given(distance: number, size: number): number {
	const share = (Math.abs(distance) * STIFFNESS) / size;

	return Math.sign(distance) * (1 - 1 / (share + 1)) * size;
}

/**
 * The finger's distance that pulled a list this far.
 * @param pull How far the list gave.
 * @param size The list's length on screen.
 * @returns How far the finger went past the end.
 */
export function taken(pull: number, size: number): number {
	const share = Math.min(0.99, Math.abs(pull) / size);

	return (Math.sign(pull) * (1 / (1 - share) - 1) * size) / STIFFNESS;
}

/**
 * Where a bouncing list is.
 * @param pull How far past its end it was let go.
 * @param velocity How fast it moved, in points per millisecond.
 * @param elapsed Milliseconds since then.
 * @returns How far past its end it is now.
 */
export function bounced(pull: number, velocity: number, elapsed: number): number {
	return (pull + (velocity + RATE * pull) * elapsed) * Math.exp(-RATE * elapsed);
}

/**
 * Pulls a list past its end.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param pull How far, below zero before its start.
 */
export function pullTo(element: Element, axis: Axis, pull: number) {
	const [x, y] = pullOf(element);

	if ((axis === 'x' ? x : y) === pull) {
		return;
	}

	pulls.set(element, axis === 'x' ? [pull, y] : [x, pull]);
	element.dispatchEvent(new Event('scroll'));
}

/**
 * Moves a list with a finger, past its ends when there is nothing left to scroll.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param delta How far to scroll, in points.
 * @returns Whether the list is past an end.
 */
export function scrollOrPull(element: HTMLElement, axis: Axis, delta: number): boolean {
	const size = axis === 'x' ? element.clientWidth : element.clientHeight;
	const room = (axis === 'x' ? element.scrollWidth : element.scrollHeight) - size;
	const at = axis === 'x' ? element.scrollLeft : element.scrollTop;
	const pull = pullOf(element)[axis === 'x' ? 0 : 1];
	const start = pull === 0 ? at : (pull < 0 ? 0 : room) + taken(pull, size);
	const wanted = start + delta;
	const kept = Math.max(0, Math.min(room, wanted));
	const isFirm = element.dataset.firm !== undefined;

	if (axis === 'x') {
		element.scrollLeft = kept;
	} else {
		element.scrollTop = kept;
	}

	pullTo(element, axis, isFirm || kept === wanted ? 0 : given(wanted - kept, size));

	return kept !== wanted;
}

/**
 * Lets a list go past its end, so it springs back.
 * @param element The list.
 * @param axis The way it scrolls.
 * @param velocity How fast it ran into its end in points per millisecond, or undefined when a finger let go.
 * @param next Keeps the frame request, so a touch can stop it.
 */
export function bounceBack(
	element: HTMLElement,
	axis: Axis,
	velocity: number | undefined,
	next: (frame: number) => void,
) {
	const pull = pullOf(element)[axis === 'x' ? 0 : 1];
	const speed = velocity ?? -RELEASE * pull;
	const started = performance.now();

	function step(now: number) {
		const elapsed = Math.max(0, now - started);
		const at = bounced(pull, speed, elapsed);
		const rests = elapsed > 1 / RATE && Math.abs(at) < AT_REST;

		pullTo(element, axis, rests ? 0 : at);

		if (!rests && element.isConnected) {
			next(requestFrame(step));
		}
	}

	next(requestFrame(step));
}
