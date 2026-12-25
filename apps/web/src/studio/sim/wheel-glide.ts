import type { Offset } from './gpu-painter';
import { cancelFrame, requestFrame } from './phone-window';

type Glide = { target: Offset; placed: Offset };

const SETTLE_MS = 30;
const ARRIVED = 0.5;
const FOREIGN_MOVE = 1;
const FIRST_FRAME_MS = 1000 / 60;

/**
 * Where a glide stands after some time: it covers the same share of what is left in the same time.
 * @param from The current offset.
 * @param to The offset it is heading for.
 * @param elapsed Milliseconds since the last frame.
 * @returns The next offset, which is the target itself once it is close.
 */
export function approach(from: number, to: number, elapsed: number): number {
	const left = to - from;

	return Math.abs(left) <= ARRIVED ? to : from + left * (1 - Math.exp(-elapsed / SETTLE_MS));
}

function offsetOf({ scrollLeft, scrollTop }: Element): Offset {
	return [scrollLeft, scrollTop];
}

function within(offset: number, size: number, shown: number): number {
	return Math.max(0, Math.min(size - shown, offset));
}

function movedElsewhere(element: Element, { placed }: Glide): boolean {
	const [left, top] = offsetOf(element);

	return Math.abs(left - placed[0]) > FOREIGN_MOVE || Math.abs(top - placed[1]) > FOREIGN_MOVE;
}

/**
 * Scrolls elements towards what the wheel asks for, a step every frame.
 * Browsers hand out wheel events out of step with frames, so following each event directly stutters.
 * @returns What adds wheel movement, tells where an element is heading, and stops everything.
 */
export function createWheelGlide() {
	const glides = new Map<Element, Glide>();
	let frame = 0;
	let last: number | undefined;

	function step(now: number) {
		const elapsed = last === undefined ? FIRST_FRAME_MS : now - last;

		last = now;

		for (const [element, glide] of glides) {
			if (!element.isConnected || movedElsewhere(element, glide)) {
				glides.delete(element);
				continue;
			}

			const { target, placed } = glide;
			const next: Offset = [
				approach(placed[0], target[0], elapsed),
				approach(placed[1], target[1], elapsed),
			];

			element.scrollTo({ left: next[0], top: next[1], behavior: 'instant' });
			glide.placed = next;

			if (next[0] === target[0] && next[1] === target[1]) {
				glides.delete(element);
			}
		}

		frame = glides.size > 0 ? requestFrame(step) : 0;
		last = frame ? last : undefined;
	}

	function headingOf(element: Element): Offset {
		const glide = glides.get(element);

		return glide && !movedElsewhere(element, glide) ? glide.target : offsetOf(element);
	}

	function push(element: Element, moveX: number, moveY: number) {
		const [left, top] = headingOf(element);
		const glide = glides.get(element);
		const placed = glide && !movedElsewhere(element, glide) ? glide.placed : offsetOf(element);

		glides.set(element, {
			placed,
			target: [
				within(left + moveX, element.scrollWidth, element.clientWidth),
				within(top + moveY, element.scrollHeight, element.clientHeight),
			],
		});
		frame ||= requestFrame(step);
	}

	function stop() {
		cancelFrame(frame);
		frame = 0;
		last = undefined;
		glides.clear();
	}

	return { headingOf, push, stop };
}
