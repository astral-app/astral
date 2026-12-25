type Step = (now: number) => void;
type Start = (window: Window, run: Step) => () => void;

let popped: Window | undefined;
let lastWait = 0;
const waits = new Map<number, () => void>();

/**
 * Tells the phone's drawing that it moved to a window of its own, or back.
 * @param next The window, or nothing once the phone is back in the page.
 */
export function movePhoneTo(next: Window | undefined) {
	popped = next;
}

/**
 * The window the phone is shown in.
 * @returns The popped-out window, or the page's own.
 */
export function phoneWindow(): Window {
	return popped ?? window;
}

/**
 * Where what lies over the phone goes, for a portal.
 * @returns The popped-out window's body, or nothing for the page's own.
 */
export function phoneBody(): Element | undefined {
	return popped?.document.body;
}

function inFirstWindow(floating: Window, start: Start, step: Step): number {
	lastWait -= 1;

	const wait = lastWait;
	const cancels: (() => void)[] = [];

	function stop() {
		waits.delete(wait);
		cancels.forEach((cancel) => cancel());
	}

	for (const asked of [window, floating]) {
		cancels.push(
			start(asked, (now) => {
				if (waits.has(wait)) {
					stop();
					step(now + asked.performance.timeOrigin - performance.timeOrigin);
				}
			}),
		);
	}

	waits.set(wait, stop);

	return wait;
}

/**
 * Runs something at the next frame, also while only the popped-out phone is visible.
 * @param step What to run, given the page's time in milliseconds.
 * @returns What `cancelFrame` takes.
 */
export function requestFrame(step: Step): number {
	return popped
		? inFirstWindow(
				popped,
				(asked, run) => {
					const frame = asked.requestAnimationFrame(run);

					return () => asked.cancelAnimationFrame(frame);
				},
				step,
			)
		: requestAnimationFrame(step);
}

/**
 * Calls off a frame.
 * @param frame What `requestFrame` returned.
 */
export function cancelFrame(frame: number) {
	const stop = waits.get(frame);

	if (stop) {
		stop();
	} else {
		cancelAnimationFrame(frame);
	}
}

/**
 * Runs something after a while, on time also while only the popped-out phone is visible.
 * @param step What to run.
 * @param milliseconds How long to wait.
 * @returns A function that calls it off.
 */
export function afterPause(step: () => void, milliseconds: number): () => void {
	if (popped) {
		const wait = inFirstWindow(
			popped,
			(asked, run) => {
				const timer = asked.setTimeout(() => run(asked.performance.now()), milliseconds);

				return () => asked.clearTimeout(timer);
			},
			step,
		);

		return () => cancelFrame(wait);
	}

	const timer = setTimeout(step, milliseconds);

	return () => clearTimeout(timer);
}
