// The featured rail's motion, after Unbound's featured shelf: a slow drift to the end and back, and a
// fade at whichever edge has more cards past it.

const speed = 24; // pixels per second
const pause = 2500; // rest at each end, in milliseconds
const idle = 4000; // wait after the user scrolls or taps, in milliseconds

/**
 * Starts the drift and the edge fades on a horizontal scroller.
 * @param rail The scroller.
 * @returns The cleanup.
 */
export function animateRail(rail: HTMLElement) {
	const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
	let hovered = false;
	let focused = false;
	let direction = 1;
	// Drift from the moment the page opens; the rests only come at each end.
	let restUntil = performance.now();
	let last = performance.now();
	// Kept as a float, since `scrollLeft` rounds and sub-pixel steps would never add up.
	let position = rail.scrollLeft;
	let frame = 0;

	function shade(): void {
		const max = rail.scrollWidth - rail.clientWidth;

		rail.toggleAttribute('data-fade-start', rail.scrollLeft > 1);
		rail.toggleAttribute('data-fade-end', rail.scrollLeft < max - 1);
	}

	function tick(now: number): void {
		frame = requestAnimationFrame(tick);

		const max = rail.scrollWidth - rail.clientWidth;
		const elapsed = now - last;

		last = now;

		// Scrolled some other way (a scrollbar, a script): wait, as after any other input.
		if (Math.abs(rail.scrollLeft - position) > 2) {
			restUntil = Math.max(restUntil, now + idle);
		}

		// Picks up from wherever the user left it.
		if (max <= 0 || reducedMotion.matches || hovered || focused || now < restUntil) {
			position = rail.scrollLeft;

			return;
		}

		position = Math.min(Math.max(position + (direction * speed * elapsed) / 1000, 0), max);
		rail.scrollLeft = position;

		if (!((direction > 0 && position >= max) || (direction < 0 && position <= 0))) {
			return;
		}

		direction = -direction;
		restUntil = now + pause;
	}

	const rest = (ms: number) => () => (restUntil = performance.now() + ms);
	const onInput = rest(idle);

	function onEnter(event: Event): void {
		if ((event as PointerEvent).pointerType === 'mouse') {
			hovered = true;
		}
	}
	function onLeave(event: Event): void {
		if ((event as PointerEvent).pointerType !== 'mouse') return;

		hovered = false;
		rest(pause)();
	}
	const onFocusIn = () => (focused = true);

	function onFocusOut(): void {
		focused = false;
		rest(pause)();
	}

	const listeners: [string, EventListener, AddEventListenerOptions?][] = [
		['scroll', shade, { passive: true }],
		['pointerenter', onEnter],
		['pointerleave', onLeave],
		['pointerdown', onInput],
		['touchmove', onInput, { passive: true }],
		['wheel', onInput, { passive: true }],
		['focusin', onFocusIn],
		['focusout', onFocusOut],
	];

	for (const [type, listener, options] of listeners)
		rail.addEventListener(type, listener, options);

	const resize = new ResizeObserver(shade);

	resize.observe(rail);
	shade();
	frame = requestAnimationFrame(tick);

	return () => {
		cancelAnimationFrame(frame);
		resize.disconnect();

		for (const [type, listener] of listeners) rail.removeEventListener(type, listener);
	};
}
